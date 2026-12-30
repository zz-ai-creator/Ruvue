//! A single retained frame per source, independent of the presentation backend.
use super::{Arc, Mutex, Source, SurfaceSource, Weak};

type Wake = dyn Fn() + Send + Sync;

/// Producer endpoint for top-to-bottom, tightly packed, straight-alpha RGBA8.
#[derive(Clone)]
pub struct BitmapWriter(Weak<Mailbox>);

// The mailbox retains either straight RGBA or the backend's immutable frame,
// never both. Keep renderer types out of the runtime and VM.
enum Frame {
    Raw(u32, u32, Vec<u8>),
    Ready(Box<dyn std::any::Any + Send>),
}

#[derive(Default)]
struct State {
    frame: Option<Frame>,
    pending: bool,
    wake: Option<Weak<Wake>>,
}

#[derive(Default)]
pub(super) struct Mailbox(Mutex<State>);

/// The consumer exists only while a view is mounted.
#[doc(hidden)]
pub struct BitmapReader {
    mailbox: Weak<Mailbox>,
    wake: Arc<Wake>,
}

impl SurfaceSource {
    /// The writer may publish before mounting. It cannot keep a disposed source alive.
    pub fn bitmap() -> (Self, BitmapWriter) {
        let mailbox = Arc::new(Mailbox::default());
        let writer = BitmapWriter(Arc::downgrade(&mailbox));
        (
            Self {
                source: Source::Bitmap(mailbox),
                intrinsic: None,
            },
            writer,
        )
    }

    #[doc(hidden)]
    pub fn is_bitmap(&self) -> bool {
        matches!(self.source, Source::Bitmap(_))
    }

