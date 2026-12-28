use ruvue_backend_ruvis::{compile_development, watch_wire::header};
#[test]
fn pure_script_root_watch_is_explicit_and_release_has_no_receiver() {
    use ruvue_backend_ruvis::compile_watch;
    let root = std::env::temp_dir().join(format!("rv-script-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let entry = root.join("App.rv");
    for lang in ["ts", "js"] {
        let compile = |body: &str| {
            let src = format!(
                r#"<template><window><button @click="add">{{{{ count }}}}</button></window></template>
<script setup lang="{lang}">
const count=ref(0)
function add() {{ {body} }}
</script>"#
            );
            std::fs::write(&entry, src).unwrap();
            assert!(
                compile_development(&entry, false, None)
                    .unwrap()
                    .behavior
                    .is_none()
            );
            let p = compile_watch(&entry, None).unwrap();
            let host = p.development_host("quickjs", "software", "desktop", "");
            assert!(host.contains("mod watch_wire"));
            assert!(host.contains("RUVUE_VIEW_WATCH"));
            assert!(
                !p.release_host("quickjs", "software", "desktop", "")
                    .contains("RUVUE_VIEW_WATCH")
            );
            assert!(
                !p.prepared_host_with_engine("quickjs", "software", "")
                    .contains("RUVUE_VIEW_WATCH")
            );
            assert!(
                !p.release_host("quickjs", "software", "desktop", "")
                    .contains("mod watch_wire")
            );
            assert!(
                !p.prepared_host_with_engine("quickjs", "software", "")
                    .contains("mod watch_wire")
            );
            let ir = p.development_ir("quickjs", "software", "desktop").unwrap();
            let rev = ir["bridge"]["plan"]["script_factories"][0]["revision"]
                .as_str()
                .unwrap()
                .to_owned();
            (host, rev)
        };
        let a = compile("count.value++");
        let b = compile("count.value+=2");
        assert_eq!(a.0, b.0);
        assert_ne!(a.1, b.1);
    }
    std::fs::remove_file(entry).unwrap();
    std::fs::remove_dir(root).unwrap();
}

#[test]
fn native_measurement_reads_one_document_without_a_reload_receiver() {
    let entry = std::env::temp_dir().join(format!("rv-measure-{}.rv", std::process::id()));
    std::fs::write(&entry, r#"<template><window><text>Ready</text></window></template><script lang="rust">type State=i32;</script>"#).unwrap();
    let program = compile_development(&entry, false, None).unwrap();
    std::fs::remove_file(&entry).unwrap();
    let host = program.development_host("native", "software", "inspect", "");
    assert!(host.contains("RUVUE_VIEW_WATCH"));
    assert!(!host.contains("mod watch_wire"));
    assert!(
        !program
            .release_host("native", "software", "inspect", "")
            .contains("RUVUE_VIEW_WATCH")
    );
}

#[test]
fn revisions_include_session_base_target_and_bytes() {
    let value = header("a", 0, 1, b"view");
    for other in [
        header("b", 0, 1, b"view"),
        header("a", 1, 1, b"view"),
        header("a", 0, 2, b"view"),
        header("a", 0, 1, b"View"),
    ] {
        assert_ne!(value, other);
    }
}
#[test]
fn registered_factories_are_independent_of_template_order() {
    let root = std::env::temp_dir().join(format!("rv-order-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    for name in ["First", "Second"] {
        std::fs::write(root.join(format!("{name}.rv")),format!(r#"<template><text>{name}</text></template><script lang="rust">type State=i32;</script>"#)).unwrap();
    }
    let file = root.join("App.rv");
    let compile = |children: &str| {
        std::fs::write(&file,format!(r#"<template><window>{children}</window></template><script lang="rust">use crate::views::First; use crate::views::Second; type State=i32;</script>"#)).unwrap();
        let p = compile_development(&file, false, None).unwrap();
        (
            p.development_host("native", "software", "desktop", ""),
            p.development_ir("native", "software", "desktop").unwrap(),
        )
    };
    let a = compile("<First/><Second/>");
    let b = compile("<Second/><First/>");
    assert!(a.0 == b.0);
    assert_ne!(a.1, b.1);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn mixed_desktop_uses_data_for_script_contracts_and_code_for_rust() {
    let root = std::env::temp_dir().join(format!("rv-mixed-edit-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let entry = root.join("App.rv");
    let component = root.join("Counter.rv");
    let native = r#"<template><window><Counter/></window></template><script lang="rust">use crate::views::Counter; type State=i32;</script>"#;
    let script = r#"<template><button @click="step">{{ n }}</button></template>
    <script setup lang="ts">
    const n = ref(0)
    function step() { n.value++ }
    </script>"#;
    let compile = |parent: &str, child: &str| {
        std::fs::write(&entry, parent).unwrap();
        std::fs::write(&component, child).unwrap();
        let p = compile_development(&entry, false, None).unwrap();
        let view = p.development_ir("quickjs", "software", "desktop").unwrap();
        let inspect = p.development_ir("quickjs", "software", "inspect").unwrap();
        assert_eq!(inspect["bridge"], view["bridge"]);
        let host = p.development_host("quickjs", "software", "inspect", "");
        let catalog = inspect["bridge"]["catalog"].as_str().unwrap();
        assert!(host.contains(&format!("const CATALOG:&str={catalog:?};")));
        let modules = &view["bridge"]["plan"]["script_factories"];
        assert!(modules[0].is_null());
        let revision = modules[1]["revision"].as_str().unwrap().to_owned();
        (
            p.development_host("quickjs", "software", "desktop", ""),
            revision,
        )
    };
    let initial = compile(native, script);
    let erased = compile(native, &script.replace("step() {", "step(): void {"));
    assert!(initial == erased);
    for changed in [
        script.replace("n.value++", "n.value += 5"),
        script
            .replace("step", "advance")
            .replace("ref(0)", "ref<number>(0)"),
        script.replace("const n", "const extra = ref(true)\nconst n"),
    ] {
        let next = compile(native, &changed);
        assert!(initial.0 == next.0);
        assert_ne!(initial.1, next.1);
    }
    compile(native, script);
    let before = compile_development(&entry, false, None)
        .unwrap()
        .behavior
        .unwrap()
        .catalog();
    let changed = compile(
        &native.replace("type State=i32;", "type State=i32; fn init()->State{1}"),
        script,
    );
    assert!(initial.0 != changed.0);
    let after = compile_development(&entry, false, None)
        .unwrap()
        .behavior
        .unwrap()
        .catalog();
    assert_eq!(before, after);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn watch_revisions_match_full_lowering_and_reject_stale_dependencies() {
    use ruvue_backend_ruvis::{WatchRevision, compile_watch};
    use std::fs;
    let root = std::env::temp_dir().join(format!("rv-watch-styles-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let path = root.join("App.rv");
    let style = root.join("style.css");
    let leaf = root.join("leaf.css");
    let app = r#"<template><window width="400px" height="300px"><div class="outer"><button class="a">A</button><button class="b">B</button><text>Other</text></div></window></template>
<script setup lang="ts">const n=ref(0)</script>
<style src="./style.css"></style>"#;
    fs::write(&path, app).unwrap();
    fs::write(&style, r#"@import "./leaf.css"; .b{color:blue}"#).unwrap();
    let mut accepted = WatchRevision::default();
    for (i, css) in [
        ".a{margin-left:1px}",
        ".a{margin-left:2px}",
        ".b{margin-left:2px}",
        ".outer{color:red}.a:hover{padding:3px}",
        ".outer{color:blue}.a:hover{padding:4px}",
        ".outer{--gap:1px}.a{margin-left:var(--gap)}",
        ".outer{--gap:2px}.a{margin-left:var(--gap)}",
        "@media (min-width:360px){.a{color:green}}",
        "@media (min-width:380px){.a{color:green}}",
        ".a{margin-left:1px}",
    ]
    .iter()
    .enumerate()
    {
        fs::write(&leaf, css).unwrap();
        let (program, next) = accepted.compile(&path, None, Default::default()).unwrap();
        if i == 1 {
            assert!(next.timings.reused > 0 && next.timings.computed > 0);
        }
        if i == 8 {
            assert_eq!(next.timings.reused, 0);
        }
        let full = compile_watch(&path, None).unwrap();
        for engine in ["quickjs", "v8"] {
            let bytes = |p: &ruvue_backend_ruvis::Program| {
                serde_json::to_vec(&p.development_ir(engine, "software", "desktop").unwrap())
                    .unwrap()
            };
            assert!(bytes(&full) == bytes(&program), "revision {i}: {css}");
        }
        assert_eq!(full.sources, program.sources);
        if i != 2 {
            accepted = next;
        }
    }
    fs::remove_file(&leaf).unwrap();
    assert!(accepted.compile(&path, None, Default::default()).is_err());
    fs::write(&leaf, ".a{margin-left:2px}").unwrap();
    fs::write(
        &path,
        app.replace("class=\"a\"", "class=\"b\"")
            .replace("Other", "Changed"),
    )
    .unwrap();
    let (p, _) = accepted.compile(&path, None, Default::default()).unwrap();
    let full = compile_watch(&path, None).unwrap();
    assert_eq!(
        p.binary_view("v8", "software", "desktop").unwrap(),
        full.binary_view("v8", "software", "desktop").unwrap()
    );
    for file in [leaf, style, path] {
        fs::remove_file(file).unwrap();
    }
    fs::remove_dir(root).unwrap();
}

#[test]
fn watch_dom_listener_accepts_bare_methods_and_explicit_event_arguments() {
    use ruvue_backend_ruvis::compile_watch;
    let root = std::env::temp_dir().join(format!("rv-watch-listener-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("App.rv");
    for (lang, ty) in [("js", ""), ("ts", ":KeyboardEvent")] {
        let src = format!(
            r#"<template><window><button @keydown="handle" @keyup="handle( $event )">Go</button></window></template>
<script setup lang="{lang}">function handle(e{ty}) {{ e.preventDefault() }}</script>"#
        );
        std::fs::write(&path, &src).unwrap();
        let app = compile_watch(&path, None).unwrap();
        for vm in ["quickjs", "v8"] {
            let ir = serde_json::to_value(&app).unwrap();
            let dev = app.development_ir(vm, "software", "desktop").unwrap();
            assert!(dev["bridge"]["plan"]["script_factories"][0]["revision"].is_string());
            let listeners = ir["links"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|link| link["standard"].as_array().into_iter().flatten())
                .collect::<Vec<_>>();
            assert_eq!(listeners.len(), 2);
            assert_ne!(listeners[0][1], listeners[1][1]);
        }
        if lang == "ts" {
            std::fs::write(&path, src.replace("KeyboardEvent", "FocusEvent")).unwrap();
            let err = compile_watch(&path, None)
                .err()
                .expect("wrong listener interface");
            assert!(err.message.contains("Expected KeyboardEvent listener"));
        }
    }
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(root).unwrap();
}

#[test]
fn watch_dynamic_script_listener_uses_the_current_event_kind() {
    use ruvue_backend_ruvis::compile_watch;
    let root = std::env::temp_dir().join(format!("rv-watch-dynamic-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("App.rv");
    for (lang, ty) in [("js", ""), ("ts", ":Event")] {
        let src = format!(
            r#"<template><window><button @[kind]="record">One</button>
        <button @[kind].prevent="record( $event )">Two</button></window></template>
<script setup lang="{lang}">const kind = ref("keydown")
function record(e{ty}) {{ kind.value = e.type === "keydown" ? "keyup" : "keydown" }}</script>"#
        );
        std::fs::write(&path, &src).unwrap();
        let app = compile_watch(&path, None).unwrap();
        for vm in ["quickjs", "v8"] {
            let dev = app.development_ir(vm, "software", "desktop").unwrap();
            assert!(dev["bridge"]["plan"]["script_factories"][0]["revision"].is_string());
        }
        let ir = serde_json::to_value(&app).unwrap();
        let listeners = ir["links"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|link| link["standard"].as_array().into_iter().flatten())
            .collect::<Vec<_>>();
        assert_eq!(listeners.len(), 2);
        assert_ne!(listeners[0][1], listeners[1][1]);
        if lang == "ts" {
            std::fs::write(&path, src.replace(":Event", ":KeyboardEvent")).unwrap();
            let error = compile_watch(&path, None)
                .err()
                .expect("dynamic listener must accept common Event");
            assert!(
                error
                    .message
                    .contains("Dynamic listeners require a common Event"),
                "{error}"
            );
        }
    }
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(root).unwrap();
}
