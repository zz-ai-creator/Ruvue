use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};
#[test]
fn mounted_api_is_project_independent() {
    let dir = fixture("api");
    let api = cli(&dir, &["api"], true);
    assert_eq!(api["contractVersion"], 1);
    let records = &api["contracts"];
    for key in [
        "Document.querySelector",
        "Element.addEventListener",
        "Element.querySelector",
        "Element.blur",
        "Element.getBoundingClientRect",
        "Performance.now",
        "Window.getComputedStyle",
        "CanvasRenderingContext2D.fillRect",
        "DOMRect.fromRect",
    ] {
        let mut result = cli(&dir, &["api", key], true);
        let envelope = result.as_object_mut().unwrap();
        assert_eq!(envelope.remove("ok"), Some(Value::Bool(true)));
        assert_eq!(
            envelope.remove("schemaVersion"),
            Some(api["schemaVersion"].clone())
        );
        assert_eq!(result, records[key], "{key}");
    }
    assert_eq!(
        records["Element.querySelector"]["rust"],
        "Element.query_selector"
    );
    assert_eq!(
        records["Element.getBoundingClientRect"]["forcesLayout"],
        false
    );
    assert_eq!(records["Element.blur"]["returns"], "synchronous boolean");
    cli(&dir, &["api", "Document.blur"], false);
    for key in [
        "queries",
        "elementQueries",
        "properties",
        "style",
        "commands",
    ] {
        for name in api[key].as_array().unwrap() {
            let record = cli(&dir, &["api", name.as_str().unwrap()], true);
            assert_eq!(record["name"], *name);
        }
    }
    for name in [
        "takeWebError",
        "addEventListener",
        "removeEventListener",
        "getBoundingClientRect",
        "setTimeout",
        "clearInterval",
        "requestAnimationFrame",
        "cancelAnimationFrame",
        "matchMedia",
        "arc",
        "strokeStyle",
        "quadraticCurveTo",
        "reset",
        "resetTransform",
        "transform",
        "setTransform",
        "roundRect",
        "ellipse",
        "arcTo",
        "setLineDash",
        "DOMException",
        "DOMException.code",
        "DOMException.name",
        "DOMException.message",
        "AbortController",
        "AbortController.abort",
        "AbortController.signal",
        "AbortSignal.reason",
        "AbortSignal.aborted",
        "AbortSignal.throwIfAborted",
        "AbortSignal",
        "PerformanceObserver",
        "isPointInPath",
        "isPointInStroke",
        "measureText",
        "getTransform",
        "getLineDash",
        "lineDashOffset",
        "drawImage",
        "getImageData",
        "putImageData",
        "createImageData",
        "DOMPoint.fromPoint",
        "DOMMatrix.fromMatrix",
        "DOMRectReadOnly.fromRect",
        "NodeList.entries",
        "lineCap",
        "lineJoin",
        "globalCompositeOperation",
        "shadowBlur",
        "imageSmoothingEnabled",
        "DOMRect.fromRect",
        "DOMRect.toJSON",
        "NodeList.item",
        "HTMLCollection.namedItem",
        "lineWidth",
        "performance.now",
        "performance.timeOrigin",
        "performance.clearMarks",
        "performance.getEntriesByName",
        "ResizeObserver",
        "IntersectionObserver",
        "animate",
        "readText",
        "writeText",
        "getContext",
    ] {
        let entry = cli(&dir, &["api", name], true);
        assert_eq!(entry["name"], name);
        assert!(entry.get("jsTs").is_none());
        assert!(entry["rust"].is_string());
    }
    assert_eq!(cli(&dir, &["api", "document"], true)["kind"], "object");
    for removed in [
        "type",
        "AbortSignal.any",
        "AbortSignal.onabort",
        "Window.dispatchEvent",
        "Document.addEventListener",
    ] {
        assert!(records.get(removed).is_none());
        cli(&dir, &["api", removed], false);
    }
    let dispatch = cli(&dir, &["api", "dispatchEvent"], true);
    let caps = cli(&dir, &["capabilities"], true);
    let listener = &dispatch["rustListener"];
    assert_eq!(
        listener,
        &caps["eventContract"]["standardListener"]["rust"]["nestedCustomEvent"]
    );
    assert_eq!(listener["entry"], "element.dispatch_event(CustomEvent)");
    assert_eq!(listener["canceled"], "Ok(false)");
    assert_eq!(listener["disconnected"], "Err(WebError::Disconnected)");
    assert_eq!(dispatch["rust"], "Tasks::dispatch_event");
    assert!(dispatch.get("scriptSynchronous").is_none());
    let watch = cli(&dir, &["api", "watchHost"], true);
    assert_eq!(watch["requiresVm"]["rust"], false);
    assert_eq!(watch["timing"], "explicit sampling interval");
    for (name, contract) in api["members"].as_object().unwrap() {
        let entry = cli(&dir, &["api", name], true);
        for key in ["owner", "kind", "rust", "writable", "type", "rustOverload"] {
            assert_eq!(entry[key], contract[key], "{name} {key}")
        }
    }
    for name in [
        "DOMRect",
        "DOMRectReadOnly",
        "DOMPoint",
        "DOMPointReadOnly",
        "DOMMatrix",
    ] {
        let item = cli(&dir, &["api", name], true);
        assert_eq!(item["owner"], "Window");
        assert_eq!(item["kind"], "constructor");
        assert!(item["rust"].is_string());
    }
    for (name, owner, kind) in [
        ("DOMMatrix.fromMatrix", "DOMMatrix", "static"),
        ("AbortSignal.aborted", "AbortSignal", "property"),
        ("NodeList.entries", "NodeList", "method"),
    ] {
        let item = cli(&dir, &["api", name], true);
        assert_eq!(item["owner"], owner);
        assert_eq!(item["kind"], kind);
    }
    for name in api["unsupported"].as_array().unwrap() {
        assert_eq!(
            cli(&dir, &["api", name.as_str().unwrap()], true)["level"],
            "unsupported"
        );
    }
    assert_eq!(
        cli(&dir, &["api", "getAttribute"], true)["attributes"],
        api["attributes"]
    );
    let scroll = cli(&dir, &["api", "scrollBy"], true);
    assert_eq!(scroll["coordinates"], "logical-px");
    assert_eq!(scroll["requiresVm"]["rust"], false);
    assert_eq!(scroll["behavior"][2], "smooth");
    let selector = cli(&dir, &["api", "querySelector"], true);
    assert_eq!(selector["level"], "partial");
    assert!(
        selector["selectorError"]
            .as_str()
            .unwrap()
            .contains("UnsupportedSelector")
    );
    assert_eq!(
        cli(&dir, &["api", "getBoundingClientRect"], true)["level"],
        "partial"
    );
    for old in [
        "mountedDocument",
        "layoutRect",
        "queueFocus",
        "syntheticEvents",
        "querySelectorr",
    ] {
        cli(&dir, &["api", old], false);
    }
    fs::remove_dir(&dir).unwrap();
}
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
fn removed_script_entries_are_rejected() {
    let root = fixture("script-rejection");
    for lang in ["js", "ts"] {
        cli(&root, &["new", "app", "--lang", lang], false);
        assert!(!root.join("app").exists());
        let src = format!(
            r#"<script setup lang="{lang}">const n=1</script><template><window/></template>"#
        );
        fs::write(root.join("App.rv"), src).unwrap();
        cli(&root, &["check", "App.rv", "--fast"], false);
    }
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn new_application_uses_default_commands() {
    let root = fixture("rust-default");
    cli(&root, &["new", "counter"], true);
    let dir = root.join("counter");
    assert!(
        fs::read_to_string(dir.join("src/App.rv"))
            .unwrap()
            .contains("lang=\"rust\"")
    );
    assert!(!dir.join("build.rs").exists());
    let doc = cli(&dir, &["emit"], true);
    assert_eq!(doc["engine"], "native");
    assert_eq!(doc["requiresVm"], false);
    let manifest = fs::read_to_string(dir.join("Cargo.toml")).unwrap();
    assert!(manifest.contains("default-features = false"));
    assert!(!manifest.contains("ruvue-build"));
    assert!(manifest.contains("console = []"));
    assert!(manifest.contains("dynamic-view = []"));
    let main = fs::read_to_string(dir.join("src/main.rs")).unwrap();
    assert!(main.contains("windows_subsystem = \"windows\""));
    let release = cli(&dir, &["prepare", "--release"], true);
    assert_eq!(release["execution"], "static-rust");
    let generated = dir.join("target/ruvue");
    assert!(!generated.join("app.rvui").exists());
    let source = fs::read_to_string(generated.join("app.rs")).unwrap();
    assert!(source.contains("fn binding_plan()"));
    assert!(!source.contains("decode_document"));
    let prepared = cli(&dir, &["prepare"], true);
    assert_eq!(prepared["viewFormat"], "rvui-binary-v12");
    assert!(
        fs::read(generated.join("app.rvui"))
            .unwrap()
            .starts_with(b"RVUI\x0c\0\0\0")
    );
    let selector = fs::read_to_string(generated.join("app.rs")).unwrap();
    assert!(selector.contains("dynamic.rs") && selector.contains("static.rs"));
    let supported = cli(&root, &["capabilities"], true);
    assert_eq!(supported["starter"]["defaultLanguage"], "rust");
    for args in [
        vec!["new", "invalid", "--lang", "rust", "--engine", "quickjs"],
        vec!["new", "invalid", "--lang", "ts", "--engine", "native"],
        vec!["new", "invalid", "--lang", "bad"],
    ] {
        cli(&root, &args, false);
        assert!(!root.join("invalid").exists());
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "builds native host"]
fn starter_native_host() {
    let root = fixture("starter-hosts");
    for (name, engine, flags) in [("counter", "native", &[][..])] {
        let mut args = vec!["new", name];
        args.extend_from_slice(flags);
        cli(&root, &args, true);
        let dir = root.join(name);
        let result = cli(&dir, &["test"], true);
        assert_eq!(result["engine"], engine);
        let context = cli(&dir, &["context"], true);
        for key in ["behavior", "requiresVm", "vmSources"] {
            assert_eq!(result[key], context[key], "{name} {key}");
        }
        assert_eq!(result["steps"].as_array().unwrap().len(), 3);
        if engine == "native" {
            assert_eq!(result["requiresVm"], false);
            let tree = Command::new("cargo")
                .current_dir(&dir)
                .args(["tree", "--edges", "normal,build", "--prefix", "none"])
                .output()
                .unwrap();
            assert!(tree.status.success(), "{tree:?}");
            for dep in String::from_utf8(tree.stdout).unwrap().lines() {
                assert!(
                    !dep.contains("quickjs")
                        && !dep.starts_with("v8 ")
                        && !dep.starts_with("ruvue-v8 "),
                    "{dep}"
                );
            }
        }
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn desktop_renderer_selection_is_explicit() {
    let dir = fixture("renderer");
    let capabilities = cli(&dir, &["capabilities"], true);
    let names = capabilities["desktopRenderers"].as_array().unwrap();
    assert_eq!(names[0], "software");
    let gpu = cfg!(windows) && ruvue_build::supports_hardware_reporting();
    assert_eq!(names.len(), if gpu { 2 } else { 1 });
    assert_eq!(names.iter().any(|s| s == "gpu"), gpu);
    for command in ["preview", "render", "tree", "test", "check", "emit"] {
        let result = cli(&dir, &[command, "--renderer", "gpu"], false);
        assert_eq!(
            result["diagnostics"][0]["message"],
            "--renderer requires build or run"
        );
    }
    fs::write(dir.join("App.rv"), "<template><window/></template>").unwrap();
    for command in ["build", "run"] {
        let result = cli(&dir, &[command, "--renderer", "auto"], false);
        assert_eq!(
            result["diagnostics"][0]["message"],
            "Expected renderer software or gpu"
        );
        for name in ["software", "gpu"] {
            let result = cli(
                &dir,
                &[command, "--renderer", name, "--ruvis-path", "absent"],
                false,
            );
            let reason = result["diagnostics"][0]["message"].as_str().unwrap();
            if name == "gpu" && !cfg!(windows) {
                assert!(reason.contains("GPU desktop rendering requires Windows"));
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
    fs::write(dir.join("src/App.rv"), body).unwrap();
}

#[test]
fn package_default_scenario_does_not_conflict_with_matrix() {
    let root = fixture("matrix");
    package(
        &root,
        "matrix-fixture",
        "entry='src/App.rv'\nscenario='default.json'",
        "<template><window><text>Test</text></window></template>",
    );
    let dir = root.join("matrix-fixture");
    fs::write(dir.join("default.json"), "[]").unwrap();
    fs::write(dir.join("cases.json"), "[]").unwrap();
    // An empty matrix reaches case validation without compiling a native host.
    let args = ["test", "-p", "matrix-fixture", "--matrix", "cases.json"];
    let report = cli(&dir, &args, false);
    assert_eq!(report["diagnostics"][0]["message"], "Empty test matrix");
    for invalid in ["0", "true", "null", "\"auto\""] {
        fs::write(
            dir.join("cases.json"),
            format!(r#"[{{"id":"page","scenario":"default.json","pixelGrid":"logical"}},{{"id":"os","scenario":"default.json","pixelGrid":"device"}},{{"id":"invalid","scenario":"default.json","pixelGrid":{invalid}}}]"#),
        )
        .unwrap();
        assert_eq!(
            cli(&dir, &args, false)["diagnostics"][0]["message"],
            "Invalid test option pixelGrid in invalid"
        );
    }
    fs::write(dir.join("cases.json"), "[]").unwrap();
    let mut explicit = args.to_vec();
    explicit.extend(["--scenario", "default.json"]);
    let report = cli(&dir, &explicit, false);
    assert!(
        report["diagnostics"][0]["message"]
            .as_str()
            .unwrap()
            .contains("without --scenario")
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn font_only_package_and_typed_assets() {
    let root = fixture("font-export");
    package(&root, "faces", "fonts={'Brand.ttf'='assets/Brand.ttf'}", "");
    let dir = root.join("faces");
    fs::remove_file(dir.join("src/App.rv")).unwrap();
    fs::create_dir_all(dir.join("assets")).unwrap();
    fs::write(dir.join("assets/Brand.ttf"), b"fixture").unwrap();
    assert_eq!(cli(&dir, &["check", "--fast"], true)["library"], true);
    let assets = cli(&dir, &["inspect", "assets"], true);
    assert_eq!(assets["assets"][0]["kind"], "font");
    assert_eq!(assets["assets"][0]["key"], "@assets/Brand.ttf");
    fs::create_dir(dir.join("fonts")).unwrap();
    fs::rename(dir.join("assets/Brand.ttf"), dir.join("fonts/Brand.ttf")).unwrap();
    let config = dir.join("Cargo.toml");
    fs::write(
        &config,
        fs::read_to_string(&config)
            .unwrap()
            .replace("assets/Brand", "fonts/Brand"),
    )
    .unwrap();
    package(
        &root,
        "consumer",
        "entry='src/App.rv'\n[dependencies]\nfaces={path='../faces'}",
        "<script lang=\"rust\">type State=i32;</script><template><window><div/></window></template>",
    );
    let consumer = root.join("consumer");
    for private in [false, true] {
        if private {
            fs::write(dir.join("assets/secret.ttf"), b"private").unwrap();
        }
        let emitted = cli(&consumer, &["emit"], true);
        let code = emitted["rust"].as_str().unwrap();
        let map = code
            .split("pub fn ruvue_font_asset")
            .nth(1)
            .unwrap()
            .split("_=>None")
            .next()
            .unwrap();
        assert!(
            map.contains("faces/Brand.ttf") && map.contains("faces@0.1.0/./fonts/Brand.ttf"),
            "{map}"
        );
        assert!(!map.contains("secret.ttf"));
    }
    fs::remove_dir_all(root).unwrap();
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
        "entry='src/App.rv'\ncomponents={Card='src/Card.rv'}",
        "<template><window><text>Independent</text></window></template>",
    );
    let kit = root.join("kit/src");
    fs::write(kit.join("Card.rv"),r#"<script lang="rust">use crate::views::Label;type State=i32;</script><template><div><Label/></div></template>"#).unwrap();
    fs::write(
        kit.join("Label.rv"),
        "<template><text>FromKit</text></template>",
    )
    .unwrap();
    let body = r#"<script lang="rust">use my_kit::views::Card as Tile;type State=i32;</script><template><window><Tile/></window></template>"#;
    package(
        &root,
        "client",
        "entry='src/App.rv'\n[package.metadata.ruvue.assets]\nroot='media'\n[dependencies]\nmy-kit={package='kit',path='../kit'}",
        body,
    );
    let dir = root.join("client");
    fs::create_dir(dir.join("media")).unwrap();
    fs::write(dir.join("media/a.txt"), "one").unwrap();
    let data = cli(&root, &["check", "--workspace", "--fast"], true);
    assert_eq!(data["members"].as_array().unwrap().len(), 2);
    let src = cli(&root, &["emit", "-p", "client"], true);
    let code = src["view"].to_string();
    // Generated host comments can also contain words from the fixture.
    assert!(code.contains("\"FromKit\"") && !code.contains("\"Independent\""));
    for alias in ["Nav", "Summary"] {
        fs::write(dir.join("src/App.rv"), body.replace("Tile", alias)).unwrap();
        let emitted = cli(&root, &["emit", "-p", "client"], true);
        assert!(emitted["view"].to_string().contains("\"FromKit\""));
    }
    fs::write(dir.join("src/App.rv"), body).unwrap();
    let assets = cli(&dir, &["inspect", "assets"], true);
    fs::write(dir.join("media/a.txt"), "two").unwrap();
    assert_ne!(assets, cli(&dir, &["inspect", "assets"], true));
    fs::write(
        dir.join("src/App.rv"),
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
    fs::write(root.join("AGENTS.md"), "Keep project rules").unwrap();
    cli(&root, &["init"], true);
    assert_eq!(
        fs::read_to_string(root.join("AGENTS.md")).unwrap(),
        "Keep project rules"
    );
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
        "components={View='src/View.rv'}",
        "<template><window/></template>",
    );
    let kit = root.join("kit");
    let file = kit.join("src/View.rv");
    fs::write(&file, "<template><text>Hello</text></template>").unwrap();
    assert_eq!(cli(&kit, &["check"], true)["library"], true);
    cli(&kit, &["run"], false);
    fs::write(
        &file,
        r#"<script lang="rust">use crate::views::View;type State=i32;</script><template><div><View/></div></template>"#,
    )
    .unwrap();
    cli(&kit, &["check"], false);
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
        assert_eq!(errors["ok"], false);
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn packaged_sources_are_consumable_without_the_original_project() {
    let root = fixture("distribution");
    package(
        &root,
        "widgets",
        "entry='src/App.rv'\ncomponents={Notice='src/Notice.rv'}",
        "<template><window><text>DemoOnly</text></window></template>",
    );
    let kit = root.join("widgets");
    fs::create_dir(kit.join("assets")).unwrap();
    fs::write(kit.join("assets/logo.txt"), "example").unwrap();
    fs::write(
        kit.join("src/Notice.rv"),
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
        "entry='src/App.rv'\n[dependencies]\nwidgets={path='../output/package/widgets-0.1.0'}",
        r#"<script lang="rust">use widgets::views::Notice;type State=i32;</script><template><window><Notice/></window></template>"#,
    );
    let result = cli(&root.join("reader"), &["emit"], true);
    assert_eq!(result["assets"][0]["key"], "widgets@0.1.0/@assets/logo.txt");
    let source = result["view"].to_string();
    assert!(source.contains("PackagedNotice") && !source.contains("DemoOnly"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn named_text_export_projects_text_and_preserves_primitive_scope() {
    let root = fixture("text-slots");
    package(
        &root,
        "kit",
        "components={Text='src/Body.rv'}",
        "<template><window/></template>",
    );
    fs::write(
        root.join("kit/src/Body.rv"),
        r#"<script lang="rust">struct Props {tone:Option<String>}
</script><template><div><text>Local primitive</text><slot/></div></template>"#,
    )
    .unwrap();
    package(
        &root,
        "consumer",
        "entry='src/App.rv'\n[dependencies]\nkit={path='../kit'}",
        r#"<script lang="rust">use kit::views::Text; #[derive(Default)] struct State {count:i32}
</script><template><window><Text tone="quiet"><text>Projected</text></Text><Text><text>{{count}}</text></Text></window></template>"#,
    );
    let dir = root.join("consumer");
    let data = cli(&dir, &["inspect", "kit::Text"], true);
    assert!(data["api"]["props"]["tone"].is_object());
    assert!(cli(&dir, &["inspect", "text"], true)["attributes"].is_array());
    cli(&dir, &["inspect", "kit::Private"], false);
    let src = cli(&dir, &["emit"], true);
    let code = src["view"].to_string();
    assert!(code.contains("Local primitive") && code.contains("Projected"));
    assert!(src.get("javascript").is_none());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn builtin_tags_are_case_sensitive() {
    let root = fixture("tag-case");
    package(
        &root,
        "app",
        "entry='src/App.rv'",
        "<template><Window/></template>",
    );
    let dir = root.join("app");
    let app = dir.join("src/App.rv");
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
        dir.join("src/Frame.rv"),
        "<template><div><slot/></div></template>",
    )
    .unwrap();
    fs::write(&app,r#"<script lang="rust">use crate::views::Frame as Window; type State=i32;</script><template><window><Window><text>Hello</text></Window></window></template>"#).unwrap();
    cli(&dir, &["emit"], true);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn portable_starter_uses_one_git_source_for_host_and_target() {
    let root = fixture("portable");
    let url = "https://example.org/ui.git";
    cli(&root, &["new", "reader", "--git", url], true);
    let manifest: toml::Value =
        toml::from_str(&fs::read_to_string(root.join("reader/Cargo.toml")).unwrap()).unwrap();
    {
        let (table, name) = ("dependencies", "ruvue");
        assert_eq!(manifest[table][name]["git"].as_str(), Some(url));
        assert!(manifest[table][name].get("path").is_none());
    }
    fs::remove_dir_all(root).unwrap();
}

fn resolver_fixture() -> PathBuf {
    let root = fixture("resolver");
    fs::write(
        root.join("Cargo.toml"),
        "[workspace]\nmembers=['kit','app']\nresolver='3'\n",
    )
    .unwrap();
    package(
        &root,
        "kit",
        r#"components={Tile="src/Tile.rv"}
[package.metadata.ruvue.images]
"mark.svg"="art/mark.svg"
[package.metadata.ruvue.styles]
"theme.css"="src/theme.css"
[package.metadata.ruvue.assets]
root="art""#,
        "",
    );
    let kit = root.join("kit/src");
    fs::create_dir(root.join("kit/art")).unwrap();
    fs::write(root.join("kit/art/mark.svg"),r#"<svg width="16" height="16" xmlns="http://www.w3.org/2000/svg"><rect width="16" height="16"/></svg>"#).unwrap();
    fs::write(kit.join("Tile.rv"),r#"<template><div class="tile"><img src="@assets/mark.svg" alt="Internal" width="16px" height="16px" /></div></template><style scoped src="@/theme.css"></style>"#).unwrap();
    fs::write(
        kit.join("theme.css"),
        "@import '@/tokens.css'; .tile {height:var(--height)}",
    )
    .unwrap();
    fs::write(kit.join("tokens.css"), ":root {--height:32px}").unwrap();
    package(
        &root,
        "app",
        r#"entry="src/App.rv"
[package.metadata.ruvue.alias]
ui="shared"
[dependencies]
tools={package="kit",path="../kit"}"#,
        r#"<script lang="rust">
use tools::views::Tile;
use crate::views::Local;
struct State {icon:String,caption:String}
fn init()->State{State{icon:"tools/mark.svg".into(),caption:"Count 2".into()}}
impl State {fn change(&mut self){self.icon="ui/local.svg".into();self.caption="Count 3".into();}}
</script>
<template><window width="320px" height="240px">
<Tile/><Local/><img :src="icon" alt="Dynamic" width="16px" height="16px"/><img src="tools/mark.svg" alt="Public" width="16px" height="16px"/>
<button class="action" @click="change()">{{ caption }}</button>
</window></template><style scoped>@import "tools/theme.css";@import "ui/layout.css";</style>"#,
    );
    let shared = root.join("app/shared");
    fs::create_dir(&shared).unwrap();
    fs::copy(root.join("kit/art/mark.svg"), shared.join("local.svg")).unwrap();
    fs::write(
        root.join("app/src/Local.rv"),
        r#"<template><img src="ui/local.svg" alt="Local" width="16px" height="16px"/></template>"#,
    )
    .unwrap();
    fs::write(
        shared.join("layout.css"),
        ".action { width: 128px; height: var(--height); }",
    )
    .unwrap();
    root
}

#[test]
fn resolver_preserves_owners_and_guards_public_exports() {
    let root = resolver_fixture();
    let app = root.join("app");
    let context = cli(&app, &["context"], true);
    let files = context["files"].as_array().unwrap();
    for name in [
        "Tile.rv",
        "Local.rv",
        "theme.css",
        "tokens.css",
        "layout.css",
        "mark.svg",
        "local.svg",
    ] {
        assert!(
            files.iter().any(|f| f.as_str().unwrap().ends_with(name)),
            "{name}: {files:?}"
        );
    }
    let path = app.join("src/App.rv");
    let original = fs::read_to_string(&path).unwrap();
    for (from, to) in [
        ("tools/mark.svg", "tools/art/mark.svg"),
        ("tools/theme.css", "tools/tokens.css"),
        ("tools::views::Tile", "tools::views::Private"),
        ("ui/layout.css", "ui/../src/theme.css"),
    ] {
        fs::write(&path, original.replace(from, to)).unwrap();
        cli(&app, &["check"], false);
    }
    fs::write(&path, &original).unwrap();
    let manifest = app.join("Cargo.toml");
    let config = fs::read_to_string(&manifest).unwrap();
    fs::write(
        &manifest,
        config.replace("ui=\"shared\"", "ui=\"shared\"\ntools=\"shared\""),
    )
    .unwrap();
    assert!(
        cli(&app, &["check"], false)
            .to_string()
            .contains("Ambiguous alias")
    );
    fs::write(&manifest, config).unwrap();
    fs::write(app.join("shared/layout.css"), r#"@import "ui/layout.css";"#).unwrap();
    cli(&app, &["check", "--fast"], false);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn package_manifest_limits_public_names() {
    let root = resolver_fixture();
    let app = root.join("app");
    let manifest = root.join("kit/Cargo.toml");
    let src = fs::read_to_string(&manifest).unwrap();
    let public = cli(&app, &["exports", "tools"], true);
    assert!(public.to_string().contains("Tile"));
    cli(&app, &["inspect", "tools::Private"], false);
    for bad in ["../app/src/App.rv", "src/Missing.rv", "src/theme.css"] {
        fs::write(&manifest, src.replace("src/Tile.rv", bad)).unwrap();
        cli(&app, &["check", "--fast"], false);
    }
    fs::write(&manifest, src).unwrap();
    cli(&app, &["exports", "ruvue/bridge"], false);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn ui_only_host_contract() {
    let root = fixture("ui-only");
    {
        let lang = "rust";
        cli(&root, &["new", lang, "--lang", lang], true);
        let dir = root.join(lang);
        let rules = fs::read_to_string(dir.join("AGENTS.md")).unwrap();
        assert!(rules.contains("--expect-host"));
        assert!(rules.contains("zero Rust compilation"));
        assert!(rules.contains("testable business module"));
        let before = cli(&dir, &["check", "--ui"], true);
        assert_eq!(before["nativeChecked"], false);
        let hash = before["hostFingerprint"].as_str().unwrap();
        let guard = ["check", "--ui", "--expect-host", hash];
        let entry = dir.join("src/App.rv");
        let original = fs::read_to_string(&entry).unwrap();
        let css = original.replace("24px", "18px");
        fs::write(&entry, &css).unwrap();
        let styled = cli(&dir, &guard, true);
        assert_ne!(styled["viewFingerprint"], before["viewFingerprint"]);
        let view = css.replace("Increment", "Add");
        fs::write(&entry, &view).unwrap();
        let changed = cli(&dir, &guard, true);
        assert_ne!(changed["viewFingerprint"], styled["viewFingerprint"]);
        fs::write(
            &entry,
            view.replace("saturating_add(1)", "saturating_add(2)")
                .replace("ref(0)", "ref(2)"),
        )
        .unwrap();
        let edited = cli(&dir, &guard, false);
        assert_eq!(edited["hostMatches"], false);
        assert_eq!(edited["diagnostics"][0]["code"], "RV9017");
        fs::write(&entry, "<template><window>").unwrap();
        cli(&dir, &guard, false);
        fs::write(&entry, original).unwrap();
        cli(&dir, &guard, true);
    }
}

#[test]
fn static_crt_requires_release_build() {
    let dir = fixture("crt");
    let error = cli(&dir, &["build", "--static-crt"], false);
    assert!(error.to_string().contains("--static-crt requires build"));
    cli(&dir, &["run", "--release", "--static-crt"], false);
    for profile in ["--release", "--size"] {
        let error = cli(&dir, &["build", "--static-crt", profile], false);
        let message = error.to_string();
        assert!(!message.contains("--static-crt requires build"));
        assert_eq!(
            message.contains("--static-crt requires Windows MSVC"),
            !cfg!(all(windows, target_env = "msvc"))
        );
    }
}
