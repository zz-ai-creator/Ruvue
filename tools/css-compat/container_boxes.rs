//! Standalone layout-boxes 1 probe, compiled only by container_boxes.py.
use ruvis::ui::{taffy::prelude::*, *};

fn main() {
    let mut scene = Scene::new(500, 250, 1.25).unwrap();
    for (label, width, left) in [
        ("fixed", length(320.), 0.),
        ("fractional", length(319.75), 0.),
        ("percentage", percent(0.75), 0.),
        ("offscreen", length(320.), 800.),
        ("intrinsic", Dimension::max_content(), 0.),
    ] {
        let style = Style {
            position: Position::Absolute,
            inset: Rect {
                left: length(left),
                top: length(0.),
                right: auto(),
                bottom: auto(),
            },
            size: Size {
                width,
                height: length(60.),
            },
            box_sizing: BoxSizing::BorderBox,
            padding: Rect {
                left: length(8.),
                right: length(8.),
                top: length(4.),
                bottom: length(4.),
            },
            border: Rect {
                left: length(2.),
                right: length(2.),
                top: length(2.),
                bottom: length(2.),
            },
            ..Default::default()
        };
        let h = scene
            .append(scene.root(), style.clone(), Visual::Empty)
            .unwrap();
        let child = Style {
            size: Size {
                width: length(180.),
                height: length(16.),
            },
            flex_shrink: 0.,
            ..Default::default()
        };
        scene.append(h, child, Visual::Empty).unwrap();
        assert_eq!(scene.layout_boxes(h).unwrap(), None);
        scene.render().unwrap();
        let before = scene.layout_boxes(h).unwrap().unwrap();
        if label == "offscreen" {
            assert!(scene.layout_bounds(h).unwrap().is_none());
        }
        println!(
            "{} {} {}",
            label, before.content_rect[2], before.content_rect[3]
        );
        scene
            .apply(vec![Change::Layout(
                h,
                Box::new(Style {
                    display: Display::None,
                    ..style
                }),
            )])
            .unwrap();
        assert_eq!(scene.layout_boxes(h).unwrap(), Some(before));
        scene.render().unwrap();
        assert_eq!(scene.layout_boxes(h).unwrap(), None);
    }
}
