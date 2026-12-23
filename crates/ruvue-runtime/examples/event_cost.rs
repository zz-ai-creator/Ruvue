//! Isolated synchronous event cost. Run with cargo run --release -p ruvue-runtime --example event_cost.
use ruvue_runtime::events::*;
use std::{cell::Cell, hint::black_box, rc::Rc, time::Instant};

fn sample(kind: Kind) -> Event {
    let data = match kind {
        Kind::Wheel => Data::Wheel {
            mouse: Pointer::default(),
            delta: [0., -36., 0.],
            mode: DeltaMode::Pixel,
        },
        Kind::Click | Kind::Pointermove => Data::Pointer(Pointer::default()),
        _ => unreachable!(),
    };
    Event::new(kind, data, true, true).unwrap()
}

// Pointer release can resolve to a different child than the press.
fn common_targets() {
    println!("depth,relation,batch,p50_ns,p95_ns,p99_ns");
    for depth in [1, 8, 32, 64] {
        let router = Router::default();
        let root = router.mount(None).unwrap();
        let mut parent = root;
        for _ in 1..depth {
            parent = router.mount(Some(parent)).unwrap();
        }
        let press = router.mount(Some(parent)).unwrap();
        let sibling = router.mount(Some(parent)).unwrap();
        for (relation, release, expected) in [
            ("same", press, press),
            ("sibling", sibling, parent),
            ("ancestor", root, root),
        ] {
            let mut samples = [0; 200];
            let batch = 2000;
            for sample in &mut samples {
                let start = Instant::now();
                for _ in 0..batch {
                    let found =
                        black_box(&router).common_target(black_box(press), black_box(release));
                    assert_eq!(found, Some(expected));
                }
                *sample = start.elapsed().as_nanos() / batch;
            }
            samples.sort_unstable();
            println!(
                "{depth},{relation},{batch},{},{},{}",
                samples[99], samples[189], samples[197]
            );
        }
    }
}

fn main() {
    if std::env::args().any(|arg| arg == "--common-target") {
        return common_targets();
    }
    // Include the shared fields and logical path emitted for each script
    // listener. No VM, transport or renderer is involved.
    let script_path = std::env::args().any(|arg| arg == "--script-path");
    let nested = std::env::args().any(|arg| arg == "--nested");
    let detached = std::env::args().any(|arg| arg == "--detached");
    let checkbox = std::env::args().any(|arg| arg == "--checkbox");
    let kind = match std::env::args()
        .find_map(|arg| arg.strip_prefix("--kind=").map(str::to_owned))
        .as_deref()
    {
        Some("wheel") => Kind::Wheel,
        Some("pointermove") => Kind::Pointermove,
        None | Some("click") => Kind::Click,
        Some(name) => panic!("Unsupported benchmark event {name}"),
    };
    assert!(!checkbox || (kind == Kind::Click && !nested && !script_path));
    eprintln!(
        "Rust Router {kind:?} detached={detached} script_path={script_path} nested={nested} checkbox={checkbox}"
    );
    println!("depth,listeners,batch,p50_ns,p95_ns,p99_ns");
    for depth in [1, 8, 32] {
        for density in [0, 1, 2] {
            let tree = Router::default();
            let mut parent = None;
            let count = Rc::new(Cell::new(0usize));
            let mut listeners = 0;
            for level in 0..depth {
                let el = tree.mount(parent).unwrap();
                if detached && level == 0 {
                    tree.detach_branch(el, &Default::default());
                }
                if script_path {
                    tree.set_id(el, Some(&format!("node-{level}"))).unwrap();
                    tree.set_instance(el, u64::MAX - level as u64).unwrap();
                }
                for i in 0..density {
                    let counter = count.clone();
                    let reenter = nested && level + 1 == depth && i == 0;
                    let inside = Cell::new(false);
                    tree.listen(
                        el,
                        kind,
                        Options {
                            capture: i == 1,
                            ..Default::default()
                        },
                        move |router, ctx| {
                            if script_path {
                                let mut args = Vec::with_capacity(11);
                                router.project_script_listener(ctx, &mut args, true);
                                black_box(args);
                            }
                            black_box(ctx.current_target);
                            counter.set(counter.get() + 1);
                            if reenter && !inside.replace(true) {
                                // Same target, fresh event, exactly one nested dispatch.
                                black_box(router.dispatch(el, &sample(kind)).unwrap());
                                inside.set(false);
                            }
                        },
                    )
                    .unwrap();
                    listeners += 1;
                }
                parent = Some(el);
            }
            let target = parent.unwrap();
            if checkbox {
                tree.set_checkbox(
                    target,
                    CheckboxState {
                        checked: false,
                        indeterminate: false,
                    },
                )
                .unwrap();
            }
            let batch = 256;
            let mut samples = Vec::with_capacity(200);
            for round in 0..220 {
                let start = Instant::now();
                for _ in 0..batch {
                    let event = sample(kind);
                    black_box(
                        if checkbox {
                            tree.click(target, &event)
                        } else {
                            tree.dispatch(target, &event)
                        }
                        .unwrap(),
                    );
                }
                if round >= 20 {
                    samples.push(start.elapsed().as_nanos() / batch as u128);
                }
            }
            assert_eq!(
                count.get(),
                listeners * 220 * batch * if nested { 2 } else { 1 }
            );
            if checkbox {
                assert!(!tree.checkbox(target).unwrap().checked);
            }
            samples.sort_unstable();
            println!(
                "{depth},{listeners},{batch},{},{},{}",
                samples[99], samples[189], samples[197]
            );
        }
    }
}
