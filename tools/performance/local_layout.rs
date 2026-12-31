//! Run as main.rs with the native Runtime.rv host manifest.
use ruvis::ui::{
    Change, Ink, Scene, Visual,
    taffy::{Overflow, Point, prelude::*},
};
use std::time::Instant;
fn main() {
    let mut scene = Scene::with_page_grid(800, 600, 1.25).unwrap();
    scene.set_render_timing(true);
    let parent = scene
        .append(
            scene.root(),
            Style {
                position: Position::Absolute,
                size: Size {
                    width: length(320.),
                    height: length(56.),
                },
                overflow: Point {
                    x: Overflow::Clip,
                    y: Overflow::Clip,
                },
                ..Default::default()
            },
            Visual::Empty,
        )
        .unwrap();
    let a = scene
        .append(
            parent,
            Style::default(),
            Visual::Panel(Ink::Rgb(0x3276aa), 0.),
        )
        .unwrap();
    let b = scene
        .append(
            parent,
            Style {
                flex_grow: 1.,
                ..Default::default()
            },
            Visual::Panel(Ink::Rgb(0x22bb99), 0.),
        )
        .unwrap();
    for _ in 0..10000 {
        scene
            .append(
                scene.root(),
                Style {
                    position: Position::Absolute,
                    size: Size {
                        width: length(10.),
                        height: length(12.),
                    },
                    ..Default::default()
                },
                Visual::Empty,
            )
            .unwrap();
    }
    scene.render().unwrap();
    for i in 0..24 {
        let width = if i % 2 == 0 { 95. } else { 216. };
        let mut style = Style::default();
        style.size.width = length(width);
        let start = Instant::now();
        scene
            .apply(vec![Change::Layout(a, Box::new(style))])
            .unwrap();
        let s = scene.render().unwrap();
        let elapsed = start.elapsed();
        let rect = scene.layout_bounds(a).unwrap().unwrap();
        assert_eq!(rect[2], width);
        assert_eq!(scene.layout_bounds(b).unwrap().unwrap()[0], width);
        let hash = scene.pixels().iter().fold(0u64, |h, v| {
            h.rotate_left(5).wrapping_mul(16777619) ^ *v as u64
        });
        if i >= 4 {
            println!(
                "{} {} {} {} {} {} {}",
                elapsed.as_nanos(),
                s.compute_time.as_nanos(),
                s.collect_time.as_nanos(),
                s.collected,
                s.layout_passes,
                s.painted,
                hash
            );
        }
    }
    if std::env::var_os("RO_MEASURE_MEMORY").is_some() {
        use std::io::Write;
        std::io::stdout().flush().unwrap();
        std::io::stdin().read_line(&mut String::new()).unwrap();
    }
}
