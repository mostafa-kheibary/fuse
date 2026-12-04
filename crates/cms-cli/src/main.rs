//! `cms` - Fuse CMS developer CLI.
mod templates;
mod testing;
mod validate;

use anyhow::{anyhow, bail, Context, Result};
use clap::{Parser, Subcommand};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const TYPE_FILES: &[(&str, &str)] = &[
    ("cms.lua", include_str!("../../../types/cms.lua")),
    ("cms.db.lua", include_str!("../../../types/cms.db.lua")),
    ("cms.routes.lua", include_str!("../../../types/cms.routes.lua")),
    ("cms.events.lua", include_str!("../../../types/cms.events.lua")),
    ("cms.admin.lua", include_str!("../../../types/cms.admin.lua")),
    ("cms.content.lua", include_str!("../../../types/cms.content.lua")),
    ("cms.jobs.lua", include_str!("../../../types/cms.jobs.lua")),
    ("cms.settings.lua", include_str!("../../../types/cms.settings.lua")),
    ("cms.entities.lua", include_str!("../../../types/cms.entities.lua")),
    ("cms.misc.lua", include_str!("../../../types/cms.misc.lua")),
];

#[derive(Parser)]
#[command(name = "cms", version, about = "Fuse CMS developer CLI")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Initialize a new Fuse project directory
    Init {
        #[arg(default_value = ".")]
        dir: PathBuf,
    },
    /// Run the server with plugin/theme watching and validation
    Dev {
        #[arg(long, default_value = "0.0.0.0:3000")]
        bind: String,
    },
    /// Validate and build plugins, themes, admin and (if in source tree) the server
    Build,
    /// Start the production server
    Start {
        #[arg(long)]
        bind: Option<String>,
    },
    /// Plugin commands
    #[command(subcommand)]
    Plugin(PluginCmd),
    /// Theme commands
    #[command(subcommand)]
    Theme(ThemeCmd),
    /// Database commands
    #[command(subcommand)]
    Db(DbCmd),
}

#[derive(Subcommand)]
enum PluginCmd {
    /// Scaffold a plugin in ./plugins/<id>
    Create {
        id: String,
        #[arg(long, short, default_value = "basic", value_parser = clap::builder::PossibleValuesParser::new(templates::PLUGIN_TEMPLATES))]
        template: String,
        #[arg(long)]
        name: Option<String>,
        #[arg(long, default_value = "plugins")]
        dir: PathBuf,
    },
    /// Copy a plugin directory (or .zip) into PLUGINS_DIR
    Install {
        path: PathBuf,
        #[arg(long)]
        activate: bool,
    },
    /// Activate an installed plugin (needs a running server)
    Activate { id: String },
    /// Deactivate a plugin (needs a running server)
    Deactivate { id: String },
    /// Validate plugin.json, Lua syntax and permissions (offline)
    Validate { plugin: String },
    /// Run tests/*.lua against a mock cms API (offline)
    Test { plugin: String },
    /// Package a plugin into <id>-<version>.zip
    Pack {
        plugin: String,
        #[arg(long, short)]
        out: Option<PathBuf>,
    },
}

#[derive(Subcommand)]
enum ThemeCmd {
    /// Scaffold a theme in ./themes/<id>
    Create {
        id: String,
        #[arg(long)]
        name: Option<String>,
        #[arg(long, default_value = "themes")]
        dir: PathBuf,
    },
    /// Compile a theme via the theme build tooling (node)
    Build { theme: String },
    /// Activate a theme (needs a running server)
    Activate { id: String },
}

#[derive(Subcommand)]
enum DbCmd {
    /// Run core and plugin migrations
    Migrate,
}

fn main() {
    if let Err(e) = run(Cli::parse()) {
        eprintln!("error: {e:#}");
        std::process::exit(1);
    }
}

