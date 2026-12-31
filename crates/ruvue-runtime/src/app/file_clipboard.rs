//! File transfer stays on the native side so paths never pass through JSON.
use super::{Host, WindowCommand};
use std::path::PathBuf;

/// Desktop file list. Writing does not request a cut operation.
#[derive(Debug)]
pub enum FileClipboard {
    Read,
    Write(Vec<PathBuf>),
}

type Reply = Result<Option<Vec<PathBuf>>, String>;

type Completion = Box<dyn FnOnce(Reply) + Send>;
#[derive(Default)]
pub(super) struct Slot {
    completion: Option<Completion>,
    request: Option<FileClipboard>,
    result: Option<Reply>,
}
impl Slot {
    pub(super) fn busy(&self) -> bool {
        self.request.is_some() || self.result.is_some()
    }
}

pub(super) fn valid_paths(paths: &[PathBuf]) -> bool {
    !paths.is_empty()
        && paths.len() <= 4096
        && paths
            .iter()
            .try_fold(0usize, |sum, p| {
                let bytes = p.as_os_str().as_encoded_bytes();
                if bytes.is_empty() || bytes.contains(&0) {
                    return None;
                }
                sum.checked_add(bytes.len())
            })
            .is_some_and(|sum| sum <= 1048576)
}

impl Host {
    /// Queues a request for the desktop UI thread. Only one clipboard request
    /// or unread result can exist per window, shared with text operations.
    pub fn file_clipboard(&self, op: FileClipboard) -> bool {
        self.queue_files(op, None)
    }

    /// Delivers the result once outside the host lock on the UI thread.
    /// Keep the callback short, for example send to a channel and notify Tasks.
    pub fn file_clipboard_with(
        &self,
        op: FileClipboard,
        done: impl FnOnce(Result<Option<Vec<PathBuf>>, String>) + Send + 'static,
    ) -> bool {
        self.queue_files(op, Some(Box::new(done)))
    }

    fn queue_files(&self, op: FileClipboard, done: Option<Completion>) -> bool {
        if matches!(&op,FileClipboard::Write(p) if !valid_paths(p)) {
            return false;
        }
        let mut s = self.0.lock().unwrap();
        if s.processing
            || s.files.busy()
            || s.clipboard.is_some()
            || s.reply.is_some()
            || !s
                .window
                .as_ref()
                .is_some_and(|send| send(WindowCommand::Redraw))
        {
            return false;
        }
        s.files.request = Some(op);
        s.files.completion = done;
        true
    }

    /// Pending, write success, read success, and platform errors are distinct.
    pub fn take_file_clipboard(&self) -> Option<Result<Option<Vec<PathBuf>>, String>> {
        self.0.lock().unwrap().files.result.take()
    }

    #[doc(hidden)]
    pub fn service_file_clipboard(&self, run: impl FnOnce(FileClipboard) -> Reply) {
        let mut s = self.0.lock().unwrap();
        let Some(op) = s.files.request.take() else {
            return;
        };
        s.processing = true;
        drop(s);
        let result = run(op).and_then(|value| match value {
            Some(paths) if !valid_paths(&paths) => Err("Invalid or oversized file list".into()),
            value => Ok(value),
        });
        let mut s = self.0.lock().unwrap();
        s.processing = false;
        if let Some(done) = s.files.completion.take() {
            drop(s);
            done(result);
        } else {
            s.files.result = Some(result);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_paths_and_exclusive_replies() {
        let h = Host::default();
        assert!(!h.file_clipboard(FileClipboard::Read));
        h.connect(|_| true);
        #[cfg(windows)]
        let path = {
            use std::os::windows::ffi::OsStringExt;
            std::ffi::OsString::from_wide(&[65, 0xd800, 66])
        };
        #[cfg(unix)]
        let path = {
            use std::os::unix::ffi::OsStringExt;
            std::ffi::OsString::from_vec(vec![65, 255, 66])
        };
        #[cfg(not(any(windows, unix)))]
        let path = std::ffi::OsString::from("one");
        let paths = vec![PathBuf::from(path), PathBuf::from("资料/文档")];
        assert!(!h.file_clipboard(FileClipboard::Write(vec![])));
        assert!(h.file_clipboard(FileClipboard::Write(paths.clone())));
        assert!(!h.read_text().is_some());
        h.service_file_clipboard(|op| {
            assert!(!h.read_text().is_some());
            assert!(matches!(op, FileClipboard::Write(p) if p==paths));
            Ok(None)
        });
        assert!(!h.file_clipboard(FileClipboard::Read));
        assert_eq!(h.take_file_clipboard(), Some(Ok(None)));
        assert!(h.file_clipboard(FileClipboard::Read));
        h.service_file_clipboard(|_| Ok(Some(paths.clone())));
        assert_eq!(h.take_file_clipboard(), Some(Ok(Some(paths))));
        let reply = h.clone();
        assert!(h.file_clipboard_with(FileClipboard::Read, move |result| {
            assert!(result.is_err());
            assert!(reply.read_text().is_some());
        }));
        h.service_file_clipboard(|_| Err("unavailable".into()));
        assert!(h.take_file_clipboard().is_none());
        assert!(!h.file_clipboard(FileClipboard::Read));
    }
}
