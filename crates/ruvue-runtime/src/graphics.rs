//! Worker-owned graphics. The view transports revision keys, never graphics or pixels.
use std::{
    collections::BTreeMap,
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicU64, Ordering},
    },
};

/// A closed, non-zero winding path in logical coordinates. Color is 0xRRGGBB.
#[derive(Clone, Debug, PartialEq)]
pub struct Path {
    points: Arc<[[f32; 2]]>,
    rgb: u32,
}

impl Path {
    pub fn polygon(points: impl Into<Arc<[[f32; 2]]>>, rgb: u32) -> Option<Self> {
        let points = points.into();
        (rgb <= 0xff_ffff && points.len() >= 3 && points.iter().flatten().all(|x| x.is_finite()))
            .then_some(Self { points, rgb })
    }

    pub fn rect([x, y, w, h]: [f32; 4], rgb: u32) -> Option<Self> {
        if !(w > 0. && h > 0.) {
            return None;
        }
        Self::polygon([[x, y], [x + w, y], [x + w, y + h], [x, y + h]], rgb)
    }

    pub fn points(&self) -> &[[f32; 2]] {
        &self.points
    }
    pub fn rgb(&self) -> u32 {
        self.rgb
    }
}

#[doc(hidden)]
#[derive(Clone)]
pub enum Frame {
    Surface {
        resource: Arc<crate::surface::SurfaceResource>,
        intrinsic: Option<[f32; 2]>,
    },
    Canvas(Arc<[Path]>),
    Drawing {
        shapes: Arc<BTreeMap<u64, Path>>,
        offset: [f32; 2],
        zoom: f32,
    },
}

pub(crate) struct Revision {
    id: u64,
    frame: Frame,
}

impl Revision {
    pub(crate) fn new(frame: Frame) -> Arc<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let id = NEXT
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
            .expect("graphics revision space exhausted");
        Arc::new(Self { id, frame })
    }
}

/// Immediate-mode commands. Replace the frame to clear previous marks.
#[derive(Clone)]
pub struct CanvasSource(Arc<Revision>);

impl Default for CanvasSource {
    fn default() -> Self {
        Self::new([])
    }
}

impl CanvasSource {
    pub fn new(paths: impl IntoIterator<Item = Path>) -> Self {
        Self(Revision::new(Frame::Canvas(paths.into_iter().collect())))
    }

    #[doc(hidden)]
    pub fn publish(&self, port: &GraphicsPort) -> String {
        port.publish(&self.0)
    }
}

/// Retained objects. Camera changes share all shape storage.
#[derive(Clone)]
pub struct DrawingSource(Arc<Revision>);

impl Default for DrawingSource {
    fn default() -> Self {
        Self(Revision::new(Frame::Drawing {
            shapes: Arc::default(),
            offset: [0.; 2],
            zoom: 1.,
        }))
    }
}

impl DrawingSource {
    pub fn len(&self) -> usize {
        self.shapes().len()
    }
    pub fn is_empty(&self) -> bool {
        self.shapes().is_empty()
    }
    pub fn shapes(&self) -> &BTreeMap<u64, Path> {
        let Frame::Drawing { shapes, .. } = &self.0.frame else {
            unreachable!()
        };
        shapes
    }
    pub fn camera_state(&self) -> ([f32; 2], f32) {
        let Frame::Drawing { offset, zoom, .. } = &self.0.frame else {
            unreachable!()
        };
        (*offset, *zoom)
    }

    pub fn set(&mut self, id: u64, path: Path) {
        self.edit(|shapes| {
            shapes.insert(id, path);
        });
    }

    pub fn remove(&mut self, id: u64) {
        self.edit(|shapes| {
            shapes.remove(&id);
        });
    }

    pub fn edit(&mut self, edit: impl FnOnce(&mut BTreeMap<u64, Path>)) {
        let Frame::Drawing {
            shapes,
            offset,
            zoom,
        } = &self.0.frame
        else {
            unreachable!()
        };
        self.0 = Revision::new(Frame::Drawing {
            shapes: shapes.clone(),
            offset: *offset,
            zoom: *zoom,
        });
        let Frame::Drawing { shapes, .. } = &mut Arc::get_mut(&mut self.0).unwrap().frame else {
            unreachable!()
        };
        edit(Arc::make_mut(shapes));
    }