    #[doc(hidden)]
    pub fn subscribe(
        &self,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Result<BitmapReader, String> {
        let Source::Bitmap(mailbox) = &self.source else {
            return Err("Expected a bitmap source".into());
        };
        let wake: Arc<Wake> = Arc::new(wake);
        let mut state = mailbox.0.lock().unwrap();
        if state.wake.as_ref().and_then(Weak::upgrade).is_some() {
            return Err("A bitmap source can only have one active view".into());
        }
        state.wake = Some(Arc::downgrade(&wake));
        state.pending = state.frame.is_some();
        Ok(BitmapReader {
            mailbox: Arc::downgrade(mailbox),
            wake,
        })
    }
}

impl BitmapWriter {
    /// Atomically replace the last frame. A successful submit does not guarantee presentation.
    pub fn submit(&self, width: u32, height: u32, rgba: Vec<u8>) -> Result<(), String> {
        let pixels = u64::from(width) * u64::from(height);
        if !(1..=32_000_000).contains(&pixels) || rgba.len() != pixels as usize * 4 {
            return Err("Expected packed RGBA8, 1 to 32000000 pixels".into());
        }
        let mailbox = self.0.upgrade().ok_or("Bitmap source released")?;
        let frame = Frame::Raw(width, height, rgba);
        let (previous, wake) = {
            let mut state = mailbox.0.lock().unwrap();
            let wake = if state.pending {
                None
            } else {
                state.wake.as_ref().and_then(Weak::upgrade)
            };
            state.pending = true;
            (state.frame.replace(frame), wake)
        };
        // Allocation release and the host callback must never run under the mailbox lock.
        drop(previous);
        if let Some(wake) = wake {
            wake();
        }
        Ok(())
    }
}
impl BitmapReader {
    /// Take a pending frame for the sole reader. T is a shared renderer handle.
    /// Never block submit on conversion, cloning or release of a native image.
    pub fn latest<T: Clone + Send + 'static>(
        &mut self,
        prepare: impl FnOnce(u32, u32, Vec<u8>) -> Result<T, String>,
    ) -> Result<Option<T>, String> {
        let Some(mailbox) = self.mailbox.upgrade() else {
            return Ok(None);
        };
        let frame = {
            let mut state = mailbox.0.lock().unwrap();
            if !state.pending {
                return Ok(None);
            }
            state.pending = false;
            state.frame.take()
        };
        let ready = match frame {
            Some(Frame::Raw(w, h, rgba)) => {
                Box::new(prepare(w, h, rgba)?) as Box<dyn std::any::Any + Send>
            }
            Some(Frame::Ready(value)) => value,
            None => return Ok(None),
        };
        let output = ready.downcast_ref::<T>().cloned();
        // A concurrent submit has priority. On remount reuse the handle without
        // premultiplying the same pixels twice.
        let mut state = mailbox.0.lock().unwrap();
        if state.frame.is_none() {
            state.frame = Some(Frame::Ready(ready));
        }
        drop(state);
        output
            .map(Some)
            .ok_or_else(|| "Bitmap renderer type changed".into())
    }
}
impl Drop for BitmapReader {
    fn drop(&mut self) {
        if let Some(mailbox) = self.mailbox.upgrade() {
            let mut state = mailbox.0.lock().unwrap();
            if state
                .wake
                .as_ref()
                .is_some_and(|w| w.ptr_eq(&Arc::downgrade(&self.wake)))
            {
                state.wake = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
    type Image = Arc<(u32, u32, Vec<u8>)>;
    fn prepare(w: u32, h: u32, bytes: Vec<u8>) -> Result<Image, String> {
        Ok(Arc::new((w, h, bytes)))
    }

    #[test]
    fn moves_once_and_retains_ready_handle() {
        let (source, writer) = SurfaceSource::bitmap();
        let mut bytes = Vec::with_capacity(4096);
        bytes.extend([23, 42, 57, 128]);
        let original = bytes.as_ptr();
        writer.submit(1, 1, bytes).unwrap();
        let mut reader = source.subscribe(|| {}).unwrap();
        let first = reader.latest(prepare).unwrap().unwrap();
        assert_eq!(first.2.as_ptr(), original);
        drop(reader);
        let mut next = source.subscribe(|| {}).unwrap();
        let again = next
            .latest::<Image>(|_, _, _| panic!("already prepared"))
            .unwrap()
            .unwrap();
        assert!(Arc::ptr_eq(&first, &again));
        writer.submit(1, 1, vec![3; 4]).unwrap();
        let old = next
            .latest(|w, h, b| {
                writer.submit(1, 1, vec![4; 4]).unwrap();
                prepare(w, h, b)
            })
            .unwrap()
            .unwrap();
        assert_eq!(old.2, [3; 4]);
        assert_eq!(next.latest(prepare).unwrap().unwrap().2, [4; 4]);
    }

    #[test]
    fn bounded_delivery_and_remount() {
        let (source, writer) = SurfaceSource::bitmap();
        writer.submit(1, 1, vec![1; 4]).unwrap();
        let calls = Arc::new(AtomicUsize::new(0));
        let count = calls.clone();
        let mut reader = source
            .subscribe(move || {
                count.fetch_add(1, SeqCst);
            })
            .unwrap();
        assert!(source.subscribe(|| {}).is_err());
        let old = Arc::downgrade(&reader.latest(prepare).unwrap().unwrap());
        let producer = writer.clone();
        std::thread::spawn(move || {
            for n in 0..=255 {
                producer.submit(1, 1, vec![n; 4]).unwrap();
            }
        })
        .join()
        .unwrap();
        assert!(old.upgrade().is_none());
        assert_eq!(calls.load(SeqCst), 1);
        assert_eq!(
            reader.latest(prepare).unwrap().unwrap().2.as_slice(),
            &[255; 4]
        );
        assert!(reader.latest(prepare).unwrap().is_none());
        writer.submit(2, 1, vec![1; 8]).unwrap();
        assert_eq!(calls.load(SeqCst), 2);
        drop(reader);
        let mut next = source.subscribe(|| {}).unwrap();
        assert_eq!(next.latest(prepare).unwrap().unwrap().0, 2);
        drop(source);
        assert!(writer.submit(1, 1, vec![1; 4]).is_err());
    }
    #[test]
    fn release_invalidates_weak_endpoints_and_drops_retained_pixels() {
        let (source, writer) = SurfaceSource::bitmap();
        let mut reader = source.subscribe(|| {}).unwrap();
        assert!(source.subscribe(|| {}).is_err());
        writer.submit(1, 1, vec![17; 4]).unwrap();
        let pixels = Arc::downgrade(&reader.latest(prepare).unwrap().unwrap());
        drop(reader);
        assert!(pixels.upgrade().is_some());
        let mut remounted = source.subscribe(|| {}).unwrap();
        drop(source);
        assert!(pixels.upgrade().is_none());
        assert!(remounted.latest(prepare).unwrap().is_none());
        assert!(writer.submit(1, 1, vec![18; 4]).is_err());
    }

    #[test]
    fn invalid_submission_keeps_last_frame() {
        let (source, writer) = SurfaceSource::bitmap();
        writer.submit(1, 1, vec![42; 4]).unwrap();
        for (w, h) in [(0, 1), (2, 3), (u32::MAX, u32::MAX), (32000001, 1)] {
            assert!(writer.submit(w, h, vec![]).is_err());
        }
        assert_eq!(
            source
                .subscribe(|| {})
                .unwrap()
                .latest(prepare)
                .unwrap()
                .unwrap()
                .2
                .as_slice(),
            &[42; 4]
        );
    }
}
