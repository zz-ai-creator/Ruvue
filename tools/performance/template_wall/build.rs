// The instrumented crate lives in the benchmark output directory. Leave the
// generated framework and product host untouched everywhere else.
use std::{env, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=src/probe.inc");
    ruvue_build::compile_rust()?;
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let generated = out.join("app.rs");
    let mut src = fs::read_to_string(&generated)?;
    for (from, to) in [
        (
            r#"std::io::Cursor::new(include_bytes!(concat!(env!("OUT_DIR"), "/app.rvui")).as_slice())"#,
            r#"std::fs::File::open(std::env::var_os("WALL_VIEW").expect("WALL_VIEW")).expect("view file")"#,
        ),
        (
            "let endpoint = wake.clone();",
            "let endpoint = wake.clone();let ui_thread=std::thread::current();",
        ),
        (
            "if let Some(w) = endpoint.get() {",
            "ui_thread.unpark();if let Some(w) = endpoint.get() {",
        ),
        (
            r#"scene.apply(changes).map_err(|e| format!("{e:?}"))?"#,
            r#"let count=changes.len();
            let before_apply=std::time::Instant::now();
            WALL_ARRIVAL.set(Some(before_apply));
            scene.apply(changes).map_err(|e|format!("{e:?}"))?;
            if count>0 {
                WALL_APPLY.set(WALL_APPLY.get()+before_apply.elapsed().as_nanos());
                WALL_CHANGES.set(WALL_CHANGES.get()+count);
            }"#,
        ),
        (
            "fn desktop_parts(",
            r#"include!(concat!(env!("CARGO_MANIFEST_DIR"),"/src/probe.inc")); fn desktop_parts("#,
        ),
        ("ruvue_ui::run()", "ruvue_ui::wall_probe()"),
    ] {
        assert_eq!(
            src.matches(from).count(),
            1,
            "host instrumentation drift: {from}"
        );
        src = src.replacen(from, to, 1);
    }
    fs::write(generated, src)?;
    Ok(())
}