    /// View position = world position * zoom + offset, in logical pixels.
    pub fn camera(&mut self, offset: [f32; 2], zoom: f32) -> bool {
        if !offset.iter().all(|v| v.is_finite()) || !(1. / 1024. ..=1024.).contains(&zoom) {
            return false;
        }
        let Frame::Drawing {
            shapes,
            offset: previous,
            zoom: old,
        } = &self.0.frame
        else {
            unreachable!()
        };
        if (*previous, *old) != (offset, zoom) {
            self.0 = Revision::new(Frame::Drawing {
                shapes: shapes.clone(),
                offset,
                zoom,
            });
        }
        true
    }

    #[doc(hidden)]
    pub fn publish(&self, port: &GraphicsPort) -> String {
        port.publish(&self.0)
    }
}

/// Per-view weak directory. Keys cannot resolve in other views, and old keys
/// never identify replacement sources. The UI may retain a resolved frame.
#[doc(hidden)]
#[derive(Default, Clone)]
pub struct GraphicsPort {
    entries: Arc<Mutex<BTreeMap<u64, Weak<Revision>>>>,
    _run: crate::teardown::Ticket,
}

/// A mounted surface keeps the published revision live while the worker prepares its replacement.
#[doc(hidden)]
pub struct SurfaceLease(Arc<Revision>);
impl SurfaceLease {
    pub fn resource(&self) -> (&Arc<crate::surface::SurfaceResource>, Option<[f32; 2]>) {
        let Frame::Surface {
            resource,
            intrinsic,
        } = &self.0.frame
        else {
            unreachable!()
        };
        (resource, *intrinsic)
    }
}

impl GraphicsPort {
    #[doc(hidden)]
    pub fn surface(&self, id: u64) -> Option<SurfaceLease> {
        let revision = self.entries.lock().ok()?.get(&id)?.upgrade()?;
        matches!(revision.frame, Frame::Surface { .. }).then_some(SurfaceLease(revision))
    }

    pub(crate) fn publish(&self, revision: &Arc<Revision>) -> String {
        let mut entries = self.entries.lock().unwrap();
        if entries.len() >= 256 && entries.len().is_power_of_two() {
            entries.retain(|_, v| v.strong_count() != 0);
        }
        entries
            .entry(revision.id)
            .or_insert_with(|| Arc::downgrade(revision));
        revision.id.to_string()
    }

    pub fn resolve(&self, key: &str) -> Option<Frame> {
        let id = key.parse::<u64>().ok()?;
        let revision = self.entries.lock().ok()?.get(&id)?.upgrade()?;
        Some(revision.frame.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_shares_geometry_and_replaced_keys_expire() {
        let port = GraphicsPort::default();
        let mut source = DrawingSource::default();
        source.set(7, Path::rect([0., 0., 20., 10.], 0x123456).unwrap());
        let first = source.publish(&port);
        assert!(GraphicsPort::default().resolve(&first).is_none());
        let Some(Frame::Drawing { shapes, .. }) = port.resolve(&first) else {
            panic!()
        };
        assert!(!source.camera([f32::NAN, 0.], 2.));
        assert_eq!(first, source.publish(&port));
        assert!(source.camera([-10., 0.], 2.));
        let second = source.publish(&port);
        assert!(port.resolve(&first).is_none());
        let Some(Frame::Drawing { shapes: moved, .. }) = port.resolve(&second) else {
            panic!()
        };
        assert!(Arc::ptr_eq(&shapes, &moved));
        source.remove(7);
        assert!(port.resolve(&second).is_none());
        assert!(shapes.contains_key(&7));
        let last = source.publish(&port);
        drop(source);
        assert!(port.resolve(&last).is_none());
    }

    #[test]
    fn repeated_replacement_does_not_retain_command_buffers() {
        assert!(Path::rect([0., 0., -1., 1.], 0).is_none());
        assert!(Path::polygon([[f32::INFINITY, 1.]; 3], 0).is_none());
        let port = GraphicsPort::default();
        for _ in 0..1024 {
            let source = CanvasSource::new([Path::rect([0., 0., 1., 1.], 0xffffff).unwrap()]);
            let key = source.publish(&port);
            assert!(matches!(port.resolve(&key), Some(Frame::Canvas(_))));
            drop(source);
            assert!(port.resolve(&key).is_none());
        }
        assert!(port.entries.lock().unwrap().len() <= 256);
    }
}
