//! Content invalidation for the live entry and its transitive inputs.
use ruvue_compiler::ResourceKind;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

fn kind(path: &Path) -> Option<ResourceKind> {
    use ResourceKind::*;
    [Component, Script, Native, Style, Image]
        .into_iter()
        .find(|kind| kind.accepts(path))
}

fn relevant(path: &Path, indexes: &[PathBuf]) -> bool {
    indexes.iter().any(|p| p == path) || path.is_dir() || kind(path).is_some()
}

#[derive(Default, serde::Serialize)]
pub(super) struct Changes {
    pub indexes: bool,
    pub reset: bool,
    pub causes: BTreeSet<&'static str>,
}

pub(super) struct Inputs {
    sources: BTreeSet<PathBuf>,
    indexes: BTreeSet<PathBuf>,
    seen: BTreeMap<PathBuf, Option<[u8; 32]>>,
    pub rescan: bool,
}

impl Inputs {
    pub fn new(sources: &[PathBuf], indexes: &[PathBuf]) -> Self {
        Self {
            sources: sources.iter().cloned().collect(),
            indexes: indexes.iter().cloned().collect(),
            seen: BTreeMap::new(),
            rescan: true,
        }
    }
    // A truncate/write/close or atomic rename may deliver several notifications.
    // Wait only after a wake, never on an idle timer; bound the burst so a
    // continuous stream cannot starve compilation.
    pub fn wait(
        &self,
        events: &std::sync::mpsc::Receiver<()>,
    ) -> Result<(), std::sync::mpsc::RecvError> {
        use std::time::{Duration, Instant};
        if !self.rescan {
            events.recv()?;
            let end = Instant::now() + Duration::from_millis(12);
            while let Some(left) = end.checked_duration_since(Instant::now()) {
                if events
                    .recv_timeout(left.min(Duration::from_millis(2)))
                    .is_err()
                {
                    break;
                }
            }
        }
        Ok(())
    }
    pub fn scan(&mut self, retry: bool) -> Option<Changes> {
        let mut changes = Changes::default();
        for path in self.sources.union(&self.indexes) {
            let digest = fs::read(path).ok().map(|b| Sha256::digest(b).into());
            if self.seen.insert(path.clone(), digest) == Some(digest) {
                continue;
            }
            let reason = if self.indexes.contains(path) {
                changes.indexes = true;
                changes.reset = true;
                "index"
            } else {
                use ResourceKind::*;
                match kind(path) {
                    Some(Style) => "style",
                    Some(Component) => "component",
                    Some(Script) => "script",
                    Some(Image) => "image",
                    Some(Native) => {
                        changes.reset = true;
                        "native"
                    }
                    None => {
                        changes.reset = true;
                        "unknown"
                    }
                }
            };
            changes.reset |= digest.is_none();
            changes.causes.insert(reason);
        }
        self.rescan = false;
        if retry {
            changes.indexes |= !self.indexes.is_empty();
            changes.causes.insert("retry");
            changes.reset = true;
        }
        (!changes.causes.is_empty()).then_some(changes)
    }
    pub fn retry_indexes(&mut self) {
        self.seen.retain(|path, _| !self.indexes.contains(path));
    }
    // Re-scan newly discovered paths before sleeping. A save could have
    // arrived between resolution and the host's reply.
    pub fn accept(&mut self, sources: &[PathBuf], queued: bool) {
        self.sources = sources.iter().cloned().collect();
        self.seen
            .retain(|p, _| self.sources.contains(p) || self.indexes.contains(p));
        self.rescan = queued || self.sources.iter().any(|p| !self.seen.contains_key(p));
    }
}

#[test]
fn edits_and_missing_dependencies() {
    let root = std::env::temp_dir().join(format!("ruvue-watch-inputs-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let css = root.join("a.css");
    let index = root.join("index.ts");
    let script = root.join("leaf.js");
    fs::write(&css, "a").unwrap();
    fs::write(&index, "x").unwrap();
    let mut inputs = Inputs::new(&[css.clone(), css.clone()], std::slice::from_ref(&index));
    assert!(inputs.scan(false).unwrap().indexes);
    assert!(inputs.scan(false).is_none());
    fs::write(&css, "b").unwrap();
    let change = inputs.scan(false).unwrap();
    assert!(!change.reset && change.causes.contains("style"));
    fs::write(&css, "b").unwrap();
    assert!(inputs.scan(false).is_none());
    fs::remove_file(&css).unwrap();
    assert!(inputs.scan(false).unwrap().reset);
    fs::write(&css, "a").unwrap();
    assert!(inputs.scan(false).unwrap().causes.contains("style"));
    inputs.retry_indexes();
    assert!(inputs.scan(true).unwrap().indexes);
    inputs.accept(std::slice::from_ref(&script), false);
    assert!(inputs.rescan && inputs.scan(false).unwrap().reset);
    fs::write(&css, "ignored").unwrap();
    assert!(inputs.scan(false).is_none());
    fs::write(&script, "new").unwrap();
    assert!(inputs.scan(false).unwrap().causes.contains("script"));
    for path in [css, index, script] {
        fs::remove_file(path).unwrap();
    }
    fs::remove_dir(root).unwrap();
}

pub(super) fn wakes(event: &notify::Event, indexes: &[PathBuf]) -> bool {
    use notify::{EventKind, event::ModifyKind};
    // A vanished directory is no longer identifiable via Path::is_dir.
    event.need_rescan()
        || match event.kind {
            EventKind::Access(_) => false,
            EventKind::Remove(_) | EventKind::Modify(ModifyKind::Name(_)) | EventKind::Any => true,
            _ => event.paths.is_empty() || event.paths.iter().any(|p| relevant(p, indexes)),
        }
}

#[test]
fn vanished_directory_wakes_and_queued_revert_is_rechecked() {
    use notify::{
        Event, EventKind,
        event::{ModifyKind, RemoveKind, RenameMode},
    };
    let missing = std::env::temp_dir().join(format!("rv-missing-watch-{}", std::process::id()));
    for kind in [
        EventKind::Remove(RemoveKind::Folder),
        EventKind::Modify(ModifyKind::Name(RenameMode::From)),
    ] {
        assert!(wakes(&Event::new(kind).add_path(missing.clone()), &[]));
    }
    let file = missing.with_extension("css");
    fs::write(&file, "a").unwrap();
    let mut tracked = Inputs::new(std::slice::from_ref(&file), &[]);
    assert!(tracked.scan(false).is_some());
    fs::write(&file, "b").unwrap();
    fs::write(&file, "a").unwrap();
    tracked.accept(std::slice::from_ref(&file), true);
    assert!(tracked.rescan);
    assert!(tracked.scan(true).unwrap().reset);
    assert!(tracked.scan(false).is_none());
    fs::remove_file(file).unwrap();
}
