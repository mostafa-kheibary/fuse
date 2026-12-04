//! `cms plugin test`: runs tests/*.lua against a mock `cms` API (no server, no DB).
use anyhow::Result;
use mlua::{Function, Lua, Table};
use std::path::Path;

const PRELUDE: &str = include_str!("mock_cms.lua");

pub struct Outcome {
    pub passed: usize,
    pub failed: usize,
}

pub fn run_plugin_tests(dir: &Path, main: &str) -> Result<Outcome> {
    let tests_dir = dir.join("tests");
    let mut files: Vec<_> = if tests_dir.is_dir() {
        std::fs::read_dir(&tests_dir)?
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "lua"))
            .collect()
    } else {
        vec![]
    };
    files.sort();
    let mut out = Outcome { passed: 0, failed: 0 };
    if files.is_empty() {
        println!("no tests found in {}", tests_dir.display());
        return Ok(out);
    }
    for f in files {
        let lua = Lua::new();
        let g = lua.globals();
        lua.load(PRELUDE).set_name("mock_cms.lua").exec()?;
        let main_src = std::fs::read_to_string(dir.join(main))?;
        if let Err(e) = lua.load(&main_src).set_name(main).exec() {
            println!("FAIL {} (loading {main}): {e}", f.display());
            out.failed += 1;
            continue;
        }
        let src = std::fs::read_to_string(&f)?;
        if let Err(e) = lua.load(&src).set_name(f.file_name().unwrap().to_string_lossy().to_string()).exec() {
            println!("FAIL {}: {e}", f.display());
            out.failed += 1;
            continue;
        }
        let tests: Table = g.get("__tests")?;
        for pair in tests.sequence_values::<Table>() {
            let t = pair?;
            let name: String = t.get("name")?;
            let func: Function = t.get("fn")?;
            match func.call::<()>(()) {
                Ok(()) => {
                    println!("ok   {name}");
                    out.passed += 1;
                }
                Err(e) => {
                    println!("FAIL {name}: {e}");
                    out.failed += 1;
                }
            }
        }
    }
    Ok(out)
}