fn run(cli: Cli) -> Result<()> {
    match cli.cmd {
        Cmd::Init { dir } => init(&dir),
        Cmd::Dev { bind } => dev(&bind),
        Cmd::Build => build(),
        Cmd::Start { bind } => {
            let mut c = server_cmd()?;
            if let Some(b) = bind {
                c.env("BIND_ADDR", b);
            }
            exit_status(c.status().context("starting cms-server")?)
        }
        Cmd::Plugin(p) => plugin(p),
        Cmd::Theme(t) => theme(t),
        Cmd::Db(DbCmd::Migrate) => {
            let mut c = server_cmd()?;
            c.arg("migrate");
            exit_status(c.status().context("running cms-server migrate")?)
        }
    }
}

fn exit_status(s: std::process::ExitStatus) -> Result<()> {
    if s.success() {
        Ok(())
    } else {
        bail!("process exited with {s}")
    }
}

fn env_dir(var: &str, default: &str) -> PathBuf {
    PathBuf::from(std::env::var(var).unwrap_or_else(|_| default.to_string()))
}
fn plugins_dir() -> PathBuf {
    env_dir("PLUGINS_DIR", "./plugins")
}
fn themes_dir() -> PathBuf {
    env_dir("THEMES_DIR", "./themes")
}

// ---------- scaffolding ----------

fn write_files(root: &Path, files: &[(String, String)], id: &str, name: &str) -> Result<()> {
    for (p, c) in files {
        let path = root.join(p);
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        std::fs::write(&path, templates::render(c, id, name))?;
    }
    Ok(())
}

