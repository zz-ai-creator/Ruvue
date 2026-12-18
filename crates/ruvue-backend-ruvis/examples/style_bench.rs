use std::{path::Path, time::Instant};
fn main() {
    for arg in std::env::args().skip(1) {
        if arg == "--edits" {
            edits();
            continue;
        }
        let start_stats = ruvue_compiler::stylesheet_cache_stats();
        let mut samples = Vec::new();
        let mut size = 0;
        for _ in 0..31 {
            let start = Instant::now();
            let program =
                ruvue_backend_ruvis::compile_development(Path::new(&arg), false, None).unwrap();
            let ir = program
                .development_ir("quickjs", "software", "embed")
                .unwrap();
            size = serde_json::to_vec(&ir).unwrap().len();
            samples.push(start.elapsed().as_micros());
        }
        let end_stats = ruvue_compiler::stylesheet_cache_stats();
        println!(
            "parses={} hits={} cached_source_bytes={} entries={}",
            end_stats.parses - start_stats.parses,
            end_stats.hits - start_stats.hits,
            end_stats.source_bytes,
            end_stats.entries
        );
        let cold = samples.remove(0);
        samples.sort();
        println!(
            "{arg} cold={cold}us p50={}us p95={}us bytes={size}",
            samples[14], samples[28]
        );
    }
}

// Change a single declaration in an isolated copy. Compare resolved styles,
// since the interned pool may assign different indexes after a change.
fn edits() {
    use std::fs;
    let dir = Path::new("target").join(format!(
        "style-edits-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&dir).unwrap();
    for file in fs::read_dir("examples/typography").unwrap() {
        let file = file.unwrap();
        if file.file_type().unwrap().is_file() {
            fs::copy(file.path(), dir.join(file.file_name())).unwrap();
        }
    }
    let source = dir.join("presets.css");
    let original = fs::read_to_string(&source).unwrap();
    let compile = || {
        let doc = ruvue_backend_ruvis::compile_development(&dir.join("App.ruvue"), false, None)
            .unwrap()
            .development_ir("quickjs", "software", "embed")
            .unwrap();
        let bytes = serde_json::to_vec(&doc).unwrap().len();
        (doc, bytes)
    };
    let (first, bytes) = compile();
    let stats = ruvue_compiler::stylesheet_cache_stats();
    let resolved = |doc: &serde_json::Value| {
        doc["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|n| n["tag"] == "text")
            .map(|n| {
                n["styles"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|i| doc["styles"][i.as_u64().unwrap() as usize].clone())
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>()
    };
    let reference = resolved(&first);
    assert_eq!(reference.len(), 17);
    let mut samples = Vec::new();
    for i in 11..=40 {
        fs::write(
            &source,
            original.replacen("font-size: 10px", &format!("font-size: {i}px"), 1),
        )
        .unwrap();
        let t = Instant::now();
        let (next, _) = compile();
        samples.push(t.elapsed().as_micros());
        let styles = resolved(&next);
        assert_ne!(styles[0], reference[0]);
        assert_eq!(&styles[1..], &reference[1..]);
    }
    samples.sort();
    let end = ruvue_compiler::stylesheet_cache_stats();
    assert_eq!(end.parses - stats.parses, 30);
    println!(
        "edits=30 unchanged=480 p50={}us p95={}us bytes={bytes} cache={stats:?} -> {end:?}",
        samples[14], samples[28]
    );
}
