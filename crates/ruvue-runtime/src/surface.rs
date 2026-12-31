//! A deferred native presentation source. No window is needed during setup.

use std::sync::{Arc, Mutex, Weak};
mod bitmap;
use bitmap::Mailbox;
pub use bitmap::{BitmapReader, BitmapWriter};

type Callback = Box<dyn FnMut(Option<SurfaceTarget>) + Send>;

enum Source {
    Window(Mutex<Callback>),
    Bitmap(Arc<Mailbox>),
}

/// Bind one source per live element. Some attaches, None releases the target.
pub struct SurfaceSource {
    resource: Arc<SurfaceResource>,
    revision: std::sync::OnceLock<Arc<crate::graphics::Revision>>,
    intrinsic: Option<[f32; 2]>,
}
#[doc(hidden)]
pub struct SurfaceResource {
    source: Source,
}
impl std::ops::Deref for SurfaceSource {
    type Target = SurfaceResource;
    fn deref(&self) -> &Self::Target {
        &self.resource
    }
}
impl SurfaceSource {
    fn new(source: Source) -> Self {
        Self {
            resource: Arc::new(SurfaceResource { source }),
            intrinsic: None,
            revision: Default::default(),
        }
    }
    #[doc(hidden)]
    pub fn publish(&self, port: &crate::graphics::GraphicsPort) -> String {
        port.publish(self.revision.get_or_init(|| {
            crate::graphics::Revision::new(crate::graphics::Frame::Surface {
                resource: self.resource.clone(),
                intrinsic: self.intrinsic,
            })
        }))
    }
    pub fn window(callback: impl FnMut(Option<SurfaceTarget>) + Send + 'static) -> Self {
        Self::new(Source::Window(Mutex::new(Box::new(callback))))
    }
    pub fn with_intrinsic_size(mut self, width: u32, height: u32) -> Self {
        self.revision.take();
        self.intrinsic = Some([width as f32, height as f32]);
        self
    }
    #[doc(hidden)]
    pub fn intrinsic(&self) -> Option<[f32; 2]> {
        self.intrinsic
    }
}
impl SurfaceResource {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::{Frame, GraphicsPort};
    #[test]
    fn source_revisions_belong_to_the_publishing_host() {
        let port = GraphicsPort::default();
        let (first, writer) = SurfaceSource::bitmap();
        let token = first.publish(&port);
        assert_eq!(first.publish(&port), token);
        assert!(GraphicsPort::default().resolve(&token).is_none());
        let Some(Frame::Surface { resource, .. }) = port.resolve(&token) else {
            panic!()
        };
        let reader = resource.subscribe(|| {}).unwrap();
        assert!(resource.subscribe(|| {}).is_err());
        drop(reader);
        let next = resource.subscribe(|| {}).unwrap();
        let second =
            SurfaceSource::window(|target| assert!(target.is_none())).with_intrinsic_size(20, 10);
        let other = second.publish(&port);
        assert_ne!(token, other);
        let Some(Frame::Surface {
            resource: window,
            intrinsic,
        }) = port.resolve(&other)
        else {
            panic!()
        };
        assert_eq!(intrinsic, Some([20., 10.]));
        window.dispatch(None);
        assert!(!window.is_bitmap());
        let mounted = port.surface(token.parse().unwrap()).unwrap();
        drop(first);
        assert!(port.resolve(&token).is_some());
        drop(mounted);
        assert!(port.resolve(&token).is_none());
        assert!(writer.submit(1, 1, vec![0; 4]).is_ok());
        drop(next);
        drop(resource);
        assert!(writer.submit(1, 1, vec![0; 4]).is_err());
    }
}
