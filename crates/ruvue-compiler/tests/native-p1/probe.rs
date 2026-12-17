include!(concat!(env!("RUVUE_MOUNTS"), "/Geometry.rs"));
include!(concat!(env!("RUVUE_MOUNTS"), "/Confirm.rs"));
include!(concat!(env!("RUVUE_MOUNTS"), "/Recorder.rs"));
include!(concat!(env!("RUVUE_MOUNTS"), "/People.rs"));
include!(concat!(env!("RUVUE_MOUNTS"), "/Bindings.rs"));
include!(concat!(env!("RUVUE_MOUNTS"), "/Events.rs"));
include!(concat!(env!("RUVUE_MOUNTS"), "/Settings.rs"));
mod acceptance;
use i_slint_backend_testing as testing;
use slint::ComponentHandle;
slint::include_modules!();
fn main() {
    slint::platform::set_platform(Box::new(testing::TestingBackend::new(
        testing::TestingBackendOptions {
            mock_time: true,
            renderer_name: Some("software".into()),
            ..Default::default()
        },
    )))
    .unwrap();
    acceptance::verify();
    recorder();
    let app = App::new().unwrap();
    app.show().unwrap();
    let mount = host_people::attach(&app).unwrap();
    mount.check().unwrap();
    let query = || testing::ElementQuery::from_root(&app).match_descendants();
    let find = |s: &str| query().match_accessible_label(s).find_first();
    assert!(find("Ada").is_some() && find("Lin").is_some());
    let model = std::rc::Rc::new(slint::VecModel::from(vec![(
        slint::SharedString::from("Alex"),
        true,
    )]));
    let control = RowsControl::new().unwrap();
    control.show().unwrap();
    control.set_users(model.clone().into());
    let compare = || {
        let values = |query: testing::ElementQuery| {
            query
                .match_type_name("Text")
                .find_all()
                .into_iter()
                .filter_map(|el| el.accessible_label())
                .filter(|s| matches!(s.as_str(), "Alex" | "Bo" | "Cam" | "Online"))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            values(testing::ElementQuery::from_root(&app)),
            values(testing::ElementQuery::from_root(&control))
        );
    };
    app.set_rv_users(model.clone().into());
    compare();
    assert!(find("Alex").is_some());
    use slint::Model;
    model.push(("Bo".into(), false));
    compare();
    assert!(find("Bo").is_some());
    let row_y = |label: &str| find(label).unwrap().absolute_position().y;
    assert!(row_y("Alex") < row_y("Bo"));
    model.set_vec(vec![("Bo".into(), false), ("Alex".into(), true)]);
    compare();
    assert!(row_y("Bo") < row_y("Alex"));
    model.remove(1);
    compare();
    assert!(find("Alex").is_none() && find("Online").is_none());
    model.set_row_data(0, ("Cam".into(), true));
    compare();
    assert!(find("Cam").is_some() && find("Online").is_some());
    let key = |text: slint::SharedString| {
        app.window()
            .dispatch_event(slint::platform::WindowEvent::KeyPressed { text: text.clone() });
        app.window()
            .dispatch_event(slint::platform::WindowEvent::KeyReleased { text });
    };
    key(slint::platform::Key::Tab.into());
    use i_slint_core::input::{InternalKeyEvent, KeyEventType};
    app.window()
        .dispatch_event(WindowEvent::internal(InternalKeyEvent {
            event_type: KeyEventType::UpdateComposition,
            preedit_text: "jie".into(),
            ..Default::default()
        }));
    assert_eq!(find("Search").unwrap().accessible_value().unwrap(), "");
    let mut commit = InternalKeyEvent {
        event_type: KeyEventType::CommitComposition,
        ..Default::default()
    };
    commit.key_event.text = "界".into();
    app.window().dispatch_event(WindowEvent::internal(commit));
    assert_eq!(find("Search").unwrap().accessible_value().unwrap(), "界");
    key(slint::platform::Key::Tab.into());
    key(" ".into());
    mount.check().unwrap();
    assert!(find("Kai").is_some() && find("Cam").is_none() && find("Search").is_none());
    find("Update").unwrap().invoke_accessible_default_action();
    mount.check().unwrap();
    assert_eq!(find("Search").unwrap().accessible_value().unwrap(), "");
    find("Clear").unwrap().invoke_accessible_default_action();
    mount.check().unwrap();
    assert!(find("Kai").is_none() && find("Online").is_none());
    let original = app.get_dark();
    assert!(!original);
    let reference = Reference::new().unwrap();
    reference.show().unwrap();
    let g = Geometry::new().unwrap();
    g.show().unwrap();
    let mount = host_geometry::attach(&g).unwrap();
    mount.check().unwrap();
    let get = |label: &str| {
        testing::ElementQuery::from_root(&g)
            .match_descendants()
            .match_accessible_label(label)
            .find_first()
            .unwrap_or_else(|| panic!("{label}"))
    };
    use slint::platform::WindowEvent;
    for (w, scale) in [(220., 1.), (440., 2.)] {
        for window in [g.window(), reference.window()] {
            window.dispatch_event(WindowEvent::ScaleFactorChanged {
                scale_factor: scale,
            });
            window.set_size(slint::PhysicalSize::new(
                (w * scale) as u32,
                (360. * scale) as u32,
            ));
            window.dispatch_event(WindowEvent::Resized {
                size: slint::LogicalSize::new(w, 360.),
            });
        }
        let span = get("Span");
        assert_eq!(span.absolute_position().x, 6.);
        assert_eq!(
            span.size().height,
            get("A").size().height + get("B").size().height
        );
        assert_eq!(
            get("B").absolute_position().x + get("B").size().width,
            w - 6.
        );
        let first = get("First").absolute_position();
        assert!(first.x > get("Second").absolute_position().x);
        assert_eq!(first.y > get("Third").absolute_position().y, w == 220.);
        assert!(g.get_dark());
        assert_eq!(original, app.get_dark());
        g.set_rv_shown(true);
        reference.set_shown(true);
        let snap = g.window().take_snapshot().unwrap();
        let expected = reference.window().take_snapshot().unwrap();
        assert_eq!(snap.width(), (w * scale) as u32);
        assert_eq!(snap.height(), (360. * scale) as u32);
        assert!(
            snap.as_bytes() == expected.as_bytes(),
            "Rendering differs from native Slint at scale {scale}"
        );
        g.set_rv_shown(false);
        reference.set_shown(false);
        let hidden = g.window().take_snapshot().unwrap();
        assert!(hidden.as_bytes() != snap.as_bytes());
        assert!(hidden.as_bytes() == reference.window().take_snapshot().unwrap().as_bytes());
    }
    for text in [
        slint::platform::Key::Tab.into(),
        slint::SharedString::from(" "),
    ] {
        g.window()
            .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        g.window().dispatch_event(WindowEvent::KeyReleased { text });
    }
    mount.check().unwrap();
    assert_eq!(g.get_rv_count(), 1);
}

