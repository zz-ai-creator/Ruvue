//! Offline generation fence. A root port owns a ticket for its entire lifetime.
//! A detached producer with only a Weak port must take its own ticket.
use std::{cell::RefCell, sync::mpsc, time::Duration};

enum Notice {
    Failure(String),
    VmStart,
    VmEnd,
    Job,
}
thread_local! {
    static CURRENT: RefCell<Option<mpsc::Sender<Notice>>> = const { RefCell::new(None) };
}

#[derive(Clone)]
pub struct Ticket {
    _sender: Option<mpsc::Sender<Notice>>,
}
impl Default for Ticket {
    fn default() -> Self {
        Self {
            _sender: CURRENT.with(|slot| slot.borrow().clone()),
        }
    }
}

impl Ticket {
    pub(crate) fn install(self) {
        CURRENT.with(|slot| slot.replace(self._sender));
    }
    pub(crate) fn job(&self) {
        if let Some(tx) = &self._sender {
            let _ = tx.send(Notice::Job);
        }
    }
}

// Kept after the engine field so destruction is observed after the VM.
#[derive(Default)]
pub(crate) struct Vm(Ticket);
impl Vm {
    pub fn new() -> Self {
        let vm = Self::default();
        if let Some(tx) = &vm.0._sender {
            let _ = tx.send(Notice::VmStart);
        }
        vm
    }
}
impl Drop for Vm {
    fn drop(&mut self) {
        if let Some(tx) = &self.0._sender {
            let _ = tx.send(Notice::VmEnd);
        }
    }
}

#[derive(Default, Debug, serde::Serialize)]
pub struct Metrics {
    pub vm_created: usize,
    pub vm_dropped: usize,
    pub jobs: usize,
}

pub fn failure(message: String) {
    CURRENT.with(|slot| {
        if let Some(tx) = slot.borrow().as_ref() {
            let _ = tx.send(Notice::Failure(message));
        } else {
            eprintln!("{message}");
        }
    });
}

pub fn scoped<T>(
    budget: Duration,
    run: impl FnOnce() -> Result<T, String>,
) -> Result<(T, Metrics), String> {
    let (tx, rx) = mpsc::channel();
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            CURRENT.with(|slot| slot.take());
        }
    }
    CURRENT.with(|slot| {
        if slot.borrow().is_some() {
            return Err("Offline host already mounted".to_owned());
        }
        slot.replace(Some(tx));
        Ok(())
    })?;
    let reset = Reset;
    let result = run();
    drop(reset);
    let start = std::time::Instant::now();
    let mut errors = vec![];
    let mut stats = Metrics::default();
    loop {
        match rx.recv_timeout(budget.saturating_sub(start.elapsed())) {
            Ok(Notice::Failure(error)) => errors.push(error),
            Ok(Notice::VmStart) => stats.vm_created += 1,
            Ok(Notice::VmEnd) => stats.vm_dropped += 1,
            Ok(Notice::Job) => stats.jobs += 1,
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                errors.push("Timed out draining offline resources".to_owned());
                break;
            }
        }
    }
    if stats.vm_created != stats.vm_dropped {
        errors.push("Unreleased script VM".to_owned())
    }
    if errors.is_empty() {
        return result.map(|v| (v, stats));
    }
    if let Err(error) = result {
        errors.insert(0, error)
    }
    Err(errors.join("\n"))
}
