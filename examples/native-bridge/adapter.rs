use ruvue::{Context, Handle, ruvis::desktop::WindowCommand};
use std::sync::atomic::{AtomicI32, Ordering};

#[ruvue::export]
pub fn counter() -> Handle<AtomicI32> {
    Handle::new(AtomicI32::new(0))
}

#[ruvue::export]
pub async fn increment(ctx: Context, counter: Handle<AtomicI32>) -> Result<i32, String> {
    let next = counter.fetch_add(1, Ordering::Relaxed) + 1;
    ctx.emit("count", next)?;
    Ok(next)
}

#[ruvue::export]
pub fn rename(ctx: &Context, title: String) -> Result<(), String> {
    if ctx.window()?.command(WindowCommand::Title(title)) {
        Ok(())
    } else {
        Err("Window event loop closed".into())
    }
}
