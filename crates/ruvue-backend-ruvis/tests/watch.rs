use ruvue_backend_ruvis::{compile_development, watch_wire::header};
#[test]
fn rust_watch_separates_executable_changes_from_view_changes() {
    use ruvue_backend_ruvis::compile_watch;
    let entry = std::env::temp_dir().join(format!("rv-watch-{}.rv", std::process::id()));
    let compile = |value: i32, text: &str| {
        std::fs::write(&entry,format!(r#"<script lang="rust">type State=i32; fn init()->State{{{value}}}</script><template><window><text>{text}</text></window></template>"#)).unwrap();
        let p = compile_watch(&entry, None).unwrap();
        let host = p.development_host("software", "desktop", "");
        assert!(host.contains("mod watch_wire"));
        for release in [
            p.release_host("software", "desktop", ""),
            p.prepared_host("software", ""),
        ] {
            assert!(!release.contains("mod watch_wire"));
            assert!(!release.contains("RUVUE_VIEW_WATCH"));
        }
        (host, p.binary_view("software", "desktop").unwrap())
    };
    let a = compile(0, "A");
    let b = compile(0, "B");
    assert!(a.0 == b.0);
    assert!(a.1 != b.1);
    assert!(a.0 != compile(1, "A").0);
    std::fs::remove_file(entry).unwrap();
}

#[test]
fn native_measurement_reads_one_document_without_a_reload_receiver() {
    let entry = std::env::temp_dir().join(format!("rv-measure-{}.rv", std::process::id()));
    std::fs::write(&entry, r#"<template><window><text>Ready</text></window></template><script lang="rust">type State=i32;</script>"#).unwrap();
    let program = compile_development(&entry, false, None).unwrap();
    std::fs::remove_file(&entry).unwrap();
    let host = program.development_host("software", "inspect", "");
    assert!(host.contains("RUVUE_VIEW_WATCH"));
    assert!(!host.contains("mod watch_wire"));
    assert!(
        !program
            .release_host("software", "inspect", "")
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
            p.development_host("software", "desktop", ""),
            p.development_ir("software", "desktop").unwrap(),
        )
    };
    let a = compile("<First/><Second/>");
    let b = compile("<Second/><First/>");
    assert!(a.0 == b.0);
    assert_ne!(a.1, b.1);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn script_roots_are_rejected_by_watch_and_development() {
    let entry = std::env::temp_dir().join(format!("rv-invalid-{}.rv", std::process::id()));
    for lang in ["js", "ts"] {
        std::fs::write(
            &entry,
            format!(
                r#"<script setup lang="{lang}">const n=1</script><template><window/></template>"#
            ),
        )
        .unwrap();
        for result in [
            compile_development(&entry, false, None),
            ruvue_backend_ruvis::compile_watch(&entry, None),
        ] {
            assert!(result.err().unwrap().message.contains("Only <script"));
        }
    }
    std::fs::remove_file(entry).unwrap();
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
<script lang="rust">type State=i32;</script>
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
        {
            let bytes = |p: &ruvue_backend_ruvis::Program| {
                serde_json::to_vec(&p.development_ir("software", "desktop").unwrap()).unwrap()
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
        p.binary_view("software", "desktop").unwrap(),
        full.binary_view("software", "desktop").unwrap()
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
    {
        let src = r#"<template><window><button @keydown="handle" @keyup="handle($event)">Go</button></window></template>
<script lang="rust">#[derive(Default)] struct State {} impl State {fn handle(&mut self,event:Event){event.prevent_default();}}</script>"#;
        std::fs::write(&path, src).unwrap();
        let app = compile_watch(&path, None).unwrap();
        {
            let ir = serde_json::to_value(&app).unwrap();
            assert!(
                app.development_ir("software", "desktop").unwrap()["bridge"]["plan"].is_object()
            );
            let listeners = ir["links"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|link| link["standard"].as_array().into_iter().flatten())
                .collect::<Vec<_>>();
            assert_eq!(listeners.len(), 2);
            assert_ne!(listeners[0][0], listeners[1][0]);
        }
        std::fs::write(&path, src.replace("event:Event", "event:bool")).unwrap();
        assert!(compile_watch(&path, None).is_err());
    }
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(root).unwrap();
}

#[test]
fn watch_dynamic_rust_listener_uses_the_current_event_kind() {
    use ruvue_backend_ruvis::compile_watch;
    let root = std::env::temp_dir().join(format!("rv-watch-dynamic-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("App.rv");
    {
        let src = r#"<template><window><button @[kind]="record">One</button>
        <button @[kind].prevent="record($event)">Two</button></window></template>
<script lang="rust">#[derive(Default)] struct State {kind:String}
impl State {fn record(&mut self,event:Event){self.kind=if self.kind=="keydown" {"keyup".into()}else{"keydown".into()};}}</script>"#;
        std::fs::write(&path, src).unwrap();
        let app = compile_watch(&path, None).unwrap();
        assert!(app.development_ir("software", "desktop").unwrap()["bridge"]["plan"].is_object());
        let ir = serde_json::to_value(&app).unwrap();
        let listeners = ir["links"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|link| link["standard"].as_array().into_iter().flatten())
            .collect::<Vec<_>>();
        assert_ne!(listeners[0], listeners[1]);
        std::fs::write(&path, src.replace("kind:String", "kind:bool")).unwrap();
        assert!(compile_watch(&path, None).is_err());
    }
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(root).unwrap();
}
