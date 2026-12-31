//! Offline experiment for a closed, read-only Counter with no tasks, listeners or drafts.
use ruvue_runtime::{
    self, Behavior, Kind, Policy, Value, Worker,
    native_view::NativeView,
    probe,
    view::{Expr, Scalar},
};
use serde_json::json;
use std::{
    io::Write,
    sync::atomic::Ordering::Relaxed,
    time::{Duration, Instant},
};
#[allow(dead_code)]
mod generated {
    use super::ruvue_runtime;
    include!("bindings.rs");
    pub(super) fn inputs() -> (
        ruvue_runtime::view::Plan,
        &'static [ruvue_runtime::native_view::Factory],
    ) {
        (binding_plan().clone(), FACTORIES)
    }
}
const WAIT: Duration = Duration::from_secs(5);
fn ready() {
    println!("ready");
    std::io::stdout().flush().unwrap();
    let mut s = String::new();
    assert!(std::io::stdin().read_line(&mut s).unwrap() > 0);
}
fn report(mut times: Vec<u128>, passes: usize, digest: u64) {
    times.sort_unstable();
    let q = |p: usize| times[(times.len() * p).div_ceil(100) - 1];
    let copies = probe::COUNTERS.each_ref().map(|a| a.load(Relaxed));
    println!(
        "{}",
        json!({"samples":times.len(),"ns":[q(50),q(95),q(99)],"copies":copies,"passes":passes,"digest":digest,
        "over60":times.iter().filter(|t|**t*60>1_000_000_000).count(),"over120":times.iter().filter(|t|**t*120>1_000_000_000).count()})
    );
    ready();
}
fn dispatch(mode: &str, n: usize, count: bool, kind: &str) {
    let dense = kind == "dense";
    let (mut plan, factories) = generated::inputs();
    assert_eq!(plan.slots.len(), 2);
    for i in 2..n {
        let mut slot = plan.slots[0].clone();
        assert!(slot.write.is_none() && slot.each.is_none() && slot.guard.is_none());
        if kind == "periodic" {
            use ruvue_runtime::view::Op;
            let rem = Expr::Binary(
                Op::Rem,
                Box::new(Expr::Read(1)),
                Box::new(Expr::Const(Scalar::Int(10))),
            );
            let cond = Expr::Binary(Op::Eq, Box::new(rem), Box::new(Expr::Const(Scalar::Int(0))));
            slot.expr = Expr::Choose(
                Box::new(cond),
                Box::new(Expr::Const(Scalar::String("tick".into()))),
                Box::new(Expr::Const(Scalar::String("wait".into()))),
            );
        } else if !dense {
            slot.expr = Expr::Const(Scalar::String(format!("stable-{i:08}-{}", "a".repeat(112))));
        }
        plan.slots.push(slot);
    }
    assert_eq!(plan.sites.len(), 1);
    assert!(plan.slots.iter().all(|s| s.site == 0
        && s.ty == ruvue_runtime::view::Type::String
        && s.mount.is_none()
        && s.each.is_none()
        && s.guard.is_none()
        && s.write.is_none()));
    let initial = vec![Value::String(String::new()); n];
    let mut ui = initial.clone();
    let mut worker = None;
    let mut local = None;
    let mut update = |i: usize, v: Value| {
        ui[i] = v;
    };
    probe::DELTA.store(mode.ends_with("delta"), Relaxed);
    if mode.starts_with("worker") {
        let mut w = Worker::mount(
            move |inputs| {
                NativeView::mount_window_worker(
                    &plan,
                    factories,
                    false,
                    Default::default(),
                    inputs,
                    false,
                )
            },
            &vec![Kind::String; n],
            initial,
            || {},
        )
        .unwrap();
        for (i, _, v) in w.checkpoint(WAIT).unwrap() {
            update(i, v);
        }
        worker = Some(w);
    } else {
        let (view, patch) = NativeView::mount_host(&plan, factories, false).unwrap();
        drop(plan);
        drop(initial);
        for (i, v) in patch.entries {
            update(i, v);
        }
        local = Some(view);
    }
    let expected = if kind == "sparse" {
        (2..n)
            .map(|i| Value::String(format!("stable-{i:08}-{}", "a".repeat(112))))
            .collect::<Vec<_>>()
    } else {
        vec![]
    };
    let samples = if n <= 100 {
        1000
    } else if n <= 1000 {
        300
    } else {
        50
    };
    let mut times = Vec::with_capacity(samples);
    for step in 1..=samples + 20 {
        if step == 21 {
            ready();
            probe::COUNT.store(count, Relaxed);
        }
        let start = Instant::now();
        let args = vec![
            Value::String("rvOnScalar0".into()),
            Value::String(String::new()),
        ];
        if let Some(w) = worker.as_mut() {
            w.push("__rvStandard", args, Policy::Ordered).unwrap();
            w.submit().unwrap();
            for (i, _, v) in w.checkpoint(WAIT).unwrap() {
                ui[i] = v;
            }
            assert!(!w.pending_commit());
        } else {
            let view = local.as_mut().unwrap();
            view.action("__rvStandard", &args).unwrap();
            for (i, v) in view.settle().unwrap().entries {
                ui[i] = v;
            }
            assert!(!view.pending_commit());
        }
        let elapsed = start.elapsed().as_nanos();
        if step > 20 {
            times.push(elapsed);
        }
        if kind == "periodic" {
            let v = Value::String(if step % 10 == 0 { "tick" } else { "wait" }.into());
            assert!(ui[2..].iter().all(|item| item == &v));
        } else if dense {
            assert!(ui[2..].iter().all(|v| v == &ui[0]));
        } else {
            assert_eq!(&ui[2..], &expected);
        }
        assert_eq!(ui[0], Value::String(format!("Count {step}")));
        assert_eq!(ui[1], Value::String(format!("Double {}", step * 2)));
    }
    report(times, 0, 0);
    if let Some(w) = worker.as_mut() {
        w.shutdown(WAIT).unwrap();
    }
    if let Some(v) = local.as_mut() {
        v.close_component().unwrap();
    }
}
fn layout(mode: &str, n: usize) {
    use ruvis::ui::{taffy::prelude::*, *};
    let mut scene = Scene::new(160, 100, 1.).unwrap();
    scene.set_render_timing(true);
    let mut images = [Vec::new(), Vec::new()];
    let style = |w, h| Style {
        size: Size {
            width: length(w),
            height: length(h),
        },
        ..Default::default()
    };
    let list = scene
        .append(scene.root(), style(160., 100.), Visual::Empty)
        .unwrap();
    let rows: Vec<_> = (0..n as u64).map(|i| (i, 24.)).collect();
    scene
        .keyed_list(list, &rows, move |s, h, k| {
            s.append(
                h,
                style(90., 12.),
                Visual::Panel(Ink::Rgb(0xff0000 + k as u32 * 73), 0.),
            )?;
            Ok(())
        })
        .unwrap();
    scene.render().unwrap();
    let mut times = Vec::new();
    let mut digest = 0u64;
    let mut passes = 0;
    for frame in 0..220 {
        if frame == 20 {
            ready();
        }
        let height = if frame % 2 == 0 { 28. } else { 24. };
        let changes = [0, 1, 2, 3].map(|key| RowPatch::Resize { key, height });
        let start = Instant::now();
        let mut layouts = 0;
        if mode == "batch" {
            scene.patch_keyed(list, &changes).unwrap();
        } else {
            for (idx, change) in changes.iter().enumerate() {
                scene
                    .patch_keyed(list, std::slice::from_ref(change))
                    .unwrap();
                if mode == "split" && idx < 3 {
                    layouts += scene.render().unwrap().layout_passes;
                }
            }
        }
        layouts += scene.render().unwrap().layout_passes;
        if frame >= 20 {
            times.push(start.elapsed().as_nanos());
            passes += layouts;
        }
        let range = scene.scroll_range(list).unwrap();
        assert_eq!(
            range.1,
            (n as f64) * 24. + 4. * (height as f64 - 24.) - 100.
        );
        assert_eq!(scene.pixels().len(), 16000);
        if frame < 2 {
            images[frame] = scene.pixels().to_vec();
        }
        assert_eq!(images[frame % 2], scene.pixels());
        for &p in scene.pixels() {
            digest = digest.wrapping_mul(16777619) ^ p as u64;
        }
    }
    assert_ne!(images[0], images[1]);
    std::fs::write(
        format!("{mode}.rgba"),
        images
            .into_iter()
            .flatten()
            .flat_map(u32::to_le_bytes)
            .collect::<Vec<_>>(),
    )
    .unwrap();
    report(times, passes, digest);
}
fn main() {
    let a: Vec<_> = std::env::args().collect();
    let n = a[2].parse().unwrap();
    match a[1].as_str() {
        "split" | "frame" | "batch" => layout(&a[1], n),
        "worker" | "direct" | "worker-delta" | "direct-delta" => {
            dispatch(&a[1], n, a[3] == "count", &a[4])
        }
        _ => panic!("unknown variant"),
    }
}
