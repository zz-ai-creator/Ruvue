//! End-to-end regression gate. Uses the same host and build cache as the CLI.
use std::{fs, path::Path, process::Command};

fn verify(input: &str, options: &[&str]) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    let run = |command: &str| {
        let mut cli = Command::new(env!("CARGO_BIN_EXE_ruvue"));
        cli.current_dir(root)
            .env("RUVUE_OUTPUT_DIR", root.join("target/ruvue/verification"))
            .args([command, input])
            .args(options);
        if command == "emit" {
            cli.args(["--target", "slint"]);
        }
        let output = cli.output().unwrap();
        assert!(
            output.status.success(),
            "{command} {input} failed\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        output.stdout
    };
    let expected = run("emit");
    let path = String::from_utf8(run("build")).unwrap();
    let binary = Path::new(path.trim());
    assert!(
        binary.is_file() && binary.metadata().unwrap().len() > 0,
        "{input}"
    );
    let generated = fs::read(binary.with_file_name("App.slint")).unwrap();
    assert!(expected == generated, "emit and build differ for {input}");
    eprintln!("verified {input}");
}

// Keep builds serial because the generated applications share a Cargo target.
#[test]
#[ignore = "builds native Slint applications"]
fn native_examples() {
    for entry in [
        "hello-world/App",
        "layouts/LayoutDemo",
        "settings/Settings",
        "bindings/Bindings",
        "events/Events",
        "people/People",
        "recorder/Recorder",
        "recorder/Confirm",
    ] {
        verify(&format!("examples/{entry}.ruvue"), &[]);
    }
    verify("crates/ruvue-compiler/tests/ui/Numeric.ruvue", &[]);
    verify(
        "examples/registry/RegistryDemo.ruvue",
        &["--lib", "Kit=examples/registry/vendor/index.slint"],
    );
}

#[test]
#[ignore = "builds a Slint software renderer and runs headless UI checks"]
fn native_p1() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    let status = Command::new(env!("CARGO"))
        .current_dir(root)
        .env("RUVUE_CLI", env!("CARGO_BIN_EXE_ruvue"))
        .args([
            "run",
            "--locked",
            "--manifest-path",
            "crates/ruvue-compiler/tests/native-p1/Cargo.toml",
            "--target-dir",
            "target/ruvue/cargo",
        ])
        .status()
        .unwrap();
    assert!(status.success());
}
