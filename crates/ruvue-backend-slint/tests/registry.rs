use ruvue_backend_slint::{Registry, compile_with};
use std::path::Path;

const KIT: &str = "../../examples/registry/vendor/index.slint";
const OTHER: &str = "tests/libs/other.slint";
fn load(ns: &str, file: &str) -> Registry {
    let mut reg = Registry::new().unwrap();
    reg.add(ns, Path::new(file)).unwrap();
    reg
}
fn template(body: &str) -> String {
    format!("<template>\n<Window>{body}</Window>\n</template>")
}

#[test]
fn inherited_and_reexported() {
    let reg = load("Kit", KIT);
    assert_eq!(
        reg.names()
            .filter(|s| s.starts_with("Kit."))
            .collect::<Vec<_>>(),
        ["Kit.Panel"]
    );
    let meta = reg.describe("Kit.Panel").unwrap();
    for phrase in [
        "@children",
        "in density: Density [compact, relaxed]",
        "out usable-width: length",
        "resized: callback(length)",
    ] {
        assert!(meta.contains(phrase), "{meta}");
    }
    assert!(!meta.contains("internal-counter"));
    let src = template(r#"<Kit.Panel density="compact" inset="2px"><div/></Kit.Panel>"#);
    let s = compile_with(&src, &reg).unwrap();
    assert!(s.contains("Panel as RuvueLib3XKit-Panel"));
    assert!(s.contains("density: compact;"));
    assert!(s.contains("Rectangle {"));
}

#[test]
fn namespace_isolation_and_repeated_registration() {
    let mut reg = load("", KIT);
    reg.add("", Path::new(KIT)).unwrap();
    assert!(
        reg.add("", Path::new(OTHER))
            .unwrap_err()
            .message
            .contains("Duplicate")
    );
    reg.add("Acme", Path::new(OTHER)).unwrap();
    let s = compile_with(
        &template("<Panel><Acme.Panel>Title</Acme.Panel></Panel>"),
        &reg,
    )
    .unwrap();
    assert!(s.contains("label: \"Title\";"));
    assert_eq!(s.matches("import {").count(), 2);
    assert_eq!(
        reg.names().count(),
        Registry::new().unwrap().names().count() + 2
    );
}

#[test]
fn types_and_visibility() {
    let reg = load("", OTHER);
    let attrs = r##"active="true" count="-2" level="0.5" timeout="100ms" accent="#010203" user_name="A &amp; B""##;
    let s = compile_with(&template(&format!("<Panel {attrs}/>")), &reg).unwrap();
    assert!(s.contains("user-name: \"A & B\";"));
    assert!(s.contains("count: -2;"));
    assert!(!reg.describe("Panel").unwrap().contains("secret"));
    for attrs in [
        r#"total="1""#,
        r#"secret="x""#,
        r#"submit="x""#,
        r#"active="yes""#,
        r#"count="1.5""#,
        r#"count="2147483648""#,
        r#"timeout="20""#,
        r#"level="NaN""#,
        r#"accent="red""#,
        r#"user-name="a" user_name="b""#,
        r#"level="2; foo: 1""#,
        r#":label="name""#,
    ] {
        let src = template(&format!("<Panel {attrs}/>"));
        let err = compile_with(&src, &reg).unwrap_err();
        assert!(err.diagnostic(&src).starts_with("2:"), "{attrs}");
    }
}
#[test]
fn invalid_enums_slots_and_duplicate_text() {
    let reg = load("Kit", KIT);
    for bad in [
        r#"<Kit.Panel density="other"/>"#,
        r#"<Kit.Panel inset="3"/>"#,
        r#"<Kit.Panel usable-width="1px"/>"#,
        "<Kit.Panel>text</Kit.Panel>",
    ] {
        assert!(compile_with(&template(bad), &reg).is_err());
    }
    let other = load("", OTHER);
    for bad in [
        r#"<Panel label="one">two</Panel>"#,
        "<Panel><div/></Panel>",
        "<Settings/>",
    ] {
        assert!(compile_with(&template(bad), &other).is_err());
    }
}
#[test]
fn standard_library_reexport() {
    let reg = load("Std", "tests/libs/standard.slint");
    let s = compile_with(
        &template("<Std.StandardButton>OK</Std.StandardButton>"),
        &reg,
    )
    .unwrap();
    assert!(s.contains("text: \"OK\";"));
    assert!(
        reg.describe("Std.StandardButton")
            .unwrap()
            .contains("clicked: callback(")
    );
}
