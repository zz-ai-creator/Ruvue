// A worker enqueues its reply before asking to wake the UI. Only suppress
// that wake if the UI promises a nonblocking poll before leaving prepare.
// Other notification sources never pass through this gate.
#[derive(Default)]
struct ReplyGate(std::sync::atomic::AtomicBool);

impl ReplyGate {
    fn sample<T>(&self, read: impl FnOnce() -> T) -> (T, bool) {
        use std::sync::atomic::Ordering;
        self.0.store(true, Ordering::Release);
        let value = read();
        let claimed = !self.0.swap(false, Ordering::AcqRel);
        (value, claimed)
    }

    fn claim_poll(&self) -> bool {
        self.0.swap(false, std::sync::atomic::Ordering::AcqRel)
    }
}
