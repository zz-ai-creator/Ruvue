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
    [Component, Native, Style, Image, Font]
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
    // Versions survive a rejected candidate. Accept only clears the pending bit.
    versions: BTreeMap<PathBuf, u64>,
    serial: u64,
    pub resources_pending: bool,
    pub rescan: bool,
}

impl Inputs {
    pub fn new(sources: &[PathBuf], indexes: &[PathBuf]) -> Self {
        Self {
            sources: sources.iter().cloned().collect(),
            indexes: indexes.iter().cloned().collect(),
            seen: BTreeMap::new(),
            versions: BTreeMap::new(),
            serial: 0,
            resources_pending: false,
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
            let old = self.seen.insert(path.clone(), digest);
            if old == Some(digest) {
                continue;
            }
            if old.is_some() && matches!(kind(path), Some(ResourceKind::Image | ResourceKind::Font))
            {
                self.serial += 1;
                self.versions.insert(path.clone(), self.serial);
                self.resources_pending = true;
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
                    Some(Image) => "image",
                    Some(Font) => "font",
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
    // A path can disappear from the dependency set while its previous decoded
    // bitmap remains in the worker LRU. Give a reintroduced file a fresh key
    // before its first read, even if no watcher observed its intervening edits.
    pub fn stage_resources(&mut self, sources: &[PathBuf]) {
        self.versions.retain(|path, _| self.sources.contains(path));
        for path in sources {
            if !self.sources.contains(path)
                && matches!(kind(path), Some(ResourceKind::Image | ResourceKind::Font))
            {
                self.serial += 1;
                self.versions.insert(path.clone(), self.serial);
                self.resources_pending = true;
            }
        }
    }
    pub fn version_resources(&self, view: &mut serde_json::Value) {
        if self.versions.is_empty() {
            return;
        }
        for node in view
            .get_mut("nodes")
            .and_then(|v| v.as_array_mut())
            .into_iter()
            .flatten()
        {
            if let Some(fonts) = node
                .get_mut("bindings")
                .and_then(|v| v.get_mut("fonts"))
                .and_then(|v| v.as_array_mut())
            {
                for font in fonts
                    .iter_mut()
                    .flat_map(|face| face["files"].as_array_mut().into_iter().flatten())
                {
                    if let Some(path) = font["path"].as_str()
                        && let Some(version) = self.versions.get(Path::new(path))
                        && let Some(key) = font["key"].as_str()
                    {
                        font["key"] = format!("{version}\0{key}").into();
                    }
                }
            }
            for name in ["image", "background_image"] {
                let Some(paths) = node
                    .get_mut("bindings")
                    .and_then(|v| v.get_mut(name))
                    .and_then(|v| v.get_mut("paths"))
                    .and_then(|v| v.as_object_mut())
                else {
                    continue;
                };
                for pair in paths.values_mut() {
                    if let Some(path) = pair[1].as_str()
                        && let Some(version) = self.versions.get(Path::new(path))
                        && let Some(key) = pair[0].as_str()
                    {
                        pair[0] = format!("{version}\0{key}").into();
                    }
                }
            }
        }
    }
    pub fn retry_indexes(&mut self) {
        self.seen.retain(|path, _| !self.indexes.contains(path));
    }
    // Re-scan newly discovered paths before sleeping. A save could have
    // arrived between resolution and the host's reply.
    pub fn accept(&mut self, sources: &[PathBuf], queued: bool) {
        self.resources_pending = false;
        self.sources = sources.iter().cloned().collect();
        self.versions.retain(|p, _| self.sources.contains(p));
        self.seen
            .retain(|p, _| self.sources.contains(p) || self.indexes.contains(p));
        self.rescan = queued || self.sources.iter().any(|p| !self.seen.contains_key(p));
    }
}

#[test]
fn same_path_font_edit_versions_only_local_sources() {
    let file = std::env::temp_dir().join(format!("ruvue-watch-{}.ttf", std::process::id()));
    fs::write(&file, [1]).unwrap();
    let mut inputs = Inputs::new(std::slice::from_ref(&file), &[]);
    inputs.scan(false).unwrap();
    fs::write(&file, [2]).unwrap();
    inputs.scan(false).unwrap();
    assert!(inputs.resources_pending);
    let mut view = serde_json::json!({"nodes":[{"bindings":{"fonts":[{"files":[{"path":file,"key":"@assets/a.ttf"},{"path":null,"key":"https://example.org/a.ttf"}]}]}}]});
    inputs.version_resources(&mut view);
    assert_ne!(
        view["nodes"][0]["bindings"]["fonts"][0]["files"][0]["key"],
        "@assets/a.ttf"
    );
    assert_eq!(
        view["nodes"][0]["bindings"]["fonts"][0]["files"][1]["key"],
        "https://example.org/a.ttf"
    );
    fs::remove_file(file).unwrap();
}

#[test]
fn same_path_image_edit_survives_retry_and_versions_both_bindings() {
    let file = std::env::temp_dir().join(format!("ruvue-watch-{}.png", std::process::id()));
    fs::write(&file, [1]).unwrap();
    let paths = std::slice::from_ref(&file);
    let mut inputs = Inputs::new(paths, &[]);
    inputs.scan(false).unwrap();
    assert!(!inputs.resources_pending);
    fs::write(&file, [2]).unwrap();
    inputs.scan(false).unwrap();
    inputs.scan(true).unwrap();
    assert!(inputs.resources_pending);
    let binding = serde_json::json!({"paths":{"a":["id",file]}});
    let original =
        serde_json::json!({"nodes":[{"bindings":{"image":binding,"background_image":binding}}]});
    let mut view = original.clone();
    inputs.version_resources(&mut view);
    let links = &view["nodes"][0]["bindings"];
    assert_ne!(links["image"], binding);
    assert_eq!(links["image"], links["background_image"]);
    inputs.accept(paths, false);
    assert!(!inputs.resources_pending);
    let mut later = original;
    inputs.version_resources(&mut later);
    assert_eq!(view, later);
    inputs.accept(&[], false);
    inputs.stage_resources(paths);
    let mut restored = serde_json::json!({"nodes":[{"bindings":{"image":binding}}]});
    inputs.version_resources(&mut restored);
    assert_ne!(restored["nodes"][0]["bindings"]["image"], links["image"]);
    assert_ne!(restored["nodes"][0]["bindings"]["image"], binding);
    fs::remove_file(file).unwrap();
}

#[test]
fn edits_and_missing_dependencies() {
    let root = std::env::temp_dir().join(format!("ruvue-watch-inputs-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let css = root.join("a.css");
    let index = root.join("Cargo.toml");
    let native = root.join("leaf.rs");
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
    inputs.accept(std::slice::from_ref(&native), false);
    assert!(inputs.rescan && inputs.scan(false).unwrap().reset);
    fs::write(&css, "ignored").unwrap();
    assert!(inputs.scan(false).is_none());
    fs::write(&native, "new").unwrap();
    assert!(inputs.scan(false).unwrap().causes.contains("native"));
    for path in [css, index, native] {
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
