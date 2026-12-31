#[doc(hidden)]
pub use ruvue_web::resource::{asset_name, external_image_url};

/// Application-supplied resource transport. Runs on the image worker.
/// The application owns scheme policy, size limits, timeouts and redirects.
pub trait ImageLoader: Send + Sync + 'static {
    fn load(&self, source: &str) -> Result<Vec<u8>, String>;

    /// Stop long operations when the last view releases this URL.
    /// To abort the shared request from the transport, store true with Release
    /// before returning. Live subscribers receive abort instead of load/error.
    /// Replaced and detached subscribers never receive a terminal event.
    fn load_cancellable(&self, source: &str, _cancelled: &AtomicBool) -> Result<Vec<u8>, String> {
        self.load(source)
    }
}

static IMAGE_LOADER: std::sync::OnceLock<Box<dyn ImageLoader>> = std::sync::OnceLock::new();

/// Register once before starting the application. Required for external resources.
pub fn set_image_loader(loader: impl ImageLoader) -> Result<(), &'static str> {
    IMAGE_LOADER
        .set(Box::new(loader))
        .map_err(|_| "Image loader already registered")
}

use std::sync::atomic::{AtomicBool, Ordering};
/// One signal per image job.
#[derive(Default)]
pub struct ImageCancellation {
    flag: AtomicBool,
}
impl ImageCancellation {
    pub fn cancel(&self) {
        self.flag.store(true, Ordering::Release);
    }
    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::Acquire)
    }
}

#[doc(hidden)]
pub fn external_image(
    source: &str,
    cancelled: &ImageCancellation,
) -> Result<std::borrow::Cow<'static, [u8]>, String> {
    load_external(source, cancelled).map(std::borrow::Cow::Owned)
}

fn load_external(source: &str, cancelled: &ImageCancellation) -> Result<Vec<u8>, String> {
    if cancelled.is_cancelled() {
        return Err("Cancelled".into());
    }
    let bytes = IMAGE_LOADER
        .get()
        .ok_or("Missing ImageLoader. Register ruvue::set_image_loader before run().")?
        .load_cancellable(source, &cancelled.flag)
        .map_err(|_| "Custom image loader failed")?;
    if cancelled.is_cancelled() {
        return Err("Cancelled".into());
    }
    if bytes.len() > 32 * 1024 * 1024 {
        return Err("Image too large".into());
    }
    Ok(bytes)
}

#[doc(hidden)]
pub fn decode_external<T>(
    source: &str,
    cancelled: &ImageCancellation,
    decode: impl FnOnce(&[u8]) -> Option<T>,
) -> Result<T, String> {
    decode(&load_external(source, cancelled)?).ok_or_else(|| "Invalid image".into())
}
