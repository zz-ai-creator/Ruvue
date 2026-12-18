use ruvue::{
    Handle,
    surface::{BitmapWriter, SurfaceSource},
};
use std::sync::Mutex;

pub struct Feed {
    writer: Mutex<Option<BitmapWriter>>,
}

#[ruvue::export]
pub fn make() -> Handle<Feed> {
    Handle::new(Feed {
        writer: Mutex::new(None),
    })
}

#[ruvue::export]
pub fn preview(feed: Handle<Feed>) -> Result<SurfaceSource, String> {
    let (source, writer) = SurfaceSource::bitmap();
    writer.submit(64, 36, [16, 128, 192, 255].repeat(64 * 36))?;
    *feed.writer.lock().unwrap() = Some(writer);
    Ok(source)
}

#[ruvue::export]
pub fn publish(feed: Handle<Feed>) -> Result<(), String> {
    let writer = feed
        .writer
        .lock()
        .unwrap()
        .clone()
        .ok_or("Missing preview")?;
    writer.submit(32, 32, [255, 0, 0, 128].repeat(32 * 32))
}
