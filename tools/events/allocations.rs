//! Count complete batches so rare allocations cannot disappear through rounding.
#![forbid(unsafe_code)]
use ruvue_runtime::events::*;
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};
use std::{alloc::System, cell::Cell, rc::Rc};

#[global_allocator]
static ALLOC: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

fn main() {
    println!("depth,mode,clicks,allocations,reallocations,bytes");
    for depth in [1, 32, 33, 96] {
        for mode in [
            "none",
            "click",
            "cancel",
            "notify",
            "radio-switch",
            "radio-cancel",
            "radio-repeat",
        ] {
            let radio = mode.starts_with("radio-");
            let cancel = matches!(mode, "cancel" | "radio-cancel");
            if radio && depth == 1 {
                continue;
            }
            let tree = Router::default();
            let root = tree.mount(None).unwrap();
            let mut at = root;
            let mut parent = root;
            for _ in 1..depth {
                parent = at;
                at = tree.mount(Some(at)).unwrap();
            }
            tree.set_checkbox(
                at,
                CheckboxState {
                    checked: false,
                    indeterminate: false,
                },
            )
            .unwrap();
            let peer = if radio {
                let peer = tree.mount(Some(parent)).unwrap();
                let group: Rc<str> = Rc::from("pick");
                tree.set_radio(at, group.clone(), false).unwrap();
                tree.set_radio(peer, group, true).unwrap();
                peer
            } else {
                at
            };
            let counts = Rc::new(Cell::new([0usize; 3]));
            let n = match mode {
                "none" => 0,
                "click" => 1,
                _ => 3,
            };
            for (i, kind) in [Kind::Click, Kind::Input, Kind::Change]
                .into_iter()
                .take(n)
                .enumerate()
            {
                let counts = counts.clone();
                tree.listen(root, kind, Options::default(), move |_, ctx| {
                    let mut seen = counts.get();
                    seen[i] += 1;
                    counts.set(seen);
                    if cancel && i == 0 {
                        ctx.prevent_default();
                    }
                })
                .unwrap();
            }
            let click = |at| {
                let event =
                    Event::new(Kind::Click, Data::Pointer(Pointer::default()), true, true).unwrap();
                assert_eq!(tree.click(at, &event).unwrap().default_prevented, cancel);
            };
            click(at);
            if radio {
                assert_eq!(tree.radio_checked(at), Some(!cancel));
                assert_eq!(tree.radio_checked(peer), Some(cancel));
            } else {
                assert_eq!(tree.checkbox(at).unwrap().checked, !cancel);
            }
            counts.set([0; 3]);
            let region = Region::new(ALLOC);
            for i in 0..1000 {
                click(if mode == "radio-switch" && i % 2 == 0 {
                    peer
                } else {
                    at
                });
            }
            let stats = region.change();
            if radio {
                // An even number of switches returns to the post-warm-up selection.
                assert_eq!(tree.radio_checked(at), Some(!cancel));
                assert_eq!(tree.radio_checked(peer), Some(cancel));
            }
            let notifications = if matches!(mode, "notify" | "radio-switch") {
                1000
            } else {
                0
            };
            assert_eq!(
                counts.get(),
                [if n == 0 { 0 } else { 1000 }, notifications, notifications]
            );
            println!(
                "{depth},{mode},1000,{},{},{}",
                stats.allocations, stats.reallocations, stats.bytes_allocated
            );
        }
    }
}