fn title_case(id: &str) -> String {
    id.split(['-', '_'])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|h| h.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn write_types(dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    for (n, c) in TYPE_FILES {
        std::fs::write(dir.join(n), c)?;
    }
    Ok(())
}

fn init(dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    for d in ["plugins", "themes", "data", "types"] {
        std::fs::create_dir_all(dir.join(d))?;
    }
    write_types(&dir.join("types"))?;
    let put = |p: &str, c: &str| -> Result<()> {
        let path = dir.join(p);
        if path.exists() {
            println!("skip   {p} (exists)");
        } else {
            std::fs::write(path, c)?;
            println!("create {p}");
        }
        Ok(())
    };
    put(
        ".env",
        "DATABASE_URL=postgres://cms:password@localhost:5432/cms\nBIND_ADDR=0.0.0.0:3000\nDATA_DIR=./data\nPLUGINS_DIR=./plugins\nTHEMES_DIR=./themes\nADMIN_DIR=./admin/dist\n# CMS_URL=http://127.0.0.1:3000\n# CMS_EMAIL=admin@example.com\n# CMS_PASSWORD=change-me\n",
    )?;
    put(
        ".luarc.json",
        "{\n  \"runtime.version\": \"Lua 5.4\",\n  \"workspace.library\": [\"./types\"],\n  \"diagnostics.globals\": [\"cms\", \"plugin\"]\n}\n",
    )?;
    put(".gitignore", "data/\nnode_modules/\n.env\n*.zip\n")?;
    println!("Project ready. Next: cms plugin create hello && cms dev");
    Ok(())
}

fn plugin_create(id: &str, template: &str, name: Option<String>, dir: &Path) -> Result<()> {
    if !validate::valid_id(id) {
        bail!("invalid plugin id `{id}` (lowercase letters, digits and _; start with a letter; max 32)");
    }
    let root = dir.join(id);
    if root.exists() {
        bail!("{} already exists", root.display());
    }
    let files = templates::plugin_files(template).ok_or_else(|| anyhow!("unknown template {template}"))?;
    let name = name.unwrap_or_else(|| title_case(id));
    write_files(&root, &files, id, &name)?;
    println!("Created {} plugin at {}", template, root.display());
    let (r, _) = validate::validate_plugin(&root)?;
    print_report(&root, &r);
    Ok(())
}

// ---------- plugin commands ----------

fn resolve_plugin(p: &str) -> Result<PathBuf> {
    let direct = PathBuf::from(p);
    if direct.join("plugin.json").is_file() {
        return Ok(direct);
    }
    let by_id = plugins_dir().join(p);
    if by_id.join("plugin.json").is_file() {
        return Ok(by_id);
    }
    bail!("plugin `{p}` not found (looked in ./{p} and {})", by_id.display())
}

fn print_report(root: &Path, r: &validate::Report) {
    for w in &r.warnings {
        println!("warn  {w}");
    }
    for e in &r.errors {
        println!("error {e}");
    }
    if r.ok() {
        println!("ok    {} is valid ({} warning(s))", root.display(), r.warnings.len());
    }
}

fn plugin(c: PluginCmd) -> Result<()> {
    match c {
        PluginCmd::Create { id, template, name, dir } => plugin_create(&id, &template, name, &dir),
        PluginCmd::Validate { plugin } => {
            let dir = resolve_plugin(&plugin)?;
            let (r, _) = validate::validate_plugin(&dir)?;
            print_report(&dir, &r);
            if r.ok() { Ok(()) } else { bail!("validation failed with {} error(s)", r.errors.len()) }
        }
        PluginCmd::Test { plugin } => {
            let dir = resolve_plugin(&plugin)?;
            let (r, m) = validate::validate_plugin(&dir)?;
            if !r.ok() {
                print_report(&dir, &r);
                bail!("fix validation errors before testing");
            }
            let main = m.and_then(|m| m["main"].as_str().map(String::from)).unwrap_or("main.lua".into());
            let o = testing::run_plugin_tests(&dir, &main)?;
            println!("{} passed, {} failed", o.passed, o.failed);
            if o.failed > 0 { bail!("tests failed") } else { Ok(()) }
        }
        PluginCmd::Pack { plugin, out } => {
            let dir = resolve_plugin(&plugin)?;
            let (r, m) = validate::validate_plugin(&dir)?;
            if !r.ok() {
                print_report(&dir, &r);
                bail!("refusing to pack an invalid plugin");
            }
            let m = m.unwrap();
            let out = out.unwrap_or_else(|| PathBuf::from(format!("{}-{}.zip", m["id"].as_str().unwrap(), m["version"].as_str().unwrap())));
            pack(&dir, &out)?;
            println!("Packed {}", out.display());
            Ok(())
        }
        PluginCmd::Install { path, activate } => {
            let src = if path.extension().is_some_and(|e| e == "zip") {
                let tmp = std::env::temp_dir().join(format!("fuse-install-{}", std::process::id()));
                unzip(&path, &tmp)?;
                tmp
            } else {
                path
            };
            let (r, m) = validate::validate_plugin(&src)?;
            print_report(&src, &r);
            if !r.ok() {
                bail!("refusing to install an invalid plugin");
            }
            let m = m.unwrap();
            let id = m["id"].as_str().unwrap().to_string();
            let dest = plugins_dir().join(&id);
            let same = dest.canonicalize().ok().is_some_and(|d| src.canonicalize().ok() == Some(d));
            if !same {
                if dest.exists() {
                    std::fs::remove_dir_all(&dest)?;
                }
                copy_dir(&src, &dest)?;
            }
            println!("Installed {id} {} into {}", m["version"], dest.display());
            if activate {
                api_post(&format!("/api/v1/plugins/{id}/activate"), json!({}))?;
                println!("Activated {id}");
            } else {
                println!("Run `cms plugin activate {id}` to enable it.");
            }
            Ok(())
        }
        PluginCmd::Activate { id } => {
            api_post(&format!("/api/v1/plugins/{id}/activate"), json!({}))?;
            println!("Activated {id}");
            Ok(())
        }
        PluginCmd::Deactivate { id } => {
            api_post(&format!("/api/v1/plugins/{id}/deactivate"), json!({}))?;
            println!("Deactivated {id} (data retained)");
            Ok(())
        }
    }
}

fn skip_entry(e: &walkdir::DirEntry) -> bool {
    let n = e.file_name().to_string_lossy();
    !(n == "node_modules" || n == ".git" || n.ends_with(".zip"))
}

fn copy_dir(src: &Path, dst: &Path) -> Result<()> {
    for e in walkdir::WalkDir::new(src).into_iter().filter_entry(skip_entry) {
        let e = e?;
        let rel = e.path().strip_prefix(src)?;
        let to = dst.join(rel);
        if e.file_type().is_dir() {
            std::fs::create_dir_all(&to)?;
        } else {
            std::fs::copy(e.path(), &to)?;
        }
    }
    Ok(())
}

fn pack(dir: &Path, out: &Path) -> Result<()> {
    use std::io::Write;
    let file = std::fs::File::create(out)?;
    let mut z = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let out_abs = out.canonicalize()?;
    for e in walkdir::WalkDir::new(dir).into_iter().filter_entry(skip_entry) {
        let e = e?;
        if !e.file_type().is_file() || e.path().canonicalize()? == out_abs {
            continue;
        }
        let rel = e.path().strip_prefix(dir)?.to_string_lossy().replace('\\', "/");
        z.start_file(rel, opts)?;
        z.write_all(&std::fs::read(e.path())?)?;
    }
    z.finish()?;
    Ok(())
}

fn unzip(zip_path: &Path, dst: &Path) -> Result<()> {
    let mut a = zip::ZipArchive::new(std::fs::File::open(zip_path)?)?;
    if dst.exists() {
        std::fs::remove_dir_all(dst)?;
    }
    for i in 0..a.len() {
        let mut f = a.by_index(i)?;
        let Some(rel) = f.enclosed_name() else { continue };
        let to = dst.join(rel);
        if f.is_dir() {
            std::fs::create_dir_all(&to)?;
        } else {
            if let Some(p) = to.parent() {
                std::fs::create_dir_all(p)?;
            }
            std::io::copy(&mut f, &mut std::fs::File::create(&to)?)?;
        }
    }
    Ok(())
}

// ---------- themes ----------

fn theme(c: ThemeCmd) -> Result<()> {
    match c {
        ThemeCmd::Create { id, name, dir } => {
            if !validate::valid_theme_id(&id) {
                bail!("invalid theme id `{id}`");
            }
            let root = dir.join(&id);
            if root.exists() {
                bail!("{} already exists", root.display());
            }
            write_files(&root, &templates::theme_files(), &id, &name.unwrap_or_else(|| title_case(&id)))?;
            println!("Created theme at {}", root.display());
            Ok(())
        }
        ThemeCmd::Build { theme } => {
            let dir = if Path::new(&theme).join("theme.json").is_file() { PathBuf::from(&theme) } else { themes_dir().join(&theme) };
            let r = validate::validate_theme(&dir)?;
            print_report(&dir, &r);
            if !r.ok() {
                bail!("theme is invalid");
            }
            build_theme(&dir)
        }
        ThemeCmd::Activate { id } => {
            api_post(&format!("/api/v1/themes/{id}/activate"), json!({}))?;
            println!("Activated theme {id}");
            Ok(())
        }
    }
}

/// Theme compilation is owned by the theme tooling (node). Override with CMS_THEME_BUILD ("node path/to/build.mjs").
fn build_theme(dir: &Path) -> Result<()> {
    let dir = dir.canonicalize()?;
    let tooling = env_dir("THEMES_TOOLING_DIR", "./themes-tooling");
    let mut cmd = if let Ok(custom) = std::env::var("CMS_THEME_BUILD") {
        let mut parts = custom.split_whitespace();
        let mut c = Command::new(parts.next().ok_or_else(|| anyhow!("CMS_THEME_BUILD is empty"))?);
        c.args(parts);
        c
    } else {
        let script = ["build.mjs", "bin/build.mjs", "src/build.mjs", "build.js"]
            .iter()
            .map(|s| tooling.join(s))
            .find(|p| p.is_file());
        match script {
            Some(s) => {
                let mut c = Command::new("node");
                c.arg(s);
                c
            }
            None if dir.join("package.json").is_file() => {
                let mut c = Command::new("npm");
                c.args(["run", "build"]);
                c
            }
            None => bail!("no theme build tooling found (set THEMES_TOOLING_DIR or CMS_THEME_BUILD)"),
        }
    };
    cmd.arg(&dir).current_dir(&dir);
    if cmd.get_program() == "npm" {
        cmd = Command::new("npm");
        cmd.args(["run", "build"]).current_dir(&dir);
    }
    exit_status(cmd.status().context("running theme build")?)
}

// ---------- server / dev / build ----------

fn server_cmd() -> Result<Command> {
    load_dotenv();
    let exe_name = if cfg!(windows) { "cms-server.exe" } else { "cms-server" };
    if let Ok(me) = std::env::current_exe() {
        if let Some(p) = me.parent().map(|d| d.join(exe_name)).filter(|p| p.is_file()) {
            return Ok(Command::new(p));
        }
    }
    if let Ok(p) = std::env::var("CMS_SERVER_BIN") {
        return Ok(Command::new(p));
    }
    if Path::new("Cargo.toml").is_file() && Path::new("crates/cms-server").is_dir() {
        let mut c = Command::new("cargo");
        c.args(["run", "-q", "-p", "cms-server", "--"]);
        return Ok(c);
    }
    Ok(Command::new("cms-server"))
}

fn load_dotenv() {
    if let Ok(s) = std::fs::read_to_string(".env") {
        for l in s.lines() {
            let l = l.trim();
            if l.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = l.split_once('=') {
                if std::env::var_os(k.trim()).is_none() {
                    std::env::set_var(k.trim(), v.trim());
                }
            }
        }
    }
}

fn validate_all_plugins() -> Result<usize> {
    let mut bad = 0;
    if let Ok(rd) = std::fs::read_dir(plugins_dir()) {
        let mut dirs: Vec<_> = rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.join("plugin.json").is_file()).collect();
        dirs.sort();
        for d in dirs {
            let (r, _) = validate::validate_plugin(&d)?;
            print_report(&d, &r);
            if !r.ok() {
                bad += 1;
            }
        }
    }
    Ok(bad)
}

