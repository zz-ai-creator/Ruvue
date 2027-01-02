use super::*;
#[test]
fn live_declarations() {
    let host = Host::default();
    host.present(crate::app::Viewport::default());
    let element = Element {
        host: host.clone(),
        instance: 7,
    };
    let list = element.class_list();
    let style = element.style();
    assert!(matches!(list.add(""), Err(WebError::SyntaxError)));
    assert!(matches!(
        list.remove("x y"),
        Err(WebError::InvalidCharacterError)
    ));
    assert!(matches!(
        style.get_property_value("width"),
        Err(WebError::NotSupportedError)
    ));
    style.set_property("opacity", "1", "bad").unwrap();
    let (wake, ready) = std::sync::mpsc::channel();
    host.wake_ui(move || wake.send(()).unwrap());
    std::thread::scope(|scope| {
        let worker = scope.spawn(move || {
            list.add("hot").unwrap();
            assert!(list.contains("hot"));
            assert_eq!(list.item(0).as_deref(), Some("hot"));
            assert_eq!(list.value(), "hot");
            assert!(!list.toggle("hot", None).unwrap());
            list.remove("hot").unwrap();
            style.set_property("OPACITY", "0.5", "IMPORTANT").unwrap();
            assert_eq!(style.get_property_value("opacity").unwrap(), "0.5");
            assert_eq!(style.get_property_priority("opacity").unwrap(), "important");
            assert_eq!(style.remove_property("opacity").unwrap(), "0.5");
        });
        let mut enabled = false;
        let mut value = String::new();
        let mut count = 0;
        while count < 10 {
            ready
                .recv_timeout(std::time::Duration::from_secs(2))
                .unwrap();
            host.service_web(|id, op| {
                assert_eq!(id, 7);
                count += 1;
                match op {
                    WebOp::ToggleClass(name, force) => {
                        assert_eq!(name, "hot");
                        enabled = force.unwrap_or(!enabled);
                        WebValue::Bool(enabled)
                    }
                    WebOp::Classes => {
                        WebValue::Classes(if enabled { vec!["hot".into()] } else { vec![] })
                    }
                    WebOp::InlineOpacity(Some((v, important)), false) => {
                        assert_eq!(important, !v.is_empty());
                        WebValue::Text(std::mem::replace(&mut value, v))
                    }
                    WebOp::InlineOpacity(None, priority) => WebValue::Text(if priority {
                        "important".into()
                    } else {
                        value.clone()
                    }),
                    _ => panic!(),
                }
            });
        }
        worker.join().unwrap();
    });
}
