//! A single retained frame per source, independent of the presentation backend.
use super::{Arc, Mutex, Source, SurfaceSource, Weak};

type Wake = dyn Fn() + Send + Sync;

/// Producer endpoint for top-to-bottom, tightly packed, straight-alpha RGBA8.
#[derive(Clone)]
pub struct BitmapWriter(Weak<Mailbox>);

#[doc(hidden)]
pub struct BitmapFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Box<[u8]>,
}

#[derive(Default)]
struct State {
    frame: Option<Arc<BitmapFrame>>,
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
        let frame = Arc::new(BitmapFrame {
            width,
            height,
            rgba: rgba.into_boxed_slice(),
        });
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
    pub fn latest(&self) -> Option<Arc<BitmapFrame>> {
        let mailbox = self.mailbox.upgrade()?;
        let mut state = mailbox.0.lock().unwrap();
        if !state.pending {
            return None;
        }
        state.pending = false;
        state.frame.clone()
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
    #[test]
    fn bounded_delivery_and_remount() {
        let (source, writer) = SurfaceSource::bitmap();
        writer.submit(1, 1, vec![1; 4]).unwrap();
        let calls = Arc::new(AtomicUsize::new(0));
        let count = calls.clone();
        let reader = source
            .subscribe(move || {
                count.fetch_add(1, SeqCst);
            })
            .unwrap();
        assert!(source.subscribe(|| {}).is_err());
        let old = Arc::downgrade(&reader.latest().unwrap());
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
        assert_eq!(reader.latest().unwrap().rgba.as_ref(), &[255; 4]);
        assert!(reader.latest().is_none());
        writer.submit(2, 1, vec![1; 8]).unwrap();
        assert_eq!(calls.load(SeqCst), 2);
        drop(reader);
        let next = source.subscribe(|| {}).unwrap();
        assert_eq!(next.latest().unwrap().width, 2);
        drop(source);
        assert!(writer.submit(1, 1, vec![1; 4]).is_err());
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
                .latest()
                .unwrap()
                .rgba
                .as_ref(),
            &[42; 4]
        );
    }
}