fn fingerprint(dirs: &[PathBuf]) -> u128 {
    let mut h: u128 = 0;
    for d in dirs {
        for e in walkdir::WalkDir::new(d).into_iter().filter_entry(skip_entry).flatten() {
            if let Ok(m) = e.metadata() {
                if let Ok(t) = m.modified().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).map_err(std::io::Error::other)) {
                    h = h.wrapping_add(t.as_nanos()).wrapping_add(m.len() as u128);
                }
            }
        }
    }
    h
}

fn dev(bind: &str) -> Result<()> {
    load_dotenv();
    println!("cms dev: validating plugins");
    validate_all_plugins()?;
    let mut c = server_cmd()?;
    c.env("BIND_ADDR", bind).env("CMS_DEV", "1").env("RUST_LOG", std::env::var("RUST_LOG").unwrap_or("info,cms=debug".into()));
    let mut child = c.stdin(Stdio::null()).spawn().context("spawning cms-server")?;
    let dirs = vec![plugins_dir(), themes_dir()];
    let mut last = fingerprint(&dirs);
    println!("cms dev: watching {} and {} (Ctrl-C to stop)", dirs[0].display(), dirs[1].display());
    loop {
        std::thread::sleep(std::time::Duration::from_millis(1000));
        if let Some(st) = child.try_wait()? {
            return exit_status(st);
        }
        let now = fingerprint(&dirs);
        if now != last {
            last = now;
            println!("cms dev: change detected");
            let _ = validate_all_plugins();
            // best effort hot reload; servers without the endpoint just ignore it
            if api_post("/api/v1/plugins/reload", json!({})).is_err() {
                println!("cms dev: (hot reload endpoint unavailable; restart the plugin via `cms plugin activate`)");
            }
        }
    }
}

