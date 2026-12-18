//! Optional v1 texture transport. Only the host owns imported resources.
//! No graphics device or platform handle crosses the producer mailbox.
use std::sync::{Arc, Mutex, Weak, mpsc};

pub const VERSION: u32 = 1;
pub const SLOTS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// Top-left, sRGB encoded, straight alpha, one layer, one sample, one mip.
    Rgba8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offer {
    pub version: u32,
    /// Opaque identity assigned by the adapter. Never a native handle.
    pub device: u64,
    pub format: Format,
    pub max_extent: [u32; 2],
    /// Aggregate logical storage of registered slots, excluding private copies.
    pub max_bytes: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    pub generation: u64,
    pub slot: u8,
    pub sequence: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Incompatible,
    Busy,
    Stale,
    Closed,
    Unavailable,
    Budget,
    InvalidCompletion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Copied,
    Superseded,
    Retired,
}

/// A successful submit transfers responsibility even if the receipt is dropped.
/// Completion never replaces native synchronization before the next write.
#[derive(Debug)]
pub struct Receipt {
    pub frame: Frame,
    pub completion: mpsc::Receiver<Outcome>,
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    pub accepted: u64,
    pub copied: u64,
    pub superseded: u64,
    pub retired: u64,
    pub pending: usize,
}

struct Lease {
    frame: Frame,
    dispatched: Option<bool>,
    done: mpsc::Sender<Outcome>,
}

#[derive(Default)]
struct State {
    generation: u64,
    last: u64,
    offer: Option<Offer>,
    leases: [Option<Lease>; SLOTS],
    retired: [bool; SLOTS],
    counts: Counts,
    closed: bool,
}
struct Shared {
    state: Mutex<State>,
    wake: Box<dyn Fn() + Send + Sync>,
}

/// A registration token bound to one source, generation and slot.
#[derive(Clone)]
pub struct Writer {
    shared: Weak<Shared>,
    generation: u64,
    slot: u8,
}

impl Writer {
    /// Publish after producer release. On error the producer still owns cleanup.
    pub fn submit(&self, sequence: u64) -> Result<Receipt, Error> {
        let shared = self.shared.upgrade().ok_or(Error::Closed)?;
        let mut state = shared.state.lock().unwrap();
        let index = self.slot as usize;
        if state.closed {
            return Err(Error::Closed);
        }
        if state.generation != self.generation
            || state.offer.is_none()
            || state.retired[index]
            || sequence <= state.last
        {
            return Err(Error::Stale);
        }
        if state.leases[index].is_some() {
            return Err(Error::Busy);
        }
        let wake = !state
            .leases
            .iter()
            .flatten()
            .any(|l| l.dispatched.is_none());
        let frame = Frame {
            generation: self.generation,
            slot: self.slot,
            sequence,
        };
        let (done, completion) = mpsc::channel();
        state.leases[index] = Some(Lease {
            frame,
            done,
            dispatched: None,
        });
        state.last = sequence;
        state.counts.accepted += 1;
        state.counts.pending += 1;
        drop(state);
        if wake {
            (shared.wake)();
        }
        Ok(Receipt { frame, completion })
    }
}

/// Render-thread owner. R may be thread-affine. The adapter validates actual
/// resources before registration and handles deferred GPU destruction on drop.
pub struct Host<R> {
    shared: Arc<Shared>,
    resources: [Option<R>; SLOTS],
    extent: Option<[u32; 2]>,
}

