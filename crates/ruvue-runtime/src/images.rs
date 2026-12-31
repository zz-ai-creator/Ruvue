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

/// Register once before starting the application. Overrides all built-in URL handling, including errors.
pub fn set_image_loader(loader: impl ImageLoader) -> Result<(), &'static str> {
    IMAGE_LOADER
        .set(Box::new(loader))
        .map_err(|_| "Image loader already registered")
}

use std::sync::atomic::{AtomicBool, Ordering};
/// One signal per image job. Register before checking to avoid losing a concurrent cancellation.
#[derive(Default)]
pub struct ImageCancellation {
    flag: AtomicBool,
    waiter: std::sync::Mutex<Option<std::task::Waker>>,
}
impl ImageCancellation {
    pub fn cancel(&self) {
        self.flag.store(true, Ordering::Release);
        let wake = self.waiter.lock().unwrap().take();
        if let Some(w) = wake {
            w.wake()
        }
    }
    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::Acquire)
    }
}
#[cfg(feature = "network-images")]
mod network;

#[doc(hidden)]
pub fn external_image(source: &str) -> Result<std::borrow::Cow<'static, [u8]>, String> {
    IMAGE_LOADER
        .get()
        .ok_or("No external image loader")?
        .load(source)
        .map(std::borrow::Cow::Owned)
}

/// Image-worker state. Only successfully decoded responses are eligible for reuse.
#[doc(hidden)]
#[derive(Default)]
pub struct Transport {
    #[cfg(feature = "network-images")]
    network: Option<network::Network>,
}
impl Transport {
    pub fn decode<T>(
        &mut self,
        source: &str,
        cancelled: &ImageCancellation,
        decode: impl FnOnce(&[u8]) -> Option<T>,
    ) -> Result<T, String> {
        if cancelled.is_cancelled() {
            return Err("Cancelled".into());
        }
        if let Some(custom) = IMAGE_LOADER.get() {
            let bytes = custom
                .load_cancellable(source, &cancelled.flag)
                .map_err(|_| "Custom image loader failed")?;
            if bytes.len() > 32 * 1024 * 1024 {
                return Err("Image too large".into());
            }
            if cancelled.is_cancelled() {
                return Err("Cancelled".into());
            }
            return decode(&bytes).ok_or_else(|| "Invalid image".into());
        }
        let scheme = source.split_once("://").map(|s| s.0).unwrap_or("");
        if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
            return Err("Unsupported image scheme".into());
        }
        #[cfg(feature = "network-images")]
        {
            if self.network.is_none() {
                self.network = Some(network::Network::new()?);
            }
            self.network
                .as_mut()
                .unwrap()
                .decode(source, cancelled, decode)
        }
        #[cfg(not(feature = "network-images"))]
        Err("Network images disabled".into())
    }
}