fn build() -> Result<()> {
    let bad = validate_all_plugins()?;
    if bad > 0 {
        bail!("{bad} plugin(s) failed validation");
    }
    if let Ok(rd) = std::fs::read_dir(plugins_dir()) {
        for e in rd.flatten() {
            if e.path().join("package.json").is_file() && e.path().join("src").is_dir() {
                println!("building plugin components in {}", e.path().display());
                exit_status(Command::new("npm").args(["run", "build"]).current_dir(e.path()).status()?)?;
            }
        }
    }
    if let Ok(rd) = std::fs::read_dir(themes_dir()) {
        for e in rd.flatten() {
            if e.path().join("theme.json").is_file() {
                println!("building theme {}", e.path().display());
                build_theme(&e.path())?;
            }
        }
    }
    if Path::new("admin/package.json").is_file() {
        println!("building admin UI");
        exit_status(Command::new("npm").args(["run", "build"]).current_dir("admin").status()?)?;
    }
    if Path::new("crates/cms-server").is_dir() {
        println!("building cms-server (release)");
        exit_status(Command::new("cargo").args(["build", "--release", "-p", "cms-server"]).status()?)?;
    }
    Ok(())
}

// ---------- HTTP API ----------

fn api_base() -> String {
    load_dotenv();
    std::env::var("CMS_URL").unwrap_or_else(|_| "http://127.0.0.1:3000".into()).trim_end_matches('/').to_string()
}