impl<R> Host<R> {
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            shared: Arc::new(Shared {
                state: Mutex::default(),
                wake: Box::new(wake),
            }),
            resources: std::array::from_fn(|_| None),
            extent: None,
        }
    }

    /// A fresh generation invalidates every previous registration.
    pub fn mount(&mut self, offer: Offer) -> Result<u64, Error> {
        if offer.version != VERSION || offer.max_extent.contains(&0) || offer.max_bytes < 4 {
            return Err(Error::Incompatible);
        }
        self.detach();
        let mut state = self.shared.state.lock().unwrap();
        state.generation = state.generation.checked_add(1).ok_or(Error::Unavailable)?;
        state.offer = Some(offer);
        state.last = 0;
        state.retired = [false; SLOTS];
        Ok(state.generation)
    }

    /// Registration failure returns ownership to the caller.
    pub fn register(
        &mut self,
        generation: u64,
        device: u64,
        extent: [u32; 2],
        resource: R,
    ) -> Result<Writer, (Error, R)> {
        let state = self.shared.state.lock().unwrap();
        let Some(offer) = state.offer else {
            return Err((Error::Unavailable, resource));
        };
        if generation != state.generation {
            return Err((Error::Stale, resource));
        }
        if device != offer.device
            || extent.contains(&0)
            || extent[0] > offer.max_extent[0]
            || extent[1] > offer.max_extent[1]
            || self.extent.is_some_and(|old| old != extent)
        {
            return Err((Error::Incompatible, resource));
        }
        // Retired indices remain tombstones until a fresh generation.
        let Some(index) = self.resources.iter().position(Option::is_none) else {
            return Err((Error::Busy, resource));
        };
        let pixels = u64::from(extent[0]) * u64::from(extent[1]);
        if pixels > offer.max_bytes / 4 / (index as u64 + 1) {
            return Err((Error::Budget, resource));
        }
        self.resources[index] = Some(resource);
        self.extent = Some(extent);
        Ok(Writer {
            shared: Arc::downgrade(&self.shared),
            generation,
            slot: index as u8,
        })
    }

    /// Hand off all queued leases once, in sequence order. Only the latest
    /// visible frame may be copied. The others still need a release handshake.
    pub fn drain(&mut self, visible: bool) -> Vec<(Frame, bool)> {
        let mut state = self.shared.state.lock().unwrap();
        let last = state.last;
        let mut batch = Vec::new();
        for lease in state.leases.iter_mut().flatten() {
            if lease.dispatched.is_none() {
                let copy = visible && lease.frame.sequence == last;
                lease.dispatched = Some(copy);
                batch.push((lease.frame, copy));
            }
        }
        batch.sort_by_key(|(frame, _)| frame.sequence);
        batch
    }

    pub fn resource(&self, frame: Frame) -> Option<&R> {
        let state = self.shared.state.lock().unwrap();
        let lease = state.leases.get(frame.slot as usize)?.as_ref()?;
        if lease.frame != frame || lease.dispatched.is_none() {
            return None;
        }
        self.resources[frame.slot as usize].as_ref()
    }

    /// Called only after release, or with Retired if safe reuse is uncertain.
    pub fn finish(&mut self, frame: Frame, outcome: Outcome) -> Result<(), Error> {
        let mut state = self.shared.state.lock().unwrap();
        let index = frame.slot as usize;
        let lease = state.leases.get_mut(index).ok_or(Error::Stale)?;
        let active = lease
            .as_ref()
            .filter(|l| l.frame == frame)
            .ok_or(Error::Stale)?;
        let copy = active.dispatched.ok_or(Error::InvalidCompletion)?;
        if !copy && outcome == Outcome::Copied {
            return Err(Error::InvalidCompletion);
        }
        let done = lease.take().unwrap().done;
        state.counts.pending -= 1;
        match outcome {
            Outcome::Copied => state.counts.copied += 1,
            Outcome::Superseded => state.counts.superseded += 1,
            Outcome::Retired => {
                state.counts.retired += 1;
                state.retired[index] = true;
            }
        }
        drop(state);
        let _ = done.send(outcome);
        Ok(())
    }

    pub fn counts(&self) -> Counts {
        self.shared.state.lock().unwrap().counts
    }

    /// Stop native consumption before detach. Unresolved slots are never
    /// advertised as reusable, including during device loss and shutdown.
    pub fn detach(&mut self) {
        let mut state = self.shared.state.lock().unwrap();
        state.offer = None;
        let leases = std::mem::take(&mut state.leases);
        state.counts.retired += state.counts.pending as u64;
        state.counts.pending = 0;
        drop(state);
        self.resources = std::array::from_fn(|_| None);
        self.extent = None;
        for lease in leases.into_iter().flatten() {
            let _ = lease.done.send(Outcome::Retired);
        }
    }
}
impl<R> Drop for Host<R> {
    fn drop(&mut self) {
        self.shared.state.lock().unwrap().closed = true;
        self.detach();
    }
}
use super::{Source, SurfaceSource};
use std::any::Any;

