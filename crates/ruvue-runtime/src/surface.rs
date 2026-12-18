//! A deferred native presentation source. No window is needed during setup.

use std::sync::{Arc, Mutex, Weak};
mod bitmap;
#[cfg(feature = "texture")]
pub mod texture;
use bitmap::Mailbox;
pub use bitmap::{BitmapFrame, BitmapReader, BitmapWriter};

type Callback = Box<dyn FnMut(Option<SurfaceTarget>) + Send>;

enum Source {
    Window(Mutex<Callback>),
    Bitmap(Arc<Mailbox>),
    #[cfg(feature = "texture")]
    Texture(Arc<texture::Endpoint>),
}

/// Bind one source per live element. Some attaches, None releases the target.
pub struct SurfaceSource {
    source: Source,
    intrinsic: Option<[f32; 2]>,
}
impl SurfaceSource {
    #[doc(hidden)]
    pub fn is_texture(&self) -> bool {
        #[cfg(feature = "texture")]
        {
            matches!(self.source, Source::Texture(_))
        }
        #[cfg(not(feature = "texture"))]
        {
            false
        }
    }
    pub fn window(callback: impl FnMut(Option<SurfaceTarget>) + Send + 'static) -> Self {
        Self {
            source: Source::Window(Mutex::new(Box::new(callback))),
            intrinsic: None,
        }
    }
    pub fn with_intrinsic_size(mut self, width: u32, height: u32) -> Self {
        self.intrinsic = Some([width as f32, height as f32]);
        self
    }
    #[doc(hidden)]
    pub fn intrinsic(&self) -> Option<[f32; 2]> {
        self.intrinsic
    }
    #[doc(hidden)]
    pub fn dispatch(&self, target: Option<SurfaceTarget>) {
        let Source::Window(callback) = &self.source else {
            return;
        };
        let mut callback = callback.lock().unwrap_or_else(|e| e.into_inner());
        callback(target);
    }
}

/// Logical geometry in host coordinates, all boxes use x, y, width, height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceLayout {
    pub content: [f32; 4],
    pub fitted: [f32; 4],
    pub clip: [f32; 4],
    pub scale: f32,
    pub visible: bool,
    pub intrinsic: [f32; 2],
    pub pixels: [i32; 4],
    pub local_clip: [i32; 4],
}

/// The runtime owns the window. A clone does not extend its native lifetime.
#[derive(Clone)]
pub struct SurfaceTarget(Arc<dyn Presentation>);
impl SurfaceTarget {
    #[doc(hidden)]
    pub fn new(target: impl Presentation + 'static) -> Self {
        Self(Arc::new(target))
    }
    pub fn hwnd(&self) -> isize {
        self.0.hwnd()
    }
    pub fn parent_hwnd(&self) -> isize {
        self.0.parent_hwnd()
    }
    pub fn layout(&self) -> SurfaceLayout {
        self.0.layout()
    }
    pub fn is_alive(&self) -> bool {
        self.0.is_alive()
    }
    pub fn host_to_source(&self, point: [f32; 2]) -> Option<[f32; 2]> {
        self.0.host_to_source(point)
    }
    pub fn source_to_host(&self, point: [f32; 2]) -> Option<[f32; 2]> {
        self.0.source_to_host(point)
    }
}

#[doc(hidden)]
pub trait Presentation: Send + Sync {
    fn hwnd(&self) -> isize;
    fn parent_hwnd(&self) -> isize;
    fn layout(&self) -> SurfaceLayout;
    fn is_alive(&self) -> bool;
    fn host_to_source(&self, point: [f32; 2]) -> Option<[f32; 2]>;
    fn source_to_host(&self, point: [f32; 2]) -> Option<[f32; 2]>;
}