fn session_cookie(base: &str) -> Result<Option<String>> {
    if let Ok(t) = std::env::var("CMS_TOKEN") {
        return Ok(Some(format!("fuse_session={t}")));
    }
    let (Ok(email), Ok(password)) = (std::env::var("CMS_EMAIL"), std::env::var("CMS_PASSWORD")) else {
        return Ok(None);
    };
    let resp = ureq::post(&format!("{base}/api/v1/auth/login"))
        .send_json(json!({ "email": email, "password": password }))
        .map_err(|e| anyhow!("login failed: {e}"))?;
    for h in resp.all("set-cookie") {
        if let Some(c) = h.split(';').next().filter(|c| c.starts_with("fuse_session=")) {
            return Ok(Some(c.to_string()));
        }
    }
    bail!("login succeeded but no fuse_session cookie was returned")
}

fn api_post(path: &str, body: Value) -> Result<Value> {
    let base = api_base();
    let mut req = ureq::post(&format!("{base}{path}"));
    if let Some(c) = session_cookie(&base)? {
        req = req.set("Cookie", &c);
    }
    match req.send_json(body) {
        Ok(r) => Ok(r.into_json().unwrap_or(Value::Null)),
        Err(ureq::Error::Status(code, r)) => {
            let body = r.into_string().unwrap_or_default();
            bail!("{path} returned HTTP {code}: {body} (set CMS_EMAIL/CMS_PASSWORD or CMS_TOKEN for an admin user)")
        }
        Err(e) => bail!("cannot reach the server at {base}: {e} (is `cms start` running? set CMS_URL)"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_template_validates() {
        for t in templates::PLUGIN_TEMPLATES {
            let dir = std::env::temp_dir().join(format!("fuse-cli-test-{}-{t}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            plugin_create("demo_plugin", t, None, &dir).unwrap();
            let (r, _) = validate::validate_plugin(&dir.join("demo_plugin")).unwrap();
            assert!(r.ok(), "{t}: {:?}", r.errors);
            let o = testing::run_plugin_tests(&dir.join("demo_plugin"), "main.lua").unwrap();
            assert_eq!(o.failed, 0, "{t}");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}
