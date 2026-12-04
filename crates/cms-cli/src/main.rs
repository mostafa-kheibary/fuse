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
    /// Run the server and upload ./plugins and ./themes to it, re-uploading whatever changes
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
    /// Validate a plugin directory and upload it to the server (an archive is uploaded as is)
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
    /// Upload a theme directory or archive to the server, which builds it
    Install {
        path: PathBuf,
        #[arg(long)]
        activate: bool,
    },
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

// The project's extension sources. The server keeps installed copies under its DATA_DIR.
fn plugins_dir() -> PathBuf {
    PathBuf::from("plugins")
}
fn themes_dir() -> PathBuf {
    PathBuf::from("themes")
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
        "# SQLite at DATA_DIR/fuse.db unless DATABASE_URL is set:\n# DATABASE_URL=postgres://cms:password@localhost:5432/cms\nBIND_ADDR=0.0.0.0:3000\nDATA_DIR=./data\n# ADMIN_DIR=./admin/dist\n# First administrator, created at startup if missing:\nADMIN_EMAIL=admin@example.com\nADMIN_PASSWORD=change-me-now\n# CMS_URL=http://127.0.0.1:3000\n# CMS_EMAIL=admin@example.com\n# CMS_PASSWORD=change-me\n",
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
            std::fs::write(&out, pack(&dir, &[])?)?;
            println!("Packed {}", out.display());
            Ok(())
        }
        PluginCmd::Install { path, activate } => {
            let v = upload_plugin(&path)?;
            let id = v["id"].as_str().unwrap_or_default();
            if v["active"] == json!(true) {
                println!("{id} is active with the new version.");
            } else if activate {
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

/// Zip a directory in memory, leaving out `skip` folders at its top level.
fn pack(dir: &Path, skip: &[&str]) -> Result<Vec<u8>> {
    use std::io::Write;
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let walk = walkdir::WalkDir::new(dir).into_iter().filter_entry(|e| skip_entry(e) && !(e.depth() == 1 && skip.iter().any(|s| e.file_name() == *s)));
    for e in walk {
        let e = e?;
        if !e.file_type().is_file() {
            continue;
        }
        let rel = e.path().strip_prefix(dir)?.to_string_lossy().replace('\\', "/");
        z.start_file(rel, opts)?;
        z.write_all(&std::fs::read(e.path())?)?;
    }
    Ok(z.finish()?.into_inner())
}

/// A file name for the upload: the archive's own, or `<id>.zip` for a packed directory.
fn file_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "upload".into())
}

/// Validate a plugin directory and upload it as a zip, or upload an archive as is (the server
/// validates it). Returns the server's answer.
fn upload_plugin(path: &Path) -> Result<Value> {
    let (name, bytes) = if path.is_dir() {
        let (r, _) = validate::validate_plugin(path)?;
        print_report(path, &r);
        if !r.ok() {
            bail!("refusing to install an invalid plugin");
        }
        (format!("{}.zip", file_name(path)), pack(path, &[])?)
    } else {
        (file_name(path), std::fs::read(path).with_context(|| format!("reading {}", path.display()))?)
    };
    let v = api_upload("/api/v1/plugins/install", &name, bytes)?;
    let id = v["id"].as_str().ok_or_else(|| anyhow!("unexpected server response: {v}"))?;
    let verb = if v["upgraded"] == json!(true) { "Upgraded" } else { "Installed" };
    println!("{verb} plugin {id} {}", v["version"].as_str().unwrap_or(""));
    Ok(v)
}

