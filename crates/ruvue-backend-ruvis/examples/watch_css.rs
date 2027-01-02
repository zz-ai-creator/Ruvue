//! Run with cargo run -p ruvue-backend-ruvis --example watch_css
use ruvue_backend_ruvis::{WatchRevision, compile_watch};
use std::{fs, time::Instant};

fn main() {
    let root = std::env::temp_dir().join(format!("ruvue-watch-css-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    for size in [256, 1024] {
        let path = root.join("App.rv");
        let sheet = root.join("style.css");
        let nodes = (0..size)
            .map(|i| format!(r#"<button id="b{i}" class="c{}">Item {i}</button>"#, i % 16))
            .collect::<String>();
        fs::write(
            &path,
            format!(
                r#"<template width="800px" height="640px"><div>{nodes}</div></template>
<script lang="rust">struct State {{ value:i32 }} fn init()->State {{ State {{ value:0 }} }}</script>
<style src="./style.css"></style>"#
            ),
        )
        .unwrap();
        let fixed = (1..16)
            .map(|i| format!(".c{i} {{padding:{i}px}} .c{i}:hover {{color:blue}}"))
            .collect::<String>();
        let mut accepted = WatchRevision::default();
        for i in 0..7 {
            fs::write(&sheet, format!("{fixed}.c0 {{margin-left:{}px}}", i + 1)).unwrap();
            let mut reference = None;
            let mut candidate = None;
            for incremental in [i % 2 == 0, i % 2 != 0] {
                let start = Instant::now();
                let program = if incremental {
                    let (p, next) = accepted.compile(&path, None, Default::default()).unwrap();
                    candidate = Some(next);
                    p
                } else {
                    compile_watch(&path, None).unwrap()
                };
                let compile = start.elapsed();
                let view = program.development_ir("software", "desktop").unwrap();
                let built = start.elapsed();
                let bytes = serde_json::to_vec(&view).unwrap();
                let total = start.elapsed();
                println!(
                    "{}",
                    serde_json::json!({"nodes":size,"revision":i,"incremental":incremental,"compile_us":compile.as_micros(),"view_us":(built-compile).as_micros(),"serialize_us":(total-built).as_micros(),"total_us":total.as_micros(),"bytes":bytes.len(),"stages":candidate.as_ref().filter(|_|incremental).map(|c|&c.timings)})
                );
                if let Some(expected) = reference.take() {
                    assert!(bytes == expected, "document mismatch at {size}/{i}");
                } else {
                    reference = Some(bytes);
                }
            }
            accepted = candidate.unwrap();
            if i > 0 {
                assert!(accepted.timings.reused > 0);
            }
        }
    }
    for file in ["App.rv", "style.css"] {
        fs::remove_file(root.join(file)).unwrap();
    }
    fs::remove_dir(root).unwrap();
}
