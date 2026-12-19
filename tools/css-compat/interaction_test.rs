#[test]
fn css_scene_interactions() {
    let mut scene = Scene::new(320, 160, 1.).unwrap();
    let mut live = Live::new();
    let model = Model::default();
    live.sync(&mut scene, &model).unwrap();
    scene.render().unwrap();
    let handle = |id| {
        live.mounted
            .iter()
            .find(|(k, _)| k.0 == id)
            .unwrap()
            .1
            .handle
    };
    let (outer, inner, text) = (handle(1), handle(2), handle(3));
    scene.select_text((text, 0), (text, 6)).unwrap();
    assert_eq!(scene.selected_text(""), "Sample");
    assert!(scene.scroll_range(outer).unwrap().1 > 0.);
    assert!(scene.scroll_range(inner).unwrap().1 > 0.);
    scene.wheel_xy(20, 40, 0., 800.);
    scene.wheel_xy(20, 40, 0., 10.);
    assert_eq!(scene.scroll_range(outer).unwrap().0, 0.);
    scene.pointer_move(20, 40);
    assert!(matches!(scene.cursor(), ui::Cursor::Pointer));
    live.sync(&mut scene, &model).unwrap();
    scene.render().unwrap();
    assert!(matches!(scene.cursor(), ui::Cursor::Crosshair));
    scene.wheel_xy(20, 40, 0., 10.);
    assert!(scene.scroll_range(outer).unwrap().0 > 0.);
    scene.scroll_to(inner, 0.).unwrap();
    scene.scroll_to(outer, 0.).unwrap();
    scene.render().unwrap();
    assert!(scene.select_text((text, 0), (text, 6)).is_err());
    scene.pointer_move(175, 40);
    live.sync(&mut scene, &model).unwrap();
    scene.render().unwrap();
    assert!(matches!(scene.cursor(), ui::Cursor::Pointer));
    scene.select_text((text, 0), (text, 6)).unwrap();
    scene.clear_text_selection();
    scene.render().unwrap();
    let bar = |s: &Scene| s.pixels()[120 * 320..136 * 320].to_vec();
    let painted = bar(&scene);
    scene.pointer_move(50, 128);
    live.sync(&mut scene, &model).unwrap();
    scene.render().unwrap();
    assert_ne!(bar(&scene), painted);
    scene.pointer_move(250, 150);
    live.sync(&mut scene, &model).unwrap();
    scene.render().unwrap();
    assert_eq!(bar(&scene), painted);
}
