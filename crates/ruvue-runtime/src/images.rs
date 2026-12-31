#[doc(hidden)]
pub use ruvue_web::resource::{Resource, asset_name, css_url, resolve_resource};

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

use crate::resources::Cancellation;
use std::sync::atomic::AtomicBool;

pub fn set_image_loader(loader: impl ImageLoader) -> Result<(), &'static str> {
    crate::resources::register_image_loader(loader)
}

#[doc(hidden)]
pub fn external_image(
    source: &str,
    cancelled: &Cancellation,
) -> Result<std::borrow::Cow<'static, [u8]>, String> {
    crate::resources::read_external(crate::resources::ResourceKind::Image, source, cancelled)
        .map(std::borrow::Cow::Owned)
}
