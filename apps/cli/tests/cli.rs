use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};
fn fixture(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "ruvue-{name}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    dir
}
fn cli(dir: &Path, args: &[&str], ok: bool) -> Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    let r = Command::new(env!("CARGO_BIN_EXE_ruvue"))
        .args(args)
        .arg("--json")
        .current_dir(dir)
        .env("RUVUE_CACHE_DIR", root.join("target/ruvue"))
        .env("RUVUE_OUTPUT_DIR", root.join("target/ruvue/m3-regression"))
        .output()
        .unwrap();
    let data: Value =
        serde_json::from_slice(&r.stdout).unwrap_or_else(|_| panic!("{args:?} {r:?}"));
    assert_eq!(r.status.success(), ok, "{args:?} {data}");
    assert_eq!(data["schemaVersion"], 1);
    assert_eq!(data["ok"], ok);
    data
}
#[test]
fn defaults_and_explicit_selection_share_one_backend() {
    let dir = fixture("defaults");
    fs::write(
        dir.join("App.vue"),
        "<template><window><text>Hello</text></window></template>",
    )
    .unwrap();
    let default = cli(&dir, &["ir"], true);
    assert_eq!(default["backend"], "ruvis");
    assert_eq!(default["engine"], "native");
    assert_eq!(
        default["program"],
        cli(&dir, &["ir", "--backend", "ruvis"], true)["program"]
    );
    let code = cli(&dir, &["emit"], true);
    assert!(code["rust"].is_string());
    assert!(
        !code["rust"]
            .as_str()
            .unwrap()
            .to_lowercase()
            .contains("slint")
    );
    for args in [
        ["--backend", "slint"],
        ["--target", "slint"],
        ["--lib", "test"],
    ] {
        cli(&dir, &["check", args[0], args[1]], false);
    }
    fs::create_dir(dir.join("src")).unwrap();
    fs::write(dir.join("src/lib.rs"), "").unwrap();
    for key in [
        "backend = \"slint\"",
        "libraries = {}",
        "runtime.events = {}",
    ] {
        fs::write(dir.join("Cargo.toml"),format!("[package]\nname='invalid'\nversion='0.1.0'\nedition='2024'\n[package.metadata.ruvue]\nentry='App.vue'\n{key}")).unwrap();
        cli(&dir, &["check"], false);
    }
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn new_application_uses_default_commands() {
    let root = fixture("new");
    cli(&root, &["new", "sample"], true);
    let dir = root.join("sample");
    let data = cli(&dir, &["context"], true);
    assert_eq!(data["backend"], "ruvis");
    assert_eq!(data["engine"], "quickjs");
    let license = fs::read_to_string(dir.join("LICENSE-Ruvue.txt")).unwrap();
    assert_eq!(license, include_str!("../../../LICENSE"));
    assert!(license.starts_with("MIT License"));
    assert!(dir.join("smoke.json").is_file());
    assert!(cli(&dir, &["emit"], true)["javascript"].is_string());
    cli(&root, &["new", "sample"], false);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn desktop_renderer_selection_is_explicit() {
    let dir = fixture("renderer");
    let capabilities = cli(&dir, &["capabilities"], true);
    let names = capabilities["desktopRenderers"].as_array().unwrap();
    assert_eq!(names[0], "software");
    assert_eq!(names.iter().any(|s| s == "gles"), cfg!(windows));
    for command in ["preview", "render", "tree", "test", "check", "emit"] {
        let result = cli(&dir, &[command, "--renderer", "gles"], false);
        assert_eq!(
            result["diagnostics"][0]["message"],
            "--renderer requires build or run"
        );
    }
    fs::write(dir.join("App.ruvue"), "<template><window/></template>").unwrap();
    for command in ["build", "run"] {
        let result = cli(&dir, &[command, "--renderer", "auto"], false);
        assert_eq!(
            result["diagnostics"][0]["message"],
            "Expected renderer software or gles"
        );
        for name in ["software", "gles"] {
            let result = cli(
                &dir,
                &[command, "--renderer", name, "--ruvis-path", "absent"],
                false,
            );
            let reason = result["diagnostics"][0]["message"].as_str().unwrap();
            if name == "gles" && !cfg!(windows) {
                assert!(reason.contains("requires Windows ANGLE"));
            } else {
                assert!(
                    reason.contains("Ruvis development crate missing"),
                    "{reason}"
                );
            }
        }
    }
    fs::remove_dir_all(dir).unwrap();
}

fn package(root: &Path, name: &str, metadata: &str, body: &str) {
    let dir = root.join(name);
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(dir.join("src/lib.rs"), "").unwrap();
    fs::write(dir.join("Cargo.toml"),format!("[package]\nname='{name}'\nversion='0.1.0'\nedition='2024'\n[package.metadata.ruvue]\n{metadata}\n")).unwrap();
    fs::write(dir.join("src/App.ruvue"), body).unwrap();
}

#[test]
fn workspace_resolves_only_public_components_and_tracks_resources() {
    let root = fixture("source");
    fs::write(
        root.join("Cargo.toml"),
        "[workspace]\nmembers=['kit','client']\nresolver='3'\n",
    )
    .unwrap();
    package(
        &root,
        "kit",
        "entry='src/App.ruvue'\nexports='src/index.ts'",
        "<template><window><text>Independent</text></window></template>",
    );
    let kit = root.join("kit/src");
    fs::write(
        kit.join("index.ts"),
        "export { default as Card } from './Card.ruvue'",
    )
    .unwrap();
    fs::write(kit.join("Card.ruvue"),"<script setup>\nimport Label from '@/Label.ruvue'\n</script><template><div><Label/></div></template>").unwrap();
    fs::write(
        kit.join("Label.ruvue"),
        "<template><text>FromKit</text></template>",
    )
    .unwrap();
    let body = "<script setup lang=\"ts\">\nimport { Card as Tile } from 'my-kit'\n</script><template><window><Tile/></window></template>";
    package(
        &root,
        "client",
        "entry='src/App.ruvue'\n[package.metadata.ruvue.assets]\nroot='media'\n[dependencies]\nmy-kit={package='kit',path='../kit'}",
        body,
    );
    let dir = root.join("client");
    fs::create_dir(dir.join("media")).unwrap();
    fs::write(dir.join("media/a.txt"), "one").unwrap();
    let data = cli(&root, &["check", "--workspace"], true);
    assert_eq!(data["members"].as_array().unwrap().len(), 2);
    let src = cli(&root, &["emit", "-p", "client"], true);
    let code = src["rust"].as_str().unwrap();
    assert!(code.contains("FromKit") && !code.contains("Independent"));
    let assets = cli(&dir, &["inspect", "assets"], true);
    fs::write(dir.join("media/a.txt"), "two").unwrap();
    assert_ne!(assets, cli(&dir, &["inspect", "assets"], true));
    fs::write(
        dir.join("src/App.ruvue"),
        body.replace("Card as", "Private as"),
    )
    .unwrap();
    assert!(
        cli(&dir, &["check"], false)
            .to_string()
            .contains("does not export")
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn init_preserves_sources_and_tasks_are_explicit() {
    let root = fixture("init");
    fs::create_dir(root.join("src")).unwrap();
    fs::write(
        root.join("Cargo.toml"),
        "[package]\nname='existing'\nversion='0.1.0'\nedition='2024'\n",
    )
    .unwrap();
    fs::write(root.join("src/lib.rs"), "pub fn keep() {}").unwrap();
    fs::write(root.join("App.vue"), "<template><window/></template>").unwrap();
    cli(&root, &["init"], true);
    cli(&root, &["init"], false);
    assert_eq!(
        fs::read_to_string(root.join("src/lib.rs")).unwrap(),
        "pub fn keep() {}"
    );
    let file = root.join("Cargo.toml");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(
        &file,
        format!("{text}\n[package.metadata.ruvue.tasks]\nversion=['cargo','--version']\n"),
    )
    .unwrap();
    assert!(
        cli(&root, &["task", "version"], true)["stdout"]
            .as_str()
            .unwrap()
            .starts_with("cargo ")
    );
    cli(&root, &["check"], true);
    cli(&root, &["task", "missing"], false);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn export_only_package_checks_nested_imports_and_rejects_bad_metadata() {
    let root = fixture("exports");
    package(
        &root,
        "kit",
        "exports='src/index.ts'",
        "<template><window/></template>",
    );
    let kit = root.join("kit");
    fs::write(
        kit.join("src/index.ts"),
        "export { default as View } from './View.ruvue'",
    )
    .unwrap();
    let file = kit.join("src/View.ruvue");
    fs::write(&file, "<template><text>Hello</text></template>").unwrap();
    assert_eq!(cli(&kit, &["check"], true)["library"], true);
    cli(&kit, &["run"], false);
    fs::write(
        &file,
        "<script setup>import Child from './View.ruvue'</script><template><Child/></template>",
    )
    .unwrap();
    assert!(cli(&kit, &["check"], false).to_string().contains("cycle"));
    fs::write(kit.join("src/index.ts"), "export * from './View.ruvue'").unwrap();
    cli(&kit, &["metadata"], false);
    let manifest = kit.join("Cargo.toml");
    let text = fs::read_to_string(&manifest).unwrap();
    for bad in [
        "assets.root='../outside'",
        "assets.mode='invalid'",
        "runtime.engine='none'",
        "tasks.bad=[]",
        "unknown=1",
    ] {
        fs::write(&manifest, format!("{text}\n{bad}")).unwrap();
        let errors = cli(&kit, &["metadata"], false);
        assert!(!errors.to_string().contains("Only component re-exports"));
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn packaged_sources_are_consumable_without_the_original_project() {
    let root = fixture("distribution");
    package(
        &root,
        "widgets",
        "entry='src/App.ruvue'\nexports='src/index.ts'",
        "<template><window><text>DemoOnly</text></window></template>",
    );
    let kit = root.join("widgets");
    fs::create_dir(kit.join("assets")).unwrap();
    fs::write(kit.join("assets/logo.txt"), "example").unwrap();
    fs::write(
        kit.join("src/index.ts"),
        "export { default as Notice } from './Notice.ruvue'",
    )
    .unwrap();
    fs::write(
        kit.join("src/Notice.ruvue"),
        "<template><text>PackagedNotice</text></template>",
    )
    .unwrap();
    let out = Command::new("cargo")
        .current_dir(&kit)
        .args(["package", "--offline", "--allow-dirty", "--target-dir"])
        .arg(root.join("output"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    fs::remove_dir_all(kit).unwrap();
    package(
        &root,
        "reader",
        "entry='src/App.ruvue'\n[dependencies]\nwidgets={path='../output/package/widgets-0.1.0'}",
        "<script setup>\nimport { Notice } from 'widgets'\n</script><template><window><Notice/></window></template>",
    );
    let result = cli(&root.join("reader"), &["emit"], true);
    assert_eq!(result["assets"][0]["key"], "widgets@0.1.0/@assets/logo.txt");
    let source = result["rust"].as_str().unwrap();
    assert!(source.contains("PackagedNotice") && !source.contains("DemoOnly"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn named_text_export_projects_text_and_preserves_primitive_scope() {
    let root = fixture("text-slots");
    package(
        &root,
        "kit",
        "exports='src/index.ts'",
        "<template><window/></template>",
    );
    fs::write(
        root.join("kit/src/index.ts"),
        "export { default as Text } from './Body.ruvue'",
    )
    .unwrap();
    fs::write(
        root.join("kit/src/Body.ruvue"),
        r#"<script setup lang="ts">
const props=defineProps<{ tone?: string }>()
</script><template><div><text>Local primitive</text><slot/></div></template>"#,
    )
    .unwrap();
    package(
        &root,
        "consumer",
        "entry='src/App.ruvue'\n[dependencies]\nkit={path='../kit'}",
        r#"<script setup>
import { Text } from 'kit'
const count = ref(0)
</script><template><window><Text tone="quiet">Projected</Text><Text>{{ count }}</Text></window></template>"#,
    );
    let dir = root.join("consumer");
    let data = cli(&dir, &["inspect", "kit::Text"], true);
    assert!(data["api"]["props"]["tone"].is_object());
    assert!(cli(&dir, &["inspect", "text"], true)["attributes"].is_array());
    cli(&dir, &["inspect", "kit::Private"], false);
    let src = cli(&dir, &["emit"], true);
    let code = src["rust"].as_str().unwrap();
    assert!(code.contains("Local primitive") && code.contains("Projected"));
    assert!(src["javascript"].is_string());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn builtin_tags_are_case_sensitive() {
    let root = fixture("tag-case");
    package(
        &root,
        "app",
        "entry='src/App.ruvue'",
        "<template><Window/></template>",
    );
    let dir = root.join("app");
    let app = dir.join("src/App.ruvue");
    assert!(
        cli(&dir, &["check"], false)
            .to_string()
            .contains("built-in <window>")
    );
    fs::write(
        &app,
        "<template><window><Text>Hello</Text></window></template>",
    )
    .unwrap();
    assert!(
        cli(&dir, &["check"], false)
            .to_string()
            .contains("built-in <text>")
    );
    fs::write(
        dir.join("src/Frame.ruvue"),
        "<template><div><slot/></div></template>",
    )
    .unwrap();
    fs::write(&app,"<script setup>import Window from './Frame.ruvue'</script><template><window><Window><text>Hello</text></Window></window></template>").unwrap();
    cli(&dir, &["emit"], true);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn sync_tracks_renamed_ui_packages_and_protects_custom_sources() {
    let root = fixture("sync");
    package(
        &root,
        "kit",
        "exports='src/index.ts'",
        "<template><div/></template>",
    );
    fs::write(
        root.join("kit/src/index.ts"),
        "export { default as Card } from './App.ruvue'",
    )
    .unwrap();
    cli(&root, &["new", "client"], true);
    let dir = root.join("client");
    let file = dir.join("src/lib.rs");
    let stub = fs::read_to_string(&file).unwrap();
    let manifest = dir.join("Cargo.toml");
    let original = fs::read_to_string(&manifest).unwrap();
    fs::write(
        &manifest,
        format!("{original}\n[dependencies]\nui-kit={{package='kit',path='../kit'}}\n"),
    )
    .unwrap();
    assert_eq!(cli(&dir, &["sync"], true)["changed"], true);
    assert!(
        fs::read_to_string(&file)
            .unwrap()
            .contains("use r#ui_kit as _;")
    );
    assert_eq!(cli(&dir, &["sync"], true)["changed"], false);
    let check = Command::new("cargo")
        .args(["check", "--offline"])
        .current_dir(&dir)
        .output()
        .unwrap();
    assert!(
        check.status.success()
            && !String::from_utf8_lossy(&check.stderr).contains("unused dependency"),
        "{check:?}"
    );
    fs::write(&manifest, original).unwrap();
    cli(&dir, &["sync"], true);
    assert_eq!(fs::read_to_string(&file).unwrap(), stub);
    fs::write(&file, "pub fn keep() {}").unwrap();
    cli(&dir, &["sync"], false);
    assert_eq!(fs::read_to_string(&file).unwrap(), "pub fn keep() {}");
    fs::remove_dir_all(root).unwrap();
}
