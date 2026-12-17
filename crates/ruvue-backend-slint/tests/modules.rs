use ruvue_backend_slint::{Registry, compile_in};
use std::{fs, path::Path};

#[test]
fn settings_nested_components() {
    let src = include_str!("../../../examples/settings/Settings.ruvue");
    let result = compile_in(
        src,
        &Registry::new().unwrap(),
        Path::new("../../examples/settings"),
    )
    .unwrap();
    assert_eq!(result.matches("component RuvueLocal").count(), 4);
    assert_eq!(result.matches("@children").count(), 1);
    assert_eq!(result.matches("rv-heading: \"").count(), 4);
    for part in [
        "font-size: 28px",
        "font-size: 13px",
        "font-size: 16px",
        "rv-title: root.rv-caption",
        "checked <=> root.rv-enabled",
        "text: root.rv-detail",
    ] {
        assert!(result.contains(part), "{part}");
    }
}

#[test]
fn invalid_usage() {
    let reg = Registry::new().unwrap();
    let src = include_str!("../../../examples/settings/Settings.ruvue");
    for (before, after, reason) in [
        ("v-model:enabled=\"formatCode\"", "enabled=\"1\"", "type"),
        ("caption=\"Autosave\"", "", "Missing property"),
        ("v-model:email=", "extra=", "Unknown property"),
        (
            "v-model:email=\"email\" />",
            "email=\"a\"><Text/></Profile>",
            "child node",
        ),
        (
            "v-model:enabled=\"formatCode\"",
            "v-model:caption=\"username\"",
            "model",
        ),
        ("import Profile", "import Section", "duplicate component"),
        ("import Profile", "const x = ; import Profile", "syntax"),
        ("components/Profile", "components/Absent", "Absent"),
    ] {
        let err = compile_in(
            &src.replace(before, after),
            &reg,
            Path::new("../../examples/settings"),
        )
        .unwrap_err();
        assert!(err.message.contains(reason), "{err:?}");
    }
}

#[test]
fn dependency_graph() {
    let dir = std::env::temp_dir().join(format!("ruvue-modules-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let reg = Registry::new().unwrap();
    let file = dir.join("Child.ruvue");
    let src = r#"<script setup>import A from './Child.ruvue'
import B from '././Child.ruvue'</script><template><Window><A/><B/></Window></template>"#;
    fs::write(&file, "<template><Text>ok</Text></template>").unwrap();
    assert_eq!(
        compile_in(src, &reg, &dir)
            .unwrap()
            .matches("component RuvueLocal")
            .count(),
        1
    );
    for (body, expected) in [
        (src, "Import cycle"),
        (
            "<template><VerticalLayout><slot/><slot/></VerticalLayout></template>",
            "default slot",
        ),
        (
            "<template><Text>{{ missing }}</Text></template>",
            "Undeclared",
        ),
        (
            "<template><Text class=\"missing\"/></template>",
            "Undefined",
        ),
        (
            "<script setup>defineProps({ok:Boolean})</script><template><Text :text=\"ok\"/></template>",
            "type",
        ),
    ] {
        fs::write(&file, body).unwrap();
        let err = compile_in(src, &reg, &dir).unwrap_err();
        assert!(
            err.message.contains("Child.ruvue") && err.message.contains(expected),
            "{err:?}"
        );
    }
    fs::remove_file(file).unwrap();
    fs::remove_dir(dir).unwrap();
}
