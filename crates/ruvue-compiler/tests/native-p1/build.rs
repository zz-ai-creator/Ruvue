fn main() {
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
        ("../../../../examples/recorder/Confirm.ruvue", "Confirm.slint"),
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
        std::fs::write(dir.join(file), code.stdout).unwrap();
    }
    println!("cargo:rerun-if-changed=Reference.slint");
    std::fs::copy("Reference.slint", dir.join("Reference.slint")).unwrap();
    println!("cargo:rerun-if-changed=State.slint");
    std::fs::copy("State.slint", dir.join("State.slint")).unwrap();
    let path = dir.join("App.slint");
    std::fs::write(&path,r#"
 import { App as Prefs } from "Settings.slint";
 import { App as Forms } from "Bindings.slint";
 import { App as Submit } from "Events.slint";
 export component Settings inherits Prefs {}
 export component Bindings inherits Forms {}
 export component Events inherits Submit {}
 import { App as Clock } from "Recorder.slint";
 export component Recorder inherits Clock {
     in-out property running <=> root.rv-running;
     out property <int> ticks: root.rv-ticks;
     out property <int> changes: root.rv-changes;
 }
 import { App as Reset } from "Confirm.slint";
 export component Confirm inherits Reset {
     out property <bool> accepted: root.rv-accepted;
 }
 export { SettingsControl, RowsControl } from "State.slint";
 export { Reference } from "Reference.slint";
 import { Palette } from "std-widgets.slint";
 import { App as PeopleBase } from "People.slint";
 export component App inherits PeopleBase { in-out property users <=> root.rv-users; out property <bool> dark: Palette.color-scheme == ColorScheme.dark; }
 import { App as Base } from "Geometry.slint";
 export component Geometry inherits Base { in-out property shown <=> root.rv-shown; out property <int> count: root.rv-count; out property <bool> dark: Palette.color-scheme == ColorScheme.dark; }
 "#).unwrap();
    slint_build::compile_with_config(
        path,
        slint_build::CompilerConfiguration::new()
            .with_debug_info(true)
            .with_edition((1, 19)),
    )
    .unwrap();
}
