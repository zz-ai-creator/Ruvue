//! Release compiler-only timings. Full serialization and semantic checks run outside the timer.
use ruvue_backend_ruvis::{WatchRevision, compile_watch};
use std::{fs, time::Instant};

fn main() {
    let root = std::env::temp_dir().join(format!("native-watch-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let path = root.join("App.rv");
    let sheet = root.join("style.css");
    let siblings = r#"<div class="cold"></div>"#.repeat(999);
    let mut prior = WatchRevision::default();
    let mut state = None;
    let mut behavior = None;
    let mut previous = Vec::new();
    for round in 0..8 {
        for kind in ["base", "noop", "css", "template", "rust", "recover"] {
            if kind == "recover" {
                fs::write(&path, "<template>").unwrap();
                assert!(prior.compile(&path, None, Default::default()).is_err());
            }
            let color = if matches!(kind, "base" | "noop" | "recover") {
                "#334455"
            } else {
                "#554433"
            };
            let extra = if matches!(kind, "template" | "rust" | "recover") {
                "<div/>"
            } else {
                ""
            };
            let initial = usize::from(matches!(kind, "rust" | "recover"));
            fs::write(
                &sheet,
                format!(".cold{{width:4px;height:4px}}.hot{{background-color:{color}}}"),
            )
            .unwrap();
            fs::write(
                &path,
                format!(
                    r#"<template><div class="hot"></div>{siblings}{extra}</template>
<script lang="rust">type State=i32; fn init()->State{{{initial}}}</script>
<style src="./style.css"></style>"#
                ),
            )
            .unwrap();
            let start = Instant::now();
            let (p, mut next) = prior.compile(&path, None, Default::default()).unwrap();
            let compiled = start.elapsed();
            let current = p.watch_behavior().unwrap();
            let frame = p.watch_frame("software", &mut next).unwrap();
            let delta = state.as_ref().and_then(|old| frame.changes(old));
            let elapsed = start.elapsed();
            let full_start = Instant::now();
            let full = compile_watch(&path, None).unwrap();
            let full_compile = full_start.elapsed();
            let bytes =
                serde_json::to_vec(&full.development_ir("software", "desktop").unwrap()).unwrap();
            let full_elapsed = full_start.elapsed();
            assert_eq!(current, full.watch_behavior().unwrap());
            assert!(
                bytes
                    == serde_json::to_vec(
                        &frame
                            .program()
                            .development_ir("software", "desktop")
                            .unwrap()
                    )
                    .unwrap()
            );
            let changed = behavior.as_ref() != Some(&current);
            if kind != "base" {
                assert_eq!(changed, kind == "rust", "{kind}");
                match kind {
                    "noop" => assert!(previous == bytes && delta.as_ref().unwrap().0.is_empty()),
                    "css" | "recover" => {
                        assert!(previous != bytes && delta.as_ref().unwrap().0.starts_with(b"!"))
                    }
                    "template" => assert!(delta.is_none()),
                    _ => {}
                }
                if let Some((_, size)) = &delta {
                    assert_eq!(*size, bytes.len());
                }
                if round > 0 {
                    println!(
                        "{}",
                        serde_json::json!({"case":kind,"compile_us":compiled.as_micros(),"decision_us":elapsed.as_micros(),"full_compile_us":full_compile.as_micros(),"full_us":full_elapsed.as_micros(),"stages":next.timings,"delta_bytes":delta.as_ref().map(|d|d.0.len()),"full_bytes":bytes.len(),"host_changed":changed})
                    );
                }
            }
            behavior = Some(current);
            state = Some(frame.accept(bytes.len()));
            previous = bytes;
            prior = next;
        }
    }
    fs::remove_dir_all(root).unwrap();
}
