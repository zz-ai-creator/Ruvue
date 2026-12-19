// Record once on the UI thread. Defer file I/O until after presentation.
mod startup {
    use std::{
        cell::RefCell,
        time::{Instant, SystemTime, UNIX_EPOCH},
    };
    struct Trace {
        path: std::ffi::OsString,
        started: Instant,
        epoch: u128,
        marks: Vec<(&'static str, u128)>,
    }
    thread_local! {
        static TRACE: RefCell<Option<Trace>> = RefCell::new(std::env::var_os("RUVUE_STARTUP_TRACE").map(|path| Trace {
            path, started:Instant::now(), epoch:SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos(), marks: Vec::with_capacity(12)
        }));
    }
    pub fn mark(stage: &'static str) -> bool {
        TRACE.with_borrow_mut(|trace| {
            let Some(t) = trace else { return false };
            if !t.marks.iter().any(|(name, _)| *name == stage) {
                t.marks.push((stage, t.started.elapsed().as_nanos()));
            }
            true
        })
    }
    pub fn finish(layout: std::time::Duration) {
        TRACE.with_borrow_mut(|trace| {
            let Some(t) = trace.take() else { return };
            let elapsed = t.started.elapsed().as_nanos();
            let mut data = format!(
                "main_epoch_ns={}\nfirst_present_ns={}\nlayout_compute_ns={}\n",
                t.epoch,
                elapsed,
                layout.as_nanos()
            );
            for (name, ns) in t.marks {
                data.push_str(&format!("{name}_ns={ns}\n"));
            }
            if let Err(e) = std::fs::write(t.path, data) {
                eprintln!("Ruvue startup trace: {e}");
            }
        });
    }
}
