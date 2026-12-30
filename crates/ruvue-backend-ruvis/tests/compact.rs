use ruvue_backend_ruvis::compile_program;
use std::path::Path;

#[test]
fn attribute_sharing_follows_host_lifetime() {
    let entry = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rust-tasks/App.rv");
    let program = compile_program(&entry).unwrap();
    let code = program.static_host("native", "software", "desktop", "");
    let count = code.matches("Template{source_tag:").count();
    let sets = code.matches("static OPTIONS_").count();
    assert!(sets > 1 && sets < count);
    let blocks = code.matches("static BLOCK_").count();
    assert!(blocks < count && blocks >= sets);
    assert_eq!(
        count,
        code.matches("block:&BLOCK_").count() + code.matches("block:SUBTREE_").count()
    );
    assert_eq!(blocks, code.matches("options:&OPTIONS_").count());
    let desktop = ruvue_backend_ruvis::desktop_host(true);
    let dynamic = program.release_host("native", "software", "desktop", desktop);
    assert!(dynamic.contains("options: std::sync::Arc<TemplateOptions>"));
    assert!(dynamic.contains("options.entry(("));
    assert!(dynamic.contains("attrs: std::sync::Arc<TemplateAttrs>"));
    assert!(dynamic.contains("text:node.bindings.text.bind()"));
    assert!(dynamic.contains("query_classes:queries.append(&node.query_classes)"));
    assert!(dynamic.contains("map(query_class_entry)"));
    assert!(dynamic.contains("let mut scene = scene_for_template(size);"));
    assert!(dynamic.contains("Scene::with_capacity("));
    assert!(!dynamic.contains("trait SceneCapacity"));
    assert!(dynamic.contains("document().tree.mount_capacity"));
    assert!(dynamic.contains("rows.len() > 32_768"));
    assert!(dynamic.contains("b.list.is_some() || b.condition.is_some() || b.windowed"));
    let watch = program.development_host("native", "software", "desktop", desktop);
    assert!(!watch.contains("scene_for_template"));
    assert!(!watch.contains("struct TemplateOptions"));
    assert!(!watch.contains("struct TemplateAttrs"));
    assert!(!watch.contains("struct QueryStore"));
    let preview = program.development_host(
        "native",
        "software",
        "inspect",
        "fn execute() -> Check<Json> {}",
    );
    assert!(preview.contains("struct Live<'d>"));
    assert!(preview.contains("scalars: Vec<String>"));
    assert!(preview.contains("scalars.push(name.to_owned())"));
    assert!(preview.contains("set_scalar(&document().slots[index],"));
    assert!(!preview.contains("fn set_scalar(&mut self, name: &'static str"));
    assert!(dynamic.contains("scalars: Vec<&'static str>"));
    assert!(!preview.contains("let class=t.class_fields.first().copied();"));
    assert!(preview.contains("let classes = match t.class_fields.first().copied()"));
    assert!(!watch.contains("decode_shared_measured"));
    assert!(!dynamic.contains("options:&OPTIONS_"));
}

#[test]
fn repeated_component_keeps_distinct_sites_in_both_hosts() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/template-pool/App.rv");
    let p = compile_program(&path).unwrap();
    let source = p.static_host("native", "software", "desktop", "");
    assert!(source.contains("const SUBTREE_"));
    assert!(source.matches("block:SUBTREE_").count() >= 12);
    assert!(source.contains("(site:usize)->Slot"));
    assert!(source.contains("(site:usize)->Event"));
    let bytes = p.binary_view("native", "software", "desktop").unwrap();
    let wire = ruvue_view::binary::decode(&bytes).unwrap();
    let plan = wire.bridge.as_ref().unwrap().plan.as_ref().unwrap();
    let actions: Vec<_> = plan
        .events
        .values()
        .filter(|e| e.name == "add")
        .map(|e| e.site)
        .collect();
    assert_eq!(actions.len(), 2);
    assert_ne!(actions[0], actions[1]);
    let pool = ruvue_view::pool::Pool::build(wire.nodes.iter().enumerate().map(|(i, n)| {
        (
            n.parent,
            (n.style_owner.unwrap_or(i), n.literal.is_some(), n.mask),
        )
    }));
    assert!(pool.templates.iter().any(|row| row.len() >= 6));
    assert_eq!(pool.slots().count(), wire.nodes.len());
    assert_eq!(ruvue_view::binary::encode(wire).unwrap(), bytes);
}

#[test]
fn lowered_radio_literals_remain_available_to_selectors() {
    let entry = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../apps/cli/tests/fixtures/rust/complex/App.rv");
    compile_program(&entry).unwrap();
}
