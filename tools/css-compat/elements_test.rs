#[test]
fn native_element_contracts() {
    let mut scene = Scene::new(420, 460, 1.).unwrap();
    let mut live = Live::new();
    let model = Model::default();
    live.sync(&mut scene, &model).unwrap();
    scene.render().unwrap();
    let handle = |tag| {
        live.mounted
            .iter()
            .find(|(k, _)| live.specs[k.0].source_tag == tag)
            .unwrap()
            .1
            .handle
    };
    for (tag, role) in [
        ("ul", Role::List),
        ("ol", Role::List),
        ("li", Role::ListItem),
        ("fieldset", Role::Group),
        ("div", Role::Heading(3)),
        ("h2", Role::Heading(4)),
    ] {
        assert_eq!(scene.semantics(handle(tag)).unwrap().1, &role, "{tag}");
    }
    let runs = &live
        .specs
        .iter()
        .find(|t| t.runs.len() == 4)
        .unwrap()
        .run_styles[0];
    assert!(runs[0].4 && runs[1].5);
    assert!(runs[2].0 < runs[0].0);
    assert_eq!(runs[3].2, 0x123456);
    let button = handle("button");
    assert_eq!(scene.focused(), Some(button));
    assert_eq!(
        scene.accessible_description(button),
        Some("More information")
    );
    assert!(scene.accessibility_hidden(handle("aside")));
    assert!(scene.bounds(handle("aside")).unwrap().is_some());
    assert!(scene.bounds(handle("article")).unwrap().is_none());
    let b = scene.bounds(handle("figure")).unwrap().unwrap();
    let [l, t, r, b] = b.edges();
    assert_eq!((r - l, b - t), (100, 20));
}
