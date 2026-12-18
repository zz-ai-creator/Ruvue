//! Standalone cross-repository protocol check. See docs/m19-texture.md.
use ruvis::texture as c;
use ruvue_runtime::surface::texture as p;
use std::sync::mpsc::TryRecvError;

struct Backend {
    wait: Option<u64>,
    copied: Vec<u64>,
    released: Vec<u64>,
}
impl c::SyncBackend for Backend {
    fn try_acquire(&mut self, f: c::Frame) -> c::Acquire {
        if Some(f.sequence) == self.wait {
            c::Acquire::Pending
        } else {
            c::Acquire::Ready
        }
    }
    fn copy_and_flush(&mut self, f: c::Frame) -> bool {
        self.copied.push(f.sequence);
        true
    }
    fn release(&mut self, f: c::Frame) -> bool {
        self.released.push(f.sequence);
        true
    }
}
fn transfer(host: &mut p::Host<u8>, consumer: &mut c::Consumer, visible: bool) {
    for (frame, copy) in host.drain(visible) {
        let p::Frame {
            generation,
            slot,
            sequence,
        } = frame;
        assert_eq!(host.resource(frame), Some(&slot));
        if consumer
            .accept(
                c::Frame {
                    generation,
                    slot,
                    sequence,
                },
                copy,
            )
            .is_err()
        {
            host.finish(frame, p::Outcome::Retired).unwrap();
        }
    }
}
fn finish(host: &mut p::Host<u8>) -> impl FnMut(c::Frame, c::Outcome) + '_ {
    |c::Frame {
         generation,
         slot,
         sequence,
     },
     outcome| {
        let result = match outcome {
            c::Outcome::Copied => p::Outcome::Copied,
            c::Outcome::Superseded => p::Outcome::Superseded,
            c::Outcome::Retired => p::Outcome::Retired,
        };
        host.finish(
            p::Frame {
                generation,
                slot,
                sequence,
            },
            result,
        )
        .unwrap();
    }
}
fn check(receipt: p::Receipt, result: p::Outcome) {
    assert_eq!(receipt.completion.try_recv(), Ok(result));
    assert_eq!(
        receipt.completion.try_recv(),
        Err(TryRecvError::Disconnected)
    );
}
fn main() {
    assert_eq!(p::VERSION, c::VERSION);
    assert_eq!(p::SLOTS, c::SLOT_COUNT);
    let offer = p::Offer {
        version: p::VERSION,
        device: 8,
        format: p::Format::Rgba8,
        max_extent: [64, 32],
        max_bytes: 24576,
    };
    let mut host = p::Host::new(|| {});
    let generation = host.mount(offer).unwrap();
    let [a, b, d] = [0, 1, 2].map(|i| host.register(generation, 8, [64, 32], i).unwrap());
    let mut consumer = c::Consumer::new(generation, 2);
    let mut backend = Backend {
        wait: Some(1),
        copied: vec![],
        released: vec![],
    };
    let first = a.submit(1).unwrap();
    transfer(&mut host, &mut consumer, true);
    assert!(consumer.poll(&mut backend, finish(&mut host)));
    let middle = b.submit(2).unwrap();
    let last = d.submit(3).unwrap();
    assert_eq!(a.submit(4).unwrap_err(), p::Error::Busy);
    transfer(&mut host, &mut consumer, true);
    backend.wait = None;
    assert!(!consumer.poll(&mut backend, finish(&mut host)));
    check(first, p::Outcome::Superseded);
    check(middle, p::Outcome::Superseded);
    check(last, p::Outcome::Copied);
    assert_eq!(backend.copied, [3]);
    backend.released.sort();
    assert_eq!(backend.released, [1, 2, 3]);
    let hidden = a.submit(4).unwrap();
    transfer(&mut host, &mut consumer, false);
    assert!(!consumer.poll(&mut backend, finish(&mut host)));
    check(hidden, p::Outcome::Superseded);
    assert_eq!(backend.copied, [3]);
    let late = b.submit(5).unwrap();
    backend.wait = Some(5);
    transfer(&mut host, &mut consumer, true);
    assert!(consumer.poll(&mut backend, finish(&mut host)));
    assert!(!consumer.poll(&mut backend, finish(&mut host)));
    check(late, p::Outcome::Retired);
    assert_eq!(b.submit(6).unwrap_err(), p::Error::Stale);
    for seq in 6..=1005 {
        let w = if seq % 2 == 0 { &a } else { &d };
        let r = std::thread::scope(|s| s.spawn(move || w.submit(seq)).join().unwrap().unwrap());
        transfer(&mut host, &mut consumer, true);
        assert!(!consumer.poll(&mut backend, finish(&mut host)));
        check(r, p::Outcome::Copied);
    }
    let lost = a.submit(1006).unwrap();
    transfer(&mut host, &mut consumer, true);
    consumer.close(finish(&mut host));
    check(lost, p::Outcome::Retired);
    let stats = consumer.stats();
    assert_eq!(stats.timed_out, 1);
    assert_eq!(
        host.counts(),
        p::Counts {
            accepted: stats.accepted,
            copied: stats.copied,
            superseded: stats.superseded,
            retired: stats.retired,
            pending: 0
        }
    );
    println!("{stats:?}");
    let next = host.mount(offer).unwrap();
    assert_eq!(d.submit(1007).unwrap_err(), p::Error::Stale);
    let replacement = host.register(next, 8, [32, 16], 0).unwrap();
    let rejected = replacement.submit(1).unwrap();
    transfer(&mut host, &mut consumer, true);
    check(rejected, p::Outcome::Retired);
    let total = host.counts();
    assert_eq!(
        total,
        p::Counts {
            accepted: 1007,
            copied: 1001,
            superseded: 3,
            retired: 3,
            pending: 0
        }
    );
    println!("{total:?}");
}
