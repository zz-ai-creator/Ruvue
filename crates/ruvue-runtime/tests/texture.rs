#![cfg(feature = "texture")]
use ruvue_runtime::surface::texture::*;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
    mpsc::TryRecvError,
};
const OFFER: Offer = Offer {
    version: VERSION,
    device: 7,
    format: Format::Rgba8,
    max_extent: [64, 32],
    max_bytes: 64 * 32 * 4 * 3,
};

fn expect(r: Receipt, outcome: Outcome) {
    assert_eq!(r.completion.try_recv(), Ok(outcome));
    assert_eq!(r.completion.try_recv(), Err(TryRecvError::Disconnected));
}

#[test]
fn registration_validates_before_taking_ownership() {
    let mut h = Host::new(|| {});
    assert_eq!(
        h.mount(Offer {
            version: 2,
            ..OFFER
        }),
        Err(Error::Incompatible)
    );
    assert_eq!(
        h.register(1, 7, [1, 1], 42).err(),
        Some((Error::Unavailable, 42))
    );
    let generation = h
        .mount(Offer {
            max_bytes: 8192,
            ..OFFER
        })
        .unwrap();
    for (g, d, size, err) in [
        (0, 7, [1, 1], Error::Stale),
        (generation, 8, [1, 1], Error::Incompatible),
        (generation, 7, [0, 1], Error::Incompatible),
        (generation, 7, [65, 1], Error::Incompatible),
    ] {
        assert_eq!(h.register(g, d, size, 42).err(), Some((err, 42)));
    }
    let w = h.register(generation, 7, [64, 32], 1).unwrap();
    assert_eq!(
        h.register(generation, 7, [32, 32], 2).err(),
        Some((Error::Incompatible, 2))
    );
    assert_eq!(
        h.register(generation, 7, [64, 32], 2).err(),
        Some((Error::Budget, 2))
    );
    let next = h
        .mount(Offer {
            max_extent: [u32::MAX; 2],
            max_bytes: u64::MAX,
            ..OFFER
        })
        .unwrap();
    assert_eq!(
        h.register(next, 7, [u32::MAX; 2], 3).err(),
        Some((Error::Budget, 3))
    );
    assert_eq!(w.submit(1).unwrap_err(), Error::Stale);
}

#[test]
fn bounded_latest_and_exactly_once_completion() {
    let wakes = Arc::new(AtomicUsize::new(0));
    let count = wakes.clone();
    let mut h = Host::new(move || {
        count.fetch_add(1, Ordering::Relaxed);
    });
    let g = h.mount(OFFER).unwrap();
    let [a, b, c] = [1, 2, 3].map(|i| h.register(g, 7, [64, 32], i).unwrap());
    assert_eq!(h.register(g, 7, [64, 32], 4).err(), Some((Error::Busy, 4)));
    let first = a.submit(1).unwrap();
    assert_eq!(a.submit(2).unwrap_err(), Error::Busy);
    assert_eq!(b.submit(1).unwrap_err(), Error::Stale);
    let second = c.submit(2).unwrap();
    let third = b.submit(3).unwrap();
    assert_eq!(wakes.load(Ordering::Relaxed), 1);
    assert_eq!(
        h.finish(first.frame, Outcome::Copied),
        Err(Error::InvalidCompletion)
    );
    assert_eq!(
        h.drain(true),
        vec![
            (first.frame, false),
            (second.frame, false),
            (third.frame, true)
        ]
    );
    assert!(h.drain(true).is_empty());
    assert_eq!(h.resource(second.frame), Some(&3));
    assert_eq!(
        h.finish(first.frame, Outcome::Copied),
        Err(Error::InvalidCompletion)
    );
    h.finish(first.frame, Outcome::Superseded).unwrap();
    assert_eq!(h.finish(first.frame, Outcome::Retired), Err(Error::Stale));
    h.finish(second.frame, Outcome::Retired).unwrap();
    assert_eq!(c.submit(4).unwrap_err(), Error::Stale);
    h.finish(third.frame, Outcome::Copied).unwrap();
    expect(first, Outcome::Superseded);
    expect(second, Outcome::Retired);
    expect(third, Outcome::Copied);
    let hidden = a.submit(4).unwrap();
    assert_eq!(h.drain(false), vec![(hidden.frame, false)]);
    assert_eq!(wakes.load(Ordering::Relaxed), 2);
    h.detach();
    expect(hidden, Outcome::Retired);
    assert_eq!(
        h.counts(),
        Counts {
            accepted: 4,
            copied: 1,
            superseded: 1,
            retired: 2,
            pending: 0
        }
    );
}

