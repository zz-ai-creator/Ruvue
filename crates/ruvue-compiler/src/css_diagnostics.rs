//! Scoped capture for synchronous frontend and backend CSS diagnostics.
use std::{
    cell::RefCell,
    collections::BTreeSet,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Warning {
    pub file: PathBuf,
    pub byte: usize,
    pub message: String,
}

thread_local! {
    static CAPTURE: RefCell<Option<BTreeSet<Warning>>> = const { RefCell::new(None) };
}

/// Preserve the human-readable diagnostic for existing callers and CSS regression tools.
pub fn warn(path: &Path, byte: usize, message: String) {
    CAPTURE.with_borrow_mut(|slot| {
        if let Some(warnings) = slot
            && !warnings.insert(Warning {
                file: path.to_owned(),
                byte,
                message: message.clone(),
            })
        {
            return;
        }
        eprintln!("warning: {}:{byte}: {message}", path.display());
    });
}

struct Guard(Option<BTreeSet<Warning>>);
impl Drop for Guard {
    fn drop(&mut self) {
        CAPTURE.replace(self.0.take());
    }
}

/// A standalone lowering pass can visit the same declaration in many states.
/// Join an existing CLI capture without replacing its diagnostics.
pub fn batch() -> Option<impl Drop> {
    CAPTURE.with_borrow_mut(|slot| {
        if slot.is_some() {
            return None;
        }
        *slot = Some(BTreeSet::new());
        Some(Guard(None))
    })
}

/// Nested checks own their warnings. Restore the outer scope even after unwinding.
pub fn capture<T>(run: impl FnOnce() -> T) -> (T, BTreeSet<Warning>) {
    let _guard = Guard(CAPTURE.replace(Some(BTreeSet::new())));
    let result = run();
    (result, CAPTURE.take().unwrap())
}
