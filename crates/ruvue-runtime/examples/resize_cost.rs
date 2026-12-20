//! Isolate observer indexing and delivery from platform layout and worker scheduling.
use ruvue_runtime::{
    app::*,
    tasks::{TaskPort, Tasks},
};
use std::{collections::BTreeMap, hint::black_box, time::Instant};

fn main() {
    println!("mounted,observed,changed,batch,p50_ns,p95_ns,p99_ns");
    for mounted in [100u64, 10_000] {
        for (observed, changed) in [(0, false), (1, false), (1, true), (100, true)] {
            let port = TaskPort::default();
            let mut tasks = Tasks::<usize>::attach(&port, &("root".into(), String::new()));
            let host = port.host();
            host.enable_layout_boxes();
            let rows = (1..=mounted)
                .map(|id| MountedElement {
                    id: "item".into(),
                    parents: vec![],
                    node: Element {
                        instance: id,
                        ..Default::default()
                    },
                })
                .collect();
            host.publish_frame(Viewport::default(), Default::default(), rows);
            let observer = tasks
                .resize_observer("sizes", |count, entries, _| *count += entries.len())
                .unwrap();
            for target in host.elements("item", None).iter().take(observed) {
                assert!(observer.observe(target, ResizeBox::ContentBox));
            }
            let batch = if observed == 0 {
                10000
            } else if mounted == 100 {
                100
            } else {
                8
            };
            let nodes = (1..=mounted).map(|i| (i, i)).collect::<BTreeMap<_, _>>();
            let mut index = SizeIndex::default();
            let mut count = 0;
            let mut samples = Vec::new();
            for round in 0..120 {
                let start = Instant::now();
                for frame in 0..batch {
                    let width = if changed && frame % 2 == 1 { 20. } else { 10. };
                    let (ids, script) = index.sample(
                        host,
                        &nodes,
                        |v| *v,
                        |handle| LayoutBoxes {
                            content_rect: [0., 0., width, *black_box(handle) as f32],
                            ..Default::default()
                        },
                    );
                    assert!(script.is_empty());
                    for id in ids {
                        assert!(tasks.deliver(&mut count, id, false));
                    }
                }
                if round >= 20 {
                    samples.push(start.elapsed().as_nanos() / batch as u128);
                }
            }
            assert_eq!(
                count,
                if changed {
                    observed * batch * 120
                } else {
                    observed
                }
            );
            samples.sort_unstable();
            println!(
                "{mounted},{observed},{changed},{batch},{},{},{}",
                samples[49], samples[94], samples[98]
            );
        }
    }
}
