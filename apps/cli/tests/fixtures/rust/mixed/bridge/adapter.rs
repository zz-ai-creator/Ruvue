use ruvue::{Context, Handle};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering::SeqCst};
use std::time::{Duration, Instant};

static DROPS: AtomicI32 = AtomicI32::new(0);
static CLOSED: AtomicBool = AtomicBool::new(false);
pub struct Counter(AtomicI32);
impl Drop for Counter {
    fn drop(&mut self) { DROPS.fetch_add(1, SeqCst); }
}
#[ruvue::export]
pub fn counter() -> Handle<Counter> { Handle::new(Counter(AtomicI32::new(0))) }
#[ruvue::export]
pub fn drops() -> i32 { DROPS.load(SeqCst) }
#[ruvue::export]
pub async fn increment(ctx: Context, item: Handle<Counter>) -> Result<i32, String> {
    ctx.emit("tick", 1)?;
    Ok(item.0.fetch_add(1, SeqCst) + 1)
}
#[ruvue::export]
pub async fn fail() -> Result<i32, String> { Err("denied".into()) }
#[ruvue::export]
pub fn release() { CLOSED.store(true, SeqCst); }
#[ruvue::export]
pub async fn deferred() -> Result<Handle<Counter>, String> {
    let deadline = Instant::now() + Duration::from_secs(2);
    while !CLOSED.load(SeqCst) {
        if Instant::now() > deadline { return Err("Unmount not observed".into()); }
        std::thread::sleep(Duration::from_millis(1));
    }
    Ok(counter())
}
