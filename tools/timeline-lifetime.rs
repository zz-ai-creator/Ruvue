// Injected only into the isolated test package, outside the shipped example.
use ruvue_runtime::graphics::Path;
use std::{
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicUsize, Ordering::SeqCst},
    },
    time::{Duration, Instant},
};

type Points = [[f32; 2]];
static PATHS: Mutex<Vec<Weak<Points>>> = Mutex::new(Vec::new());
static DROPPED: AtomicUsize = AtomicUsize::new(0);
static CANCELLED: AtomicUsize = AtomicUsize::new(0);
static APPLIED: AtomicUsize = AtomicUsize::new(0);

impl Drop for crate::project::Project {
    fn drop(&mut self) {
        DROPPED.fetch_add(1, SeqCst);
    }
}

pub fn track(path: Path) -> Path {
    let points: Arc<Points> = Arc::from(path.points());
    PATHS.lock().unwrap().push(Arc::downgrade(&points));
    Path::polygon(points, path.rgb()).unwrap()
}

pub fn background(cancel: impl Fn() -> bool) {
    let start = Instant::now();
    while !cancel() {
        if start.elapsed() > Duration::from_secs(3) {
            return;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    CANCELLED.fetch_add(1, SeqCst);
}

pub fn applied() {
    APPLIED.fetch_add(1, SeqCst);
}

// Run on a later input after the UI has committed removal of the old subtree.
pub fn verify(cycle: usize) {
    let start = Instant::now();
    while CANCELLED.load(SeqCst) < cycle {
        assert!(
            start.elapsed() < Duration::from_secs(1),
            "job not cancelled"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(CANCELLED.load(SeqCst), cycle);
    assert_eq!(APPLIED.load(SeqCst), 0);
    assert_eq!(DROPPED.load(SeqCst), cycle);
    let mut paths = PATHS.lock().unwrap();
    // init + seek, each containing 128 drawing bars and two canvas paths.
    assert_eq!(paths.len(), 260);
    assert!(paths.iter().all(|p| p.upgrade().is_none()), "retained path");
    paths.clear();
}
