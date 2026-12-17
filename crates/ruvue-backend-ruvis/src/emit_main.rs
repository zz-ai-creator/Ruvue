use std::{env, path::Path, process::ExitCode};

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let live = args.first().is_some_and(|a| a == "--live");
    let [entry, switches @ ..] = &args[usize::from(live)..] else {
        eprintln!("Usage: ruvue-ruvis-emit [--live] ENTRY.ruvue [SWITCH_REF ...]");
        return ExitCode::FAILURE;
    };
    let switches = switches
        .iter()
        .map(|v| v.to_str().unwrap_or(""))
        .collect::<Vec<_>>();
    let result = if live {
        ruvue_backend_ruvis::compile_live(Path::new(entry), &switches)
    } else {
        ruvue_backend_ruvis::compile_with_switches(Path::new(entry), &switches).map(|ui| ui.rust())
    };
    match result {
        Ok(code) => {
            print!("{code}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{}", serde_json::to_string(&error).unwrap());
            ExitCode::FAILURE
        }
    }
}
