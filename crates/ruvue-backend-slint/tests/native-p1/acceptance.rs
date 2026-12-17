use super::*;
use slint::platform::{Key, PointerEventButton, WindowEvent};
fn key(window: &slint::Window, text: slint::SharedString) {
    window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    window.dispatch_event(WindowEvent::KeyReleased { text });
}
pub fn verify() {
    macro_rules! settings_check {
        ($window:expr,$attach:expr) => {{
            let prefs = $window;
            prefs.show().unwrap();
            let mount = ($attach)(&prefs);
            mount();
            let controls = |name: &str| {
                testing::ElementQuery::from_root(&prefs)
                    .match_type_name(name)
                    .find_all()
            };
            let find = |label: &str| {
                testing::ElementQuery::from_root(&prefs)
                    .match_accessible_label(label)
                    .find_first()
            };
            let reset = || find("Reset").unwrap();
            let switches = controls("Switch");
            let name = &controls("LineEdit")[0];
            let defaults = || {
                assert_eq!(reset().accessible_enabled(), Some(false));
                assert_eq!(name.accessible_value().unwrap(), "Alex");
                assert_eq!(
                    switches
                        .iter()
                        .map(|s| s.accessible_checked().unwrap())
                        .collect::<Vec<_>>(),
                    [true, false, true]
                );
                assert!(find("Default settings").is_some() && find("Success").is_some());
            };
            defaults();
            switches[1].invoke_accessible_default_action();
            mount();
            assert!(
                find("Unsaved changes").is_some() && reset().accessible_enabled() == Some(true)
            );
            reset().invoke_accessible_default_action();
            mount();
            defaults();
            name.set_accessible_value("Sam");
            assert_eq!(name.accessible_value().unwrap(), "Sam");
            for switch in &switches {
                switch.invoke_accessible_default_action();
                mount();
            }
            assert_eq!(
                switches
                    .iter()
                    .map(|s| s.accessible_checked().unwrap())
                    .collect::<Vec<_>>(),
                [false, true, false]
            );
            assert!(find("Last change · Build alerts").is_some() && find("Success").is_none());
            reset().invoke_accessible_default_action();
            mount();
            defaults();
            assert!(find("Last change · Build alerts").is_none());
            prefs.hide().unwrap();
        }};
    }
    settings_check!(SettingsControl::new().unwrap(), |_: &SettingsControl| {
        || {}
    });
    settings_check!(Settings::new().unwrap(), |p: &Settings| {
        let m = host_settings::attach(p).unwrap();
        move || {
            m.check().unwrap();
            testing::mock_elapsed_time(std::time::Duration::ZERO);
            m.check().unwrap();
        }
    });
    let form = Bindings::new().unwrap();
    form.show().unwrap();
    let m = host_bindings::attach(&form).unwrap();
    let mount = || m.check().unwrap();
    mount();
    let field = |name: &str| {
        testing::ElementQuery::from_root(&form)
            .match_type_name(name)
            .find_first()
            .unwrap()
    };
    let label = |name: &str| {
        testing::ElementQuery::from_root(&form)
            .match_accessible_label(name)
            .find_first()
            .unwrap_or_else(|| panic!("Missing {name}"))
    };
    field("TextInput").set_accessible_value("First");
    assert_eq!(field("LineEdit").accessible_value().unwrap(), "First");
    field("LineEdit").set_accessible_value("Second");
    assert_eq!(field("TextInput").accessible_value().unwrap(), "Second");
    field("Slider").invoke_accessible_increment_action();
    field("SpinBox").invoke_accessible_increment_action();
    assert_ne!(field("Slider").accessible_value().unwrap(), "40");
    assert_eq!(field("SpinBox").accessible_value().unwrap(), "3");
    label("Capture name").invoke_accessible_default_action();
    mount();
    label("Reset").invoke_accessible_default_action();
    mount();
    label("Last snapshot · Second");
    assert_eq!(field("LineEdit").accessible_value().unwrap(), "Ruvue");
    assert_eq!(field("Slider").accessible_value().unwrap(), "40");
    assert_eq!(field("SpinBox").accessible_value().unwrap(), "2");
    form.hide().unwrap();

    let events = Events::new().unwrap();
    events.show().unwrap();
    let m = host_events::attach(&events).unwrap();
    let mount = || m.check().unwrap();
    mount();
    let field = |name: &str| {
        testing::ElementQuery::from_root(&events)
            .match_type_name(name)
            .find_first()
            .unwrap()
    };
    let label = |name: &str| {
        testing::ElementQuery::from_root(&events)
            .match_accessible_label(name)
            .find_first()
            .unwrap_or_else(|| panic!("Missing {name}"))
    };
    let edit = field("LineEdit");
    edit.mock_single_click(PointerEventButton::Left);
    edit.set_accessible_value("Letter");
    key(events.window(), Key::Return.into());
    mount();
    label("Confirmed · Letter");
    label("No submission yet");
    field("SpinBox").invoke_accessible_increment_action();
    label("Submit").mock_single_click(PointerEventButton::Left);
    mount();
    label("Letter");
    label("3");
    label("1");
    edit.mock_single_click(PointerEventButton::Left);
    key(events.window(), Key::Tab.into());
    key(events.window(), Key::Tab.into());
    key(events.window(), " ".into());
    mount();
    label("2");
}
