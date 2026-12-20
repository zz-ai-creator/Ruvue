use ruvue_backend_ruvis::compile_program;
use std::path::Path;

#[test]
fn shared_attributes_are_static_only() {
    let entry = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rust-tasks/App.rv");
    let program = compile_program(&entry).unwrap();
    let code = program.static_host("native", "software", "desktop", "");
    let count = code.matches("Template{source_tag:").count();
    let sets = code.matches("static OPTIONS_").count();
    assert!(sets > 1 && sets < count);
    assert_eq!(count, code.matches("options:&OPTIONS_").count());
    let dynamic = program.release_host("native", "software", "desktop", "");
    assert!(!dynamic.contains("struct TemplateOptions"));
    assert!(!dynamic.contains("options:&OPTIONS_"));
}
