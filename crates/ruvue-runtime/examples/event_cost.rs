//! Isolated synchronous event cost. Run with cargo run --release -p ruvue-runtime --example event_cost.
use ruvue_runtime::events::*;
use std::{cell::Cell, hint::black_box, rc::Rc, time::Instant};

fn main() {
    println!("depth,listeners,batch,p50_ns,p95_ns,p99_ns");
    for depth in [1, 8, 32] {
        for density in [0, 1, 2] {
            let tree = Router::default();
            let mut parent = None;
            let count = Rc::new(Cell::new(0usize));
            let mut listeners = 0;
            for _ in 0..depth {
                let el = tree.mount(parent).unwrap();
                for i in 0..density {
                    let counter = count.clone();
                    tree.listen(
                        el,
                        Kind::Click,
                        Options {
                            capture: i == 1,
                            ..Default::default()
                        },
                        move |_, ctx| {
                            black_box(ctx.current_target);
                            counter.set(counter.get() + 1);
                        },
                    )
                    .unwrap();
                    listeners += 1;
                }
                parent = Some(el);
            }
            let target = parent.unwrap();
            let batch = 256;
            let mut samples = Vec::with_capacity(200);
            for round in 0..220 {
                let start = Instant::now();
                for _ in 0..batch {
                    let click =
                        Event::new(Kind::Click, Data::Pointer(Pointer::default()), true, true)
                            .unwrap();
                    black_box(tree.dispatch(target, &click).unwrap());
                }
                if round >= 20 {
                    samples.push(start.elapsed().as_nanos() / batch as u128);
                }
            }
            assert_eq!(count.get(), listeners * 220 * batch);
            samples.sort_unstable();
            println!(
                "{depth},{listeners},{batch},{},{},{}",
                samples[99], samples[189], samples[197]
            );
        }
    }
}