fn recorder() {
    let rec = Recorder::new().unwrap();
    rec.show().unwrap();
    let mount = host_recorder::attach(&rec).unwrap();
    mount.check().unwrap();
    let advance = |ms| {
        mount.check().unwrap();
        testing::mock_elapsed_time(std::time::Duration::from_millis(ms));
        mount.check().unwrap();
    };
    advance(1200);
    assert_eq!(rec.get_rv_ticks(), 0);
    assert_eq!(rec.get_rv_changes(), 0);
    let query = |name: &str| {
        testing::ElementQuery::from_root(&rec)
            .match_descendants()
            .match_accessible_label(name)
            .find_first()
            .unwrap_or_else(|| panic!("Missing {name}"))
    };
    let opacity = || {
        testing::ElementQuery::from_root(&rec)
            .match_descendants()
            .match_type_name("Rectangle")
            .find_all()
            .into_iter()
            .find(|el| el.size().height == 48.)
            .unwrap()
            .computed_opacity()
    };
    assert_eq!(opacity(), 0.6);
    query("Start or pause").invoke_accessible_default_action();
    advance(1);
    assert_eq!(rec.get_rv_changes(), 1);
    let start = opacity();
    advance(85);
    let middle = opacity();
    assert!(middle > start && middle < 1.);
    rec.set_rv_running(false);
    advance(1);
    let _ = opacity();
    advance(40);
    assert!(opacity() < middle);
    rec.set_rv_running(true);
    advance(1);
    let _ = opacity();
    advance(250);
    assert_eq!(rec.get_rv_changes(), 3);
    assert_eq!(opacity(), 1.);
    rec.set_rv_running(true);
    advance(760);
    assert_eq!(rec.get_rv_ticks(), 1);
    advance(1010);
    assert_eq!(rec.get_rv_ticks(), 2);
    assert_eq!(rec.get_rv_changes(), 3);
    rec.set_rv_running(false);
    advance(10);
    advance(2000);
    assert_eq!(rec.get_rv_ticks(), 2);
    let changes = rec.get_rv_changes();
    rec.set_rv_running(true);
    rec.set_rv_running(false);
    advance(10);
    assert_eq!(rec.get_rv_changes(), changes);
    for _ in 0..2 {
        query("Details").invoke_accessible_default_action();
        advance(10);
        query("Close").invoke_accessible_default_action();
        advance(10);
        assert!(
            testing::ElementQuery::from_root(&rec)
                .match_descendants()
                .match_accessible_label("Close")
                .find_first()
                .is_none()
        );
    }
    let top = || query("Session activity").absolute_position().y;
    let start = top();
    query("Session activity").scroll(0., -30.);
    advance(300);
    assert!(top() < start);
    query("4 state changes").scroll(0., 30.);
    advance(300);
    query("Session activity").mock_single_click(slint::platform::PointerEventButton::Right);
    advance(100);
    let popups = || {
        i_slint_core::window::WindowInner::from_pub(rec.window())
            .active_popups()
            .len()
    };
    assert_eq!(popups(), 1);
    assert_eq!(top(), start);
    let press = |key: slint::platform::Key| {
        use slint::platform::WindowEvent;
        rec.window()
            .dispatch_event(WindowEvent::KeyPressed { text: key.into() });
        rec.window()
            .dispatch_event(WindowEvent::KeyReleased { text: key.into() });
        advance(50);
    };
    use slint::platform::Key;
    press(Key::DownArrow);
    press(Key::Return);
    assert_eq!(popups(), 2);
    press(Key::Return);
    assert_eq!(rec.get_rv_ticks(), 2);
    press(Key::LeftArrow);
    press(Key::UpArrow);
    press(Key::Return);
    assert_eq!(rec.get_rv_ticks(), 0);
    assert_eq!(popups(), 0);
    rec.set_rv_running(true);
    advance(1);
    let weak = rec.as_weak();
    rec.hide().unwrap();
    drop(rec);
    assert!(weak.upgrade().is_none());
    testing::mock_elapsed_time(std::time::Duration::from_millis(2000));
    let dlg = Confirm::new().unwrap();
    dlg.show().unwrap();
    let mount = host_confirm::attach(&dlg).unwrap();
    mount.check().unwrap();
    for (label, expected) in [("OK", true), ("Cancel", false)] {
        let button = testing::ElementQuery::from_root(&dlg)
            .match_descendants()
            .match_accessible_label(label)
            .find_first()
            .unwrap();
        button.invoke_accessible_default_action();
        mount.check().unwrap();
        assert_eq!(dlg.get_rv_accepted(), expected);
    }
}
