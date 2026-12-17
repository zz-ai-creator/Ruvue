fn main() {
    println!("cargo:rerun-if-env-changed=RUVUE_MOUNTS");
    let cli =
        std::env::var("RUVUE_CLI").expect("Set RUVUE_CLI to the absolute path of the compiler");
    println!("cargo:rerun-if-env-changed=RUVUE_CLI");
    println!("cargo:rerun-if-changed={cli}");
    println!("cargo:rerun-if-changed=../../../../examples/people");
    println!("cargo:rerun-if-changed=Geometry.ruvue");
    println!("cargo:rerun-if-changed=../../../../examples/recorder");
    let dir = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    for (input, file) in [
        ("../../../../examples/people/People.ruvue", "People.slint"),
        (
            "../../../../examples/recorder/Recorder.ruvue",
            "Recorder.slint",
        ),
        (
            "../../../../examples/recorder/Confirm.ruvue",
            "Confirm.slint",
        ),
        (
            "../../../../examples/settings/Settings.ruvue",
            "Settings.slint",
        ),
        (
            "../../../../examples/bindings/Bindings.ruvue",
            "Bindings.slint",
        ),
        ("../../../../examples/events/Events.ruvue", "Events.slint"),
        ("Geometry.ruvue", "Geometry.slint"),
    ] {
        if input.starts_with("..") {
            println!(
                "cargo:rerun-if-changed={}",
                std::path::Path::new(input).parent().unwrap().display()
            );
        }
        let code = std::process::Command::new(&cli)
            .args(["emit", input, "--target", "slint"])
            .output()
            .unwrap();
        assert!(
            code.status.success(),
            "{}",
            String::from_utf8_lossy(&code.stderr)
        );
        let mut source = String::from_utf8(code.stdout).unwrap();
        if matches!(file, "People.slint" | "Geometry.slint") {
            source=source.replace("export component App inherits Window {","export component App inherits Window { out property <bool> dark: Palette.color-scheme == ColorScheme.dark;");
        }
        if file != "People.slint" {
            source = source.replace(
                "export component App inherits",
                &format!(
                    "export component {} inherits",
                    file.trim_end_matches(".slint")
                ),
            );
        }
        std::fs::write(dir.join(file), source).unwrap();
    }
    println!("cargo:rerun-if-changed=Reference.slint");
    std::fs::copy("Reference.slint", dir.join("Reference.slint")).unwrap();
    println!("cargo:rerun-if-changed=State.slint");
    std::fs::copy("State.slint", dir.join("State.slint")).unwrap();
    let path = dir.join("App.slint");
    std::fs::write(
        &path,
        r#"
 export { Settings } from "Settings.slint";
 export { Events } from "Events.slint";
 export { Bindings } from "Bindings.slint";
 export { Recorder } from "Recorder.slint";
 export { Confirm } from "Confirm.slint";
 export { Geometry } from "Geometry.slint";
 export { Reference } from "Reference.slint";
 export { App } from "People.slint";
 export { SettingsControl, RowsControl } from "State.slint";
 "#,
    )
    .unwrap();
    slint_build::compile_with_config(
        path,
        slint_build::CompilerConfiguration::new()
            .with_debug_info(true)
            .with_edition((1, 19)),
    )
    .unwrap();
}
