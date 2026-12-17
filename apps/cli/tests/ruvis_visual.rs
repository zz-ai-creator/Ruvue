use serde_json::{Value, json};
use std::{
    fs,
    path::Path,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
#[ignore = "Requires the Ruvis desktop development crate"]
fn native_image_comparison_preserves_baselines_and_reports_thresholds() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    let dir = std::env::temp_dir().join(format!(
        "ruvue-visual-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let baseline = dir.join("baseline.png");
    let diff = dir.join("diff.png");
    let scenario = dir.join("scenario.json");
    let run = |steps: Value, args: &[&str], ok: bool| {
        fs::write(&scenario, serde_json::to_vec(&steps).unwrap()).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_ruvue"))
            .current_dir(root.join("crates/ruvue-backend-ruvis/examples"))
            .env("RUVUE_CACHE_DIR", root.join("target/ruvue"))
            .args([
                "test",
                "Hello.ruvue",
                "--backend",
                "ruvis",
                "--json",
                "--theme",
                "light",
                "--scenario",
            ])
            .arg(&scenario)
            .args(args)
            .output()
            .unwrap();
        let result: Value = serde_json::from_slice(&output.stdout)
            .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&output.stderr)));
        assert_eq!(output.status.success(), ok, "{result}");
        assert_eq!(result["ok"], ok, "{result}");
        result
    };

    let exact = run(
        json!([
            {"screenshot":baseline},
            {"assertImage":{"baseline":baseline}}
        ]),
        &[],
        true,
    );
    assert_eq!(exact["engine"], "native");
    assert_eq!(exact["steps"][1]["diffPixels"], 0);
    let original = fs::read(&baseline).unwrap();

    // Keep the same physical surface but move the text by changing logical scale.
    let scaled = ["--width", "240", "--height", "90", "--scale", "2"];
    let mismatch = run(
        json!([{"assertImage":{"baseline":baseline,"diff":diff}}]),
        &scaled,
        false,
    );
    let message = mismatch["diagnostics"][0]["message"].as_str().unwrap();
    assert!(
        message.contains("Image mismatch")
            && message.contains("diffPixels")
            && message.contains("maxDelta"),
        "{message}"
    );
    assert_eq!(&fs::read(&diff).unwrap()[..8], b"\x89PNG\r\n\x1a\n");

    let measured = run(
        json!([{"assertImage":{"baseline":baseline,"maxDiffPixels":480*180}}]),
        &scaled,
        true,
    );
    let delta = measured["steps"][0]["maxDelta"].as_u64().unwrap();
    let count = measured["steps"][0]["diffPixels"].as_u64().unwrap();
    assert!(delta > 0 && count > 0);
    let thresholds = run(
        json!([
            {"assertImage":{"baseline":baseline,"tolerance":delta}},
            {"assertImage":{"baseline":baseline,"maxDiffPixels":count}}
        ]),
        &scaled,
        true,
    );
    assert_eq!(thresholds["steps"][0]["diffPixels"], 0);
    assert_eq!(thresholds["steps"][1]["diffPixels"], count);
    run(
        json!([{"assertImage":{"baseline":baseline,"tolerance":delta-1}}]),
        &scaled,
        false,
    );
    run(
        json!([{"assertImage":{"baseline":baseline,"maxDiffPixels":count-1}}]),
        &scaled,
        false,
    );
    let collision = run(
        json!([{"assertImage":{"baseline":baseline,"diff":dir.join(".").join("baseline.png")}}]),
        &[],
        false,
    );
    assert!(
        collision["diagnostics"][0]["message"]
            .as_str()
            .unwrap()
            .contains("Cannot create new diff")
    );
    assert_eq!(fs::read(&baseline).unwrap(), original);
    fs::remove_dir_all(dir).unwrap();
}