struct Request {
    device: u64,
    size: [u32; 2],
    resource: Box<dyn Any + Send>,
    reply: mpsc::Sender<Result<Writer, String>>,
}

type Wake = Arc<dyn Fn() + Send + Sync>;
#[derive(Default)]
struct Connection {
    visible: bool,
    changes: Option<mpsc::SyncSender<()>>,
    state: Weak<Shared>,
    generation: u64,
    offer: Option<Offer>,
    requests: Vec<Request>,
    wake: Option<Wake>,
}
impl Connection {
    fn notify(&self) {
        if let Some(tx) = &self.changes {
            let _ = tx.try_send(());
        }
    }
}
#[derive(Default)]
pub(super) struct Endpoint(Mutex<Connection>);

/// Worker endpoint. A new offer requires fresh resources and writers.
#[derive(Clone)]
pub struct Producer(Weak<Endpoint>);
impl Producer {
    /// One coalesced worker notification for offer and visibility changes.
    /// Replaces the previous subscription. Re-read state after each signal.
    /// Dropping the source disconnects the receiver without a polling timer.
    pub fn changes(&self) -> mpsc::Receiver<()> {
        let (tx, rx) = mpsc::sync_channel(1);
        if let Some(ep) = self.0.upgrade() {
            let mut c = ep.0.lock().unwrap();
            c.changes = Some(tx);
            c.notify();
        }
        rx
    }
    /// Geometric visibility on the most recent render pass.
    pub fn visible(&self) -> bool {
        self.0
            .upgrade()
            .is_some_and(|ep| ep.0.lock().unwrap().visible)
    }
    /// Cumulative counters for the current attachment, including retired generations.
    pub fn counts(&self) -> Option<Counts> {
        let state = self.0.upgrade()?.0.lock().unwrap().state.upgrade()?;
        let counts = state.state.lock().unwrap().counts;
        Some(counts)
    }
    pub fn is_closed(&self) -> bool {
        self.0.strong_count() == 0
    }
    pub fn offer(&self) -> Option<(u64, Offer)> {
        let ep = self.0.upgrade()?;
        let c = ep.0.lock().unwrap();
        Some((c.generation, c.offer?))
    }
    /// Moves a platform export into a bounded registration request. Wait for
    /// the answer only on a worker. A disconnected reply invalidates the export.
    pub fn register<R: Any + Send>(
        &self,
        generation: u64,
        device: u64,
        size: [u32; 2],
        resource: R,
    ) -> Result<mpsc::Receiver<Result<Writer, String>>, String> {
        let ep = self.0.upgrade().ok_or("Texture source closed")?;
        let mut c = ep.0.lock().unwrap();
        if c.generation != generation || c.offer.is_none() {
            return Err("Stale texture generation".into());
        }
        if c.requests.len() >= SLOTS {
            return Err("Texture registration queue full".into());
        }
        let (reply, rx) = mpsc::channel();
        let wake = c.requests.is_empty().then(|| c.wake.clone()).flatten();
        c.requests.push(Request {
            device,
            size,
            resource: Box::new(resource),
            reply,
        });
        drop(c);
        if let Some(wake) = wake {
            wake();
        }
        Ok(rx)
    }
}

