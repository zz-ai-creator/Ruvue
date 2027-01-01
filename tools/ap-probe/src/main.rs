use ruvis::{
    desktop::{CloseDecision, DesktopEvent, Wake, WindowSpec, run_windows_with_events},
    ui::{Change, Ink, Scene, Visual},
};
use ruvue_runtime::{Behavior, Kind, Patch, Policy, Result, Value, Worker};
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};
use std::{
    alloc::System,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering::SeqCst},
        mpsc::{Receiver, sync_channel},
    },
    time::{Duration, Instant},
};
#[global_allocator]
static HEAP: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;
const WAIT: Duration = Duration::from_secs(3);
type Signal = Arc<AtomicUsize>;
enum Msg {
    Load(usize, Arc<[u8]>),
}
struct View {
    signal: Signal,
    rx: Receiver<Msg>,
    state: usize,
}
impl Behavior for View {
    fn action(&mut self, name: &str, _: &[Value]) -> Result<()> {
        self.state = match name {
            "refresh" => self.signal.load(SeqCst),
            "local" => self.state + 1,
            "message" => {
                let Msg::Load(origin, data) = self.rx.try_recv().unwrap();
                assert_eq!(data.as_ptr() as usize, origin);
                data.len()
            }
            _ => unreachable!(),
        };
        Ok(())
    }
    fn settle(&mut self) -> Result<Patch> {
        Ok(Patch {
            entries: vec![(0, Value::Number(self.state as f64))],
            ..Default::default()
        })
    }
}
fn mount(signal: Signal, rx: Receiver<Msg>) -> Worker {
    let mut w = Worker::mount(
        move |_| {
            Ok((
                View {
                    signal,
                    rx,
                    state: 0,
                },
                Patch::default(),
            ))
        },
        &[Kind::Int],
        vec![Value::Number(0.)],
        || {},
    )
    .unwrap();
    w.checkpoint(WAIT).unwrap();
    w
}
fn refresh(w: &mut Worker, name: &str, value: usize) -> usize {
    let id = w.instance();
    w.push_to(&id, name, vec![], Policy::Ordered).unwrap();
    w.submit().unwrap();
    let p = w.checkpoint(WAIT).unwrap();
    assert!(
        matches!(p.as_slice(),[(0,_,Value::Number(n))] if *n==value as f64),
        "{p:?}"
    );
    let Value::Number(n) = p[0].2 else {
        unreachable!()
    };
    n as usize
}
fn bench() {
    for mode in ["local", "refresh", "message"] {
        let signal = Signal::default();
        let (tx, rx) = sync_channel(1);
        let mut w = mount(signal.clone(), rx);
        let tiny = small();
        let data: Arc<[u8]> = vec![1; 1024 * 1024].into();
        let mut times = [0; 500];
        let r = Region::new(HEAP);
        for (i, t) in times.iter_mut().enumerate() {
            let now = Instant::now();
            if mode == "message" {
                let payload = if i % 2 == 0 {
                    data.clone()
                } else {
                    tiny.clone()
                };
                let len = payload.len();

                tx.try_send(Msg::Load(payload.as_ptr() as usize, payload))
                    .unwrap();
                refresh(&mut w, mode, len);
            } else {
                if mode == "refresh" {
                    signal.store(i + 1, SeqCst)
                }
                refresh(&mut w, mode, i + 1);
            }
            *t = now.elapsed().as_nanos();
        }
        let stats = r.change();
        times.sort();
        println!(
            "{mode} n=500 median_ns={} p95_ns={} alloc_bytes={} alloc_count={}",
            times[249], times[474], stats.bytes_allocated, stats.allocations
        );
        let old = w.instance();
        w.shutdown(WAIT).unwrap();
        assert!(old.is_closed());
        let mut replacement = mount(signal, sync_channel(1).1);
        assert!(
            replacement
                .push_to(&old, "local", vec![], Policy::Ordered)
                .is_err()
        );
        replacement.shutdown(WAIT).unwrap();
    }
}
fn small() -> Arc<[u8]> {
    Arc::from([1u8; 8])
}
// Parse the existing SFC envelope as a fragment, never emit a wrapper element.
// This probe projects text only, it does not implement CSS or a DOM.
fn fragment(source: &str) -> (usize, String) {
    let doc = roxmltree::Document::parse(source).unwrap();
    let template = doc.root_element();
    assert_eq!(template.tag_name().name(), "template");
    let roots = template
        .children()
        .filter(|n| n.is_element() || n.is_text() && !n.text().unwrap().trim().is_empty())
        .count();
    let text = template
        .descendants()
        .filter(|n| n.is_text())
        .filter_map(|n| n.text())
        .collect::<String>();
    (roots, text)
}
fn selective() {
    let shared = Signal::default();
    let mut workers: Vec<_> = (0..10)
        .map(|_| mount(shared.clone(), sync_channel(1).1))
        .collect();
    let (tx, rx) = sync_channel(10);
    let subscriptions = [1usize, 7].map(|i| {
        (
            i,
            workers[i].instance(),
            std::sync::atomic::AtomicBool::new(false),
        )
    });
    let now = Instant::now();
    let publish = |value| {
        shared.store(value, SeqCst);
        for (i, id, dirty) in &subscriptions {
            if !id.is_closed() && !dirty.swap(true, SeqCst) {
                tx.try_send(*i).unwrap();
            }
        }
    };
    for value in 1..=1000 {
        publish(value)
    }
    let mut hits = [0usize; 10];
    for i in rx.try_iter() {
        subscriptions
            .iter()
            .find(|s| s.0 == i)
            .unwrap()
            .2
            .store(false, SeqCst);
        hits[i] += 1;
        refresh(&mut workers[i], "refresh", 1000);
    }
    assert_eq!(hits, [0, 1, 0, 0, 0, 0, 0, 1, 0, 0]);
    println!(
        "1000 writes 10 workers dispatch={hits:?} us={}",
        now.elapsed().as_micros()
    );
    workers[1].shutdown(WAIT).unwrap();
    publish(1001);
    assert_eq!(rx.try_iter().collect::<Vec<_>>(), [7]);
    refresh(&mut workers[7], "refresh", 1001);
    for w in workers.iter_mut().filter(|w| !w.instance().is_closed()) {
        w.shutdown(WAIT).unwrap();
    }
}
fn main() {
    selective();
    assert_eq!(fragment("<template/>").0, 0);
    assert_eq!(fragment("<template>Text</template>").0, 1);
    assert_eq!(fragment("<template><Settings/></template>").0, 1);
    let views = [
        fragment(include_str!("../Editor.rv")),
        fragment(include_str!("../Preview.rv")),
    ];
    assert_eq!((views[0].0, views[1].0), (2, 1));
    bench();
    let start = Instant::now();
    let shared = Signal::default();
    let wakes = Arc::new(Mutex::new(Vec::<Wake>::new()));
    let finished = Signal::default();
    let closed = Signal::default();
    let received = Signal::default();
    let (tx, rx) = sync_channel(1);
    let mut inbox = Some(rx);
    let mut outbox = Some(tx);
    let mut windows = Vec::new();
    for i in 0..2 {
        let scene = Scene::new(280 + i * 40, 140, 1.).unwrap();
        let h = scene.root();
        let mut worker = mount(
            shared.clone(),
            if i == 0 {
                sync_channel(1).1
            } else {
                inbox.take().unwrap()
            },
        );
        let mut phase = 0;
        let progress = Signal::default();
        let visible = progress.clone();
        let value = shared.clone();
        let ready = wakes.clone();
        let done = finished.clone();
        let sender = if i == 0 { outbox.take() } else { None };
        let seen = received.clone();
        let mut spec = WindowSpec::new(if i == 0 { "AP Editor" } else { "AP Preview" }, scene);
        spec.presented = Box::new(move |_, _, wake| {
            assert_eq!(wake.window_index(), Some(i as usize));
            if phase == 0 {
                phase = 1;
                let mut list = ready.lock().unwrap();
                list.push(wake.clone());
                if list.len() == 2 {
                    println!("both_presented_us={}", start.elapsed().as_micros());
                    value.store(7, SeqCst);
                    for target in list.iter() {
                        assert!(target.request_redraw());
                    }
                }
            } else if phase == 1 && visible.load(SeqCst) == 2 {
                phase = 3;
                if done.fetch_add(1, SeqCst) == 1 {
                    assert!(
                        ready
                            .lock()
                            .unwrap()
                            .iter()
                            .find(|w| w.window_index() == Some(0))
                            .unwrap()
                            .request_redraw()
                    );
                }
            } else if phase == 3 && i == 0 && done.load(SeqCst) == 2 {
                let payload = small();
                sender
                    .as_ref()
                    .unwrap()
                    .try_send(Msg::Load(payload.as_ptr() as usize, payload))
                    .unwrap();
                done.store(3, SeqCst);
                assert!(
                    ready
                        .lock()
                        .unwrap()
                        .iter()
                        .find(|w| w.window_index() == Some(1))
                        .unwrap()
                        .request_redraw()
                );
                phase = 5;
            } else if phase == 3 && visible.load(SeqCst) == 4 {
                phase = 5;
                seen.store(1, SeqCst);
                for w in ready.lock().unwrap().iter() {
                    assert!(w.close());
                }
            }
        });
        let value = shared.clone();
        let done = finished.clone();
        let template = views[i as usize].1.clone();
        let mut projected = false;
        let mut messaged = false;
        spec.before_render = Box::new(move |scene| {
            if !projected && value.load(SeqCst) == 7 {
                let output = refresh(&mut worker, "refresh", 7);
                projected = true;
                progress.store(2, SeqCst);
                let visual = Visual::Text(
                    template.replace("{{value}}", &output.to_string()),
                    22.,
                    400,
                    Ink::Rgb(0x227755),
                );
                scene.apply(vec![Change::Visual(h, visual)]).unwrap();
            } else if i == 1 && done.load(SeqCst) == 3 && !messaged {
                let output = refresh(&mut worker, "message", 8);
                messaged = true;
                progress.store(4, SeqCst);
                scene
                    .apply(vec![Change::Visual(
                        h,
                        Visual::Text(format!("Message {output}"), 22., 400, Ink::Rgb(0x336699)),
                    )])
                    .unwrap();
            }
        });
        windows.push(spec);
    }
    let count = closed.clone();
    run_windows_with_events(windows, move |_, e| {
        if matches!(e, DesktopEvent::Closed) {
            count.fetch_add(1, SeqCst);
        }
        CloseDecision::Allow
    })
    .unwrap();
    assert_eq!(finished.load(SeqCst), 3);
    assert_eq!(received.load(SeqCst), 1);
    assert_eq!(closed.load(SeqCst), 2);
    println!(
        "two views presented, editor->preview received, closed=2 total_us={}",
        start.elapsed().as_micros()
    );
}
