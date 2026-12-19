use ruvue_backend_ruvis::{compile_development, watch_wire::header};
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