impl SurfaceSource {
    pub fn texture() -> (Self, Producer) {
        let endpoint = Arc::new(Endpoint::default());
        let producer = Producer(Arc::downgrade(&endpoint));
        (
            Self {
                source: Source::Texture(endpoint),
                intrinsic: None,
            },
            producer,
        )
    }
    #[doc(hidden)]
    pub fn attach_texture(
        &self,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Result<Binding, String> {
        let Source::Texture(ep) = &self.source else {
            return Err("Expected texture source".into());
        };
        let mut c = ep.0.lock().unwrap();
        if c.wake.is_some() {
            return Err("Texture source already mounted".into());
        }
        let wake: Wake = Arc::new(wake);
        c.wake = Some(wake.clone());
        let host = Host::new(move || wake());
        host.shared.state.lock().unwrap().generation = c.generation;
        c.state = Arc::downgrade(&host.shared);
        Ok(Binding {
            ep: ep.clone(),
            host,
            device: None,
            active: [None; SLOTS],
        })
    }
}

/// Adapter-facing session. The importer owns native resources on its render thread.
#[doc(hidden)]
pub struct Binding {
    ep: Arc<Endpoint>,
    host: Host<()>,
    device: Option<(u64, u64)>,
    active: [Option<Frame>; SLOTS],
}
impl Binding {
    pub fn set_visible(&self, visible: bool) {
        let mut c = self.ep.0.lock().unwrap();
        if c.visible != visible {
            c.visible = visible;
            c.notify();
        }
    }
    pub fn negotiate(&mut self, epoch: u64, offer: Offer) -> Result<(), Error> {
        if self.device == Some((epoch, offer.device)) {
            return Ok(());
        }
        let generation = self.host.mount(offer)?;
        self.device = Some((epoch, offer.device));
        self.active = [None; SLOTS];
        let mut c = self.ep.0.lock().unwrap();
        let old = std::mem::take(&mut c.requests);
        c.generation = generation;
        c.offer = Some(offer);
        c.notify();
        drop(c);
        drop(old);
        Ok(())
    }

    pub fn registrations<R: Any + Send>(
        &mut self,
        mut import: impl FnMut(u8, R, [u32; 2]) -> Result<(), String>,
    ) {
        let (generation, requests) = {
            let mut c = self.ep.0.lock().unwrap();
            (c.generation, std::mem::take(&mut c.requests))
        };
        for Request {
            resource,
            device,
            size,
            reply,
        } in requests
        {
            let result = (|| {
                let resource = resource
                    .downcast::<R>()
                    .map_err(|_| "Unsupported texture export")?;
                let writer = self
                    .host
                    .register(generation, device, size, ())
                    .map_err(|(e, _)| format!("Texture registration: {e:?}"))?;
                if let Err(error) = import(writer.slot, *resource, size) {
                    self.host.resources[writer.slot as usize] = None;
                    if self.host.resources.iter().all(Option::is_none) {
                        self.host.extent = None;
                    }
                    return Err(error);
                }
                Ok(writer)
            })();
            let _ = reply.send(result);
        }
    }
    pub fn drain(&mut self, visible: bool) -> Vec<(Frame, bool)> {
        let frames = self.host.drain(visible);
        for &(frame, _) in &frames {
            self.active[frame.slot as usize] = Some(frame);
        }
        frames
    }
    pub fn active(&self) -> impl Iterator<Item = Frame> + '_ {
        self.active.iter().flatten().copied()
    }
    pub fn finish(&mut self, frame: Frame, outcome: Outcome) -> Result<(), Error> {
        self.host.finish(frame, outcome)?;
        self.active[frame.slot as usize] = None;
        Ok(())
    }
    pub fn wake(&self) {
        (self.host.shared.wake)();
    }
}
impl Drop for Binding {
    fn drop(&mut self) {
        let mut c = self.ep.0.lock().unwrap();
        c.offer = None;
        c.visible = false;
        c.notify();
        c.state = Weak::new();
        let requests = std::mem::take(&mut c.requests);
        let wake = c.wake.take();
        drop(c);
        drop(wake);
        drop(requests);
    }
}