/// Upload a theme directory (without its dist/, so the server builds it) or archive. Returns the
/// server's answer.
fn upload_theme(path: &Path) -> Result<Value> {
    let (name, bytes) = if path.is_dir() {
        let r = validate::validate_theme(path)?;
        print_report(path, &r);
        if !r.ok() {
            bail!("refusing to install an invalid theme");
        }
        (format!("{}.zip", file_name(path)), pack(path, &["dist"])?)
    } else {
        (file_name(path), std::fs::read(path).with_context(|| format!("reading {}", path.display()))?)
    };
    let v = api_upload("/api/v1/themes/install", &name, bytes)?;
    let id = v["id"].as_str().unwrap_or("?");
    let verb = if v["upgraded"] == json!(true) { "Upgraded" } else { "Installed" };
    println!("{verb} theme {id} {}", v["version"].as_str().unwrap_or(""));
    if v["built"] != json!(true) {
        println!("{}", v["build_log"].as_str().unwrap_or(""));
        println!("The theme is installed but its build failed; fix it and install again.");
    }
    Ok(v)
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
        ThemeCmd::Install { path, activate } => {
            let v = upload_theme(&path)?;
            if activate && v["built"] == json!(true) {
                let id = v["id"].as_str().unwrap_or_default();
                api_post(&format!("/api/v1/themes/{id}/activate"), json!({}))?;
                println!("Activated theme {id}");
            }
            Ok(())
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
    let tooling = match std::env::var_os("THEMES_TOOLING_DIR") {
        Some(dir) => PathBuf::from(dir),
        // the Fuse repo itself, or a project that installed the tooling from npm
        None => ["packages/theme-tooling", "node_modules/@fuse-cms/theme-tooling"]
            .iter()
            .map(|dir| PathBuf::from(*dir))
            .find(|dir| dir.is_dir())
            .unwrap_or_else(|| PathBuf::from("packages/theme-tooling")),
    };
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
                // absolute, because the build runs with the theme directory as its working directory
                c.arg(s.canonicalize().unwrap_or(s));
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

/// Plugin and theme directories of the project.
fn project_extensions() -> Vec<PathBuf> {
    let mut out = vec![];
    for (dir, manifest) in [(plugins_dir(), "plugin.json"), (themes_dir(), "theme.json")] {
        if let Ok(rd) = std::fs::read_dir(dir) {
            let mut found: Vec<_> = rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.join(manifest).is_file()).collect();
            found.sort();
            out.extend(found);
        }
    }
    out
}

fn dev(bind: &str) -> Result<()> {
    load_dotenv();
    // Upload to the server started here, as the administrator from .env unless CMS_EMAIL/CMS_PASSWORD are set.
    let base = format!("http://{}", bind.replace("0.0.0.0", "127.0.0.1"));
    std::env::set_var("CMS_URL", &base);
    for (var, fallback) in [("CMS_EMAIL", "ADMIN_EMAIL"), ("CMS_PASSWORD", "ADMIN_PASSWORD")] {
        if let (Err(_), Ok(v)) = (std::env::var(var), std::env::var(fallback)) {
            std::env::set_var(var, v);
        }
    }
    let mut c = server_cmd()?;
    c.env("BIND_ADDR", bind).env("CMS_DEV", "1").env("RUST_LOG", std::env::var("RUST_LOG").unwrap_or("info,cms=debug".into()));
    let mut child = c.stdin(Stdio::null()).spawn().context("spawning cms-server")?;
    // Wait for the server (a first `cargo run` may compile for a while).
    while ureq::get(&format!("{base}/healthz")).timeout(std::time::Duration::from_secs(2)).call().is_err() {
        if let Some(st) = child.try_wait()? {
            return exit_status(st);
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    println!("cms dev: uploading ./plugins and ./themes, then watching them (Ctrl-C to stop)");
    let mut seen: std::collections::HashMap<PathBuf, u128> = Default::default();
    loop {
        for dir in project_extensions() {
            let now = fingerprint(std::slice::from_ref(&dir));
            if seen.insert(dir.clone(), now) == Some(now) {
                continue;
            }
            let r = if dir.join("plugin.json").is_file() { upload_plugin(&dir).map(|_| ()) } else { upload_theme(&dir).map(|_| ()) };
            if let Err(e) = r {
                eprintln!("cms dev: {}: {e:#}", dir.display());
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(1000));
        if let Some(st) = child.try_wait()? {
            return exit_status(st);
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
    if Path::new("apps/admin/package.json").is_file() {
        println!("building admin UI");
        exit_status(Command::new("npm").args(["run", "build"]).current_dir("apps/admin").status()?)?;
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
    api_send(path, None, body.to_string().into_bytes())
}

/// POST a file as multipart/form-data (field `file`).
fn api_upload(path: &str, file_name: &str, bytes: Vec<u8>) -> Result<Value> {
    let boundary = format!("fuse-{:x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
    let head = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{}\"\r\nContent-Type: application/octet-stream\r\n\r\n",
        file_name.replace(['"', '\r', '\n'], "")
    );
    let mut body = head.into_bytes();
    body.extend_from_slice(&bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    api_send(path, Some(&format!("multipart/form-data; boundary={boundary}")), body)
}

/// POST `body` (JSON unless `content_type` says otherwise) with the CLI's credentials.
fn api_send(path: &str, content_type: Option<&str>, body: Vec<u8>) -> Result<Value> {
    let base = api_base();
    let mut req = ureq::post(&format!("{base}{path}")).set("Content-Type", content_type.unwrap_or("application/json"));
    if let Some(c) = session_cookie(&base)? {
        req = req.set("Cookie", &c);
    }
    match req.send_bytes(&body) {
        Ok(r) => Ok(r.into_json().unwrap_or(Value::Null)),
        Err(ureq::Error::Status(code, r)) => {
            let body = r.into_string().unwrap_or_default();
            let msg = serde_json::from_str::<Value>(&body).ok().and_then(|v| v["error"]["message"].as_str().map(String::from)).unwrap_or(body);
            let hint = if matches!(code, 401 | 403) { " (set CMS_EMAIL/CMS_PASSWORD or CMS_TOKEN for an admin user)" } else { "" };
            bail!("{path} returned HTTP {code}: {msg}{hint}")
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
