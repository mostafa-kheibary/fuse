//! `cms.http`: outbound HTTP for plugins holding the `http.outbound` capability.
use crate::api::{json_to_lua, lua_to_json};
use crate::runtime::PluginCtx;
use mlua::{Lua, Table, Value as LV};
use serde_json::Value;
use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;

const MAX_BODY: usize = 5 * 1024 * 1024;

fn rt(msg: impl Into<String>) -> mlua::Error {
    mlua::Error::runtime(msg.into())
}

pub fn is_blocked_ip(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => v.is_loopback() || v.is_private() || v.is_link_local() || v.is_unspecified() || v.is_broadcast() || v.octets()[0] == 0 || (v.octets()[0] == 100 && (64..128).contains(&v.octets()[1])),
        IpAddr::V6(v) => {
            v.is_loopback() || v.is_unspecified() || (v.segments()[0] & 0xfe00) == 0xfc00 || (v.segments()[0] & 0xffc0) == 0xfe80
                || v.to_ipv4_mapped().map(|m| is_blocked_ip(&IpAddr::V4(m))).unwrap_or(false)
        }
    }
}

async fn do_request(
    method: String,
    url: String,
    headers: Vec<(String, String)>,
    body: Option<Vec<u8>>,
    timeout: Duration,
) -> Result<(u16, Vec<(String, String)>, Vec<u8>), String> {
    let parsed = reqwest::Url::parse(&url).map_err(|e| format!("invalid url: {e}"))?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err("only http/https urls are allowed".into());
    }
    let host = parsed.host_str().ok_or("url has no host")?.to_string();
    if host.eq_ignore_ascii_case("localhost") || host.ends_with(".localhost") || host.ends_with(".internal") {
        return Err("requests to local/internal hosts are blocked".into());
    }
    let port = parsed.port_or_known_default().unwrap_or(80);
    // Resolve and pin the address to avoid DNS rebinding between check and use.
    let addrs: Vec<_> = tokio::net::lookup_host((host.as_str(), port)).await.map_err(|e| format!("dns error: {e}"))?.collect();
    if addrs.is_empty() || addrs.iter().any(|a| is_blocked_ip(&a.ip())) {
        return Err("requests to private/loopback addresses are blocked".into());
    }
    let client = reqwest::Client::builder()
        .timeout(timeout)
        .redirect(reqwest::redirect::Policy::none())
        .resolve(&host, addrs[0])
        .build()
        .map_err(|e| e.to_string())?;
    let m = reqwest::Method::from_bytes(method.to_ascii_uppercase().as_bytes()).map_err(|_| "bad method")?;
    let mut rb = client.request(m, parsed);
    for (k, v) in headers {
        rb = rb.header(k, v);
    }
    if let Some(b) = body {
        rb = rb.body(b);
    }
    let mut resp = rb.send().await.map_err(|e| e.to_string())?;
    let status = resp.status().as_u16();
    let hdrs = resp.headers().iter().map(|(k, v)| (k.as_str().to_string(), v.to_str().unwrap_or("").to_string())).collect();
    let mut buf = Vec::new();
    while let Some(chunk) = resp.chunk().await.map_err(|e| e.to_string())? {
        if buf.len() + chunk.len() > MAX_BODY {
            return Err("response too large".into());
        }
        buf.extend_from_slice(&chunk);
    }
    Ok((status, hdrs, buf))
}

pub fn install(lua: &Lua, cms: &Table, ctx: &Arc<PluginCtx>) -> mlua::Result<()> {
    let http = lua.create_table()?;
    let c = ctx.clone();
    let request = move |lua: &Lua, opts: Table| -> mlua::Result<Table> {
        if !c.caps.contains("http.outbound") {
            return Err(rt(format!("permission denied: plugin '{}' lacks capability 'http.outbound'", c.id)));
        }
        let host = c.host.as_ref().ok_or_else(|| rt("http is not available"))?;
        let method: String = opts.get::<Option<String>>("method")?.unwrap_or_else(|| "GET".into());
        let url: String = opts.get("url")?;
        let mut headers: Vec<(String, String)> = Vec::new();
        if let Some(h) = opts.get::<Option<Table>>("headers")? {
            for p in h.pairs::<String, String>() {
                headers.push(p?);
            }
        }
        let mut body: Option<Vec<u8>> = None;
        if let Some(j) = opts.get::<Option<LV>>("json")? {
            let j = lua_to_json(lua, j)?;
            body = Some(j.to_string().into_bytes());
            if !headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("content-type")) {
                headers.push(("content-type".into(), "application/json".into()));
            }
        } else if let Some(b) = opts.get::<Option<String>>("body")? {
            body = Some(b.into_bytes());
        }
        let timeout = Duration::from_secs(opts.get::<Option<u64>>("timeout")?.unwrap_or(10).clamp(1, 30)).min(c.exec.remaining().max(Duration::from_secs(1)));
        let r = host.handle.block_on(do_request(method, url, headers, body, timeout)).map_err(rt)?;
        let t = lua.create_table()?;
        t.set("status", r.0 as i64)?;
        t.set("ok", (200..300).contains(&r.0))?;
        let ht = lua.create_table()?;
        for (k, v) in r.1 {
            ht.set(k, v)?;
        }
        t.set("headers", ht)?;
        let text = String::from_utf8_lossy(&r.2).to_string();
        if let Ok(j) = serde_json::from_slice::<Value>(&r.2) {
            t.set("json", json_to_lua(lua, &j)?)?;
        }
        t.set("body", text)?;
        Ok(t)
    };
    let request = Arc::new(request);
    {
        let r = request.clone();
        http.set("request", lua.create_function(move |lua, opts: Table| r(lua, opts))?)?;
    }
    for m in ["get", "delete"] {
        let r = request.clone();
        http.set(
            m,
            lua.create_function(move |lua, (url, opts): (String, Option<Table>)| {
                let o = opts.unwrap_or(lua.create_table()?);
                o.set("url", url)?;
                o.set("method", m.to_uppercase())?;
                r(lua, o)
            })?,
        )?;
    }
    for m in ["post", "put", "patch"] {
        let r = request.clone();
        http.set(
            m,
            lua.create_function(move |lua, (url, body, opts): (String, LV, Option<Table>)| {
                let o = opts.unwrap_or(lua.create_table()?);
                o.set("url", url)?;
                o.set("method", m.to_uppercase())?;
                match body {
                    LV::Table(_) => o.set("json", body)?,
                    LV::String(_) => o.set("body", body)?,
                    _ => {}
                }
                r(lua, o)
            })?,
        )?;
    }
    cms.set("http", http)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blocks_private() {
        assert!(is_blocked_ip(&"127.0.0.1".parse().unwrap()));
        assert!(is_blocked_ip(&"10.1.2.3".parse().unwrap()));
        assert!(is_blocked_ip(&"169.254.169.254".parse().unwrap()));
        assert!(is_blocked_ip(&"::1".parse().unwrap()));
        assert!(!is_blocked_ip(&"8.8.8.8".parse().unwrap()));
    }
}
