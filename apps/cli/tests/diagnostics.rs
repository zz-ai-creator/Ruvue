use ruvue_backend_slint::{Registry, compile_mapped};
use std::{fs, path::Path, process::Command};

fn check(file: &Path) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_ruvue"))
        .args(["check"])
        .arg(file)
        .output()
        .unwrap()
}

#[test]
fn maps_script_styles_text_and_generated_lines() {
    let reg = Registry::new().unwrap();
    let src = "<script setup>\r\nconst count = ref(1)\r\nfunction inc(){ count.value++ }\r\n</script>\r\n<template>\r\n<Window>\r\n<div class=\"card\">\r\n<Text>🙂 café</Text>\r\n<Button @click=\"inc\">Add</Button>\r\n</div>\r\n</Window>\r\n</template>\r\n<style scoped>\r\n.card { display: flex; padding: 2px; background: #fff; }\r\n.card { padding: 8px; }\r\n</style>";
    let out = compile_mapped(src, &reg, Path::new("Demo.ruvue")).unwrap();
    let map: serde_json::Value = serde_json::from_str(&out.source_map()).unwrap();
    assert_eq!(
        map["lines"].as_array().unwrap().len(),
        out.slint.lines().count()
    );
    assert!(map["lines"][0].is_null());
    assert!(out.source_location(0).is_none());
    assert!(out.source_location(usize::MAX).is_none());
    for (part, position) in [
        ("in-out property", "2:1"),
        ("padding: 8px", "15:9"),
        ("background: #fff", "14:38"),
        ("text: \"🙂", "8:7"),
        ("clicked =>", "9:9"),
        ("HorizontalLayout {", "7:1"),
    ] {
        let index = out.slint.lines().position(|s| s.contains(part)).unwrap();
        let location = out.source_location(index + 1).unwrap();
        assert_eq!(location, format!("Demo.ruvue:{position}"), "{part}");
        let offset = map["lines"][index]["byte"].as_u64().unwrap() as usize;
        assert!(src.is_char_boundary(offset));
    }
}

#[test]
fn frontend_and_backend_trace_same_import_chain() {
    let dir = std::env::temp_dir().join(format!("ruvue-diagnostics-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let root = dir.join("Root.ruvue");
    let child = dir.join("Panel.ruvue");
    let leaf = dir.join("Leaf.ruvue");
    fs::write(&root,"<script setup>\nimport Pane from './Panel.ruvue'\n</script><template><Window><Pane/></Window></template>").unwrap();
    fs::write(&child,"<script setup>\n  import Leaf from './Leaf.ruvue'\n</script><template><VerticalLayout><Leaf/></VerticalLayout></template>").unwrap();
    for (attr, reason) in [
        ("row=\"2\"", "GridLayout"),
        ("missing=\"2\"", "public and writable"),
    ] {
        let prefix = "  <Text text=\"🙂 café\" ";
        fs::write(
            &leaf,
            format!("<template>\r\n{prefix}{attr}/>\r\n</template>"),
        )
        .unwrap();
        let result = check(&root);
        let msg = String::from_utf8(result.stderr).unwrap();
        assert!(!result.status.success());
        assert!(
            msg.contains(&format!(
                "Leaf.ruvue:2:{}: error:",
                prefix.chars().count() + 1
            )),
            "{msg}"
        );
        for needle in [reason, "Panel.ruvue:2:3", "Root.ruvue:2:1", "^", "🙂 café"] {
            assert!(msg.contains(needle), "{msg}")
        }
        assert_eq!(msg.matches("imported from").count(), 2);
        assert_eq!(
            msg.contains("generated at App.slint:"),
            attr.starts_with("row")
        );
    }
    for file in [root, child, leaf] {
        fs::remove_file(file).unwrap()
    }
    fs::remove_dir(dir).unwrap();
}

#[test]
fn preserves_slint_warning_and_note() {
    let reg = Registry::new().unwrap();
    let src = "<template><Window><HorizontalLayout><Rectangle class=\"tile\"/></HorizontalLayout></Window></template>\n<style scoped>\n.tile { width: 100%; }\n</style>";
    let out = compile_mapped(src, &reg, Path::new("Warning.ruvue")).unwrap();
    let (failed, msgs) = out.check();
    let msg = msgs.join("\n");
    assert!(!failed, "{msg}");
    assert!(
        msg.contains("Warning.ruvue:3:9: warning:") && msg.contains("deprecated"),
        "{msg}"
    );
    assert!(msg.contains("Warning.ruvue:1:19: note:"), "{msg}");
}

#[test]
fn conflicting_constraints_point_to_css() {
    let reg = Registry::new().unwrap();
    let src = "<template><Window class=\"size\"/></template>\n<style scoped>\n.size { min-width: 80px;\n  max-width: 40px; }\n</style>";
    let Err(err) = compile_mapped(src, &reg, Path::new("Conflict.ruvue")) else {
        panic!("expected a conflict")
    };
    assert!(
        err.render(Path::new("Conflict.ruvue"), src)
            .contains("Conflict.ruvue:4:3: error:")
    );
}