#[test]
fn remount_rejects_late_completions_and_drop_retires_queued_work() {
    let mut h = Host::new(|| {});
    let g = h.mount(OFFER).unwrap();
    let old = h.register(g, 7, [2, 2], ()).unwrap();
    let r = old.submit(1).unwrap();
    h.drain(true);
    let next = h.mount(OFFER).unwrap();
    let w = h.register(next, 7, [4, 4], ()).unwrap();
    let current = w.submit(1).unwrap();
    assert_eq!(h.finish(r.frame, Outcome::Copied), Err(Error::Stale));
    assert_eq!(old.submit(2).unwrap_err(), Error::Stale);
    expect(r, Outcome::Retired);
    drop(h);
    expect(current, Outcome::Retired);
    assert_eq!(w.submit(2).unwrap_err(), Error::Closed);
}

#[test]
fn racing_detach_either_rejects_or_settles_every_submission() {
    let mut h = Host::new(|| {});
    for _ in 0..64 {
        let g = h.mount(OFFER).unwrap();
        let w = h.register(g, 7, [1, 1], ()).unwrap();
        std::thread::scope(|s| {
            let producer = s.spawn(move || w.submit(1));
            h.detach();
            match producer.join().unwrap() {
                Ok(r) => expect(r, Outcome::Retired),
                Err(e) => assert_eq!(e, Error::Stale),
            }
        });
    }
    assert_eq!(h.counts().accepted, h.counts().retired);
}

#[test]
fn binding_negotiates_registration_and_retires_stale_resources() {
    use ruvue_runtime::surface::SurfaceSource;
    let (source, producer) = SurfaceSource::texture();
    assert!(producer.offer().is_none());
    let mut binding = source.attach_texture(|| {}).unwrap();
    assert!(source.attach_texture(|| {}).is_err());
    binding.negotiate(90, OFFER).unwrap();
    let (g, offer) = producer.offer().unwrap();
    let reg = |device, export| producer.register(g, device, [32, 16], export).unwrap();
    let wrong = reg(8, 1u8);
    let a = reg(7, 2);
    let b = reg(7, 3);
    assert!(producer.register(g, 7, [32, 16], 4u8).is_err());
    binding.registrations::<u8>(|slot, export, _| {
        assert_eq!(slot, 0);
        if export == 2 {
            Err("invalid export".into())
        } else {
            Ok(())
        }
    });
    assert!(wrong.try_recv().unwrap().is_err());
    assert!(a.try_recv().unwrap().is_err());
    let writer = b.try_recv().unwrap().unwrap();
    let frame = writer.submit(1).unwrap();
    binding.negotiate(90, offer).unwrap();
    assert_eq!(binding.drain(true), [(frame.frame, true)]);
    let waiting = reg(7, 5);
    binding.negotiate(91, offer).unwrap();
    expect(frame, Outcome::Retired);
    assert!(matches!(
        waiting.try_recv(),
        Err(TryRecvError::Disconnected)
    ));
    assert!(producer.register(g, 7, [1, 1], 6).is_err());
    assert_eq!(writer.submit(2).unwrap_err(), Error::Stale);
    let generation = producer.offer().unwrap().0;
    drop(binding);
    assert!(producer.offer().is_none());
    let mut remount = source.attach_texture(|| {}).unwrap();
    remount.negotiate(91, OFFER).unwrap();
    assert!(producer.offer().unwrap().0 > generation);
    drop(remount);
    drop(source);
    assert!(producer.is_closed());
}

#[test]
fn change_notifications_coalesce_and_disconnect_without_polling() {
    let (source, producer) = ruvue_runtime::surface::SurfaceSource::texture();
    let rx = producer.changes();
    assert_eq!(rx.try_recv(), Ok(()));
    let mut binding = source.attach_texture(|| {}).unwrap();
    binding.set_visible(true);
    binding.negotiate(1, OFFER).unwrap();
    assert_eq!(rx.try_recv(), Ok(()));
    assert!(producer.visible());
    binding.set_visible(true);
    assert_eq!(rx.try_recv(), Err(TryRecvError::Empty));
    drop(binding);
    assert_eq!(rx.try_recv(), Ok(()));
    assert!(producer.offer().is_none());
    drop(source);
    assert_eq!(rx.try_recv(), Err(TryRecvError::Disconnected));
}
