use ruvue_backend_ruvis::Adapter;
use std::{env, fs, path::Path, process::ExitCode};
fn run() -> Result<serde_json::Value, String> {
    let args = env::args_os().skip(1).collect::<Vec<_>>();
    let [catalog, entry] = args.as_slice() else {
        return Err("Usage: ruvue-ruvis-check CAPABILITIES.json ENTRY.ruvue".into());
    };
    let bytes = fs::read(catalog).map_err(|e| e.to_string())?;
    let adapter = Adapter::from_json(&bytes)?;
    match adapter.resolve(Path::new(entry)) {
        Ok(graph) => Ok(serde_json::json!({"ok":true,"graph":graph})),
        Err(d) => Ok(serde_json::json!({"ok":false,"diagnostics":[d]})),
    }
}
fn main() -> ExitCode {
    let result = run().unwrap_or_else(
        |message| serde_json::json!({"ok":false,"diagnostics":[{"message":message}]}),
    );
    println!("{result}");
    if result["ok"] == true {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
