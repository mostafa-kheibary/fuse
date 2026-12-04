//! SSR engine abstraction + the Node worker implementation.
//!
//! `SsrEngine` is the seam for an embedded V8 (deno_core) engine. The shipped
//! implementation, `NodeSsrEngine`, keeps one persistent Node process
//! (packages/theme-tooling/ssr-worker.mjs) and speaks newline-delimited JSON over stdio.
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{anyhow, Context};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::{oneshot, Mutex};

/// A data request made by a theme during render (`cms.content.list(...)` etc).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataQuery {
    pub key: String,
    pub op: String,
    #[serde(default, rename = "type")]
    pub ty: Option<String>,
    #[serde(default)]
    pub opts: Value,
}

/// Canonical JSON used for cache keys; must match `stable()` in @fuse-cms/theme.
pub fn stable(v: &Value) -> String {
    match v {
        Value::Array(a) => format!("[{}]", a.iter().map(stable).collect::<Vec<_>>().join(",")),
        Value::Object(o) => {
            let mut keys: Vec<&String> = o.keys().collect();
            keys.sort();
            format!(
                "{{{}}}",
                keys.iter().map(|k| format!("{}:{}", serde_json::to_string(k).unwrap(), stable(&o[*k]))).collect::<Vec<_>>().join(",")
            )
        }
        other => serde_json::to_string(other).unwrap(),
    }
}

impl DataQuery {
    pub fn new(op: &str, ty: Option<&str>, opts: Value) -> Self {
        let key = format!("{}|{}|{}", op, ty.unwrap_or(""), stable(&opts));
        Self { key, op: op.into(), ty: ty.map(String::from), opts }
    }
}

#[derive(Debug, Clone)]
pub struct SsrRequest {
    pub theme_dir: PathBuf,
    pub page: String,
    pub props: Value,
    /// Request-scoped context: fields, data (cache), request, site, user.
    pub ctx: Value,
}

#[derive(Debug, Clone, Default)]
pub struct ResponseHints {
    pub status: Option<u16>,
    pub redirect: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SsrOutput {
    pub head: String,
    pub body: String,
    pub misses: Vec<DataQuery>,
    pub response: ResponseHints,
}

#[async_trait::async_trait]
pub trait SsrEngine: Send + Sync {
    fn name(&self) -> &'static str;
    async fn render(&self, req: SsrRequest) -> anyhow::Result<SsrOutput>;
    /// Drop compiled module caches (after a rebuild).
    async fn invalidate(&self) -> anyhow::Result<()>;
}

type Pending = Arc<Mutex<HashMap<u64, oneshot::Sender<Value>>>>;

struct Worker {
    _child: Child,
    stdin: ChildStdin,
    pending: Pending,
}

pub struct NodeSsrEngine {
    node: String,
    script: PathBuf,
    timeout: Duration,
    worker: Mutex<Option<Worker>>,
    next_id: AtomicU64,
}

impl NodeSsrEngine {
    pub fn new(script: PathBuf) -> Self {
        Self {
            node: std::env::var("FUSE_NODE").unwrap_or_else(|_| "node".into()),
            script,
            timeout: Duration::from_secs(10),
            worker: Mutex::new(None),
            next_id: AtomicU64::new(1),
        }
    }

    /// Locate ssr-worker.mjs: $FUSE_SSR_WORKER, the Fuse repo (packages/theme-tooling) or an npm install
    /// (node_modules/@fuse-cms/theme-tooling) in the working directory.
    pub fn locate_script() -> PathBuf {
        if let Ok(p) = std::env::var("FUSE_SSR_WORKER") {
            return p.into();
        }
        let cands = [
            PathBuf::from("packages/theme-tooling/ssr-worker.mjs"),
            PathBuf::from("node_modules/@fuse-cms/theme-tooling/ssr-worker.mjs"),
        ];
        cands.iter().find(|p| p.exists()).cloned().unwrap_or_else(|| cands[0].clone())
    }

    async fn spawn(&self) -> anyhow::Result<Worker> {
        let mut child = Command::new(&self.node)
            .arg(&self.script)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .kill_on_drop(true)
            .spawn()
            .with_context(|| format!("failed to start `{} {}` (is Node installed?)", self.node, self.script.display()))?;
        let stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let pending: Pending = Arc::new(Mutex::new(HashMap::new()));
        let p2 = pending.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                if let Ok(v) = serde_json::from_str::<Value>(&line) {
                    if let Some(id) = v.get("id").and_then(|i| i.as_u64()) {
                        if let Some(tx) = p2.lock().await.remove(&id) {
                            let _ = tx.send(v);
                        }
                    }
                }
            }
            // worker died: fail everything in flight
            for (_, tx) in p2.lock().await.drain() {
                let _ = tx.send(json!({"ok": false, "error": "ssr worker exited"}));
            }
        });
        Ok(Worker { _child: child, stdin, pending })
    }

    async fn call(&self, mut msg: Value) -> anyhow::Result<Value> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        msg["id"] = json!(id);
        let (tx, rx) = oneshot::channel();
        {
            let mut guard = self.worker.lock().await;
            if guard.is_none() {
                *guard = Some(self.spawn().await?);
            }
            let w = guard.as_mut().unwrap();
            w.pending.lock().await.insert(id, tx);
            let mut line = serde_json::to_vec(&msg)?;
            line.push(b'\n');
            if let Err(e) = w.stdin.write_all(&line).await {
                *guard = None; // respawn next time
                return Err(anyhow!("ssr worker write failed: {e}"));
            }
            let _ = w.stdin.flush().await;
        }
        match tokio::time::timeout(self.timeout, rx).await {
            Ok(Ok(v)) => {
                if v["ok"].as_bool() == Some(true) {
                    Ok(v)
                } else {
                    let err = v["error"].as_str().unwrap_or("unknown ssr error").to_string();
                    if err.contains("worker exited") {
                        *self.worker.lock().await = None;
                    }
                    Err(anyhow!(err))
                }
            }
            Ok(Err(_)) => Err(anyhow!("ssr worker dropped request")),
            Err(_) => {
                *self.worker.lock().await = None; // kill_on_drop restarts a fresh worker
                Err(anyhow!("ssr render timed out"))
            }
        }
    }
}

#[async_trait::async_trait]
impl SsrEngine for NodeSsrEngine {
    fn name(&self) -> &'static str {
        "node-worker"
    }

    async fn render(&self, req: SsrRequest) -> anyhow::Result<SsrOutput> {
        let v = self
            .call(json!({
                "op": "render",
                "theme_dir": req.theme_dir,
                "page": req.page,
                "props": req.props,
                "ctx": req.ctx,
            }))
            .await?;
        let misses: Vec<DataQuery> = serde_json::from_value(v["misses"].clone()).unwrap_or_default();
        let r = &v["response"];
        Ok(SsrOutput {
            head: v["head"].as_str().unwrap_or("").to_string(),
            body: v["body"].as_str().unwrap_or("").to_string(),
            misses,
            response: ResponseHints {
                status: r["status"].as_u64().map(|s| s as u16),
                redirect: r["redirect"].as_str().map(String::from),
            },
        })
    }

    async fn invalidate(&self) -> anyhow::Result<()> {
        self.call(json!({"op": "invalidate"})).await.map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn key_matches_js() {
        let q = DataQuery::new("list", Some("article"), json!({"sort": "-published_at", "limit": 3}));
        assert_eq!(q.key, r#"list|article|{"limit":3,"sort":"-published_at"}"#);
        let q = DataQuery::new("get", Some("article"), json!({"slug": "hello"}));
        assert_eq!(q.key, r#"get|article|{"slug":"hello"}"#);
    }
}
