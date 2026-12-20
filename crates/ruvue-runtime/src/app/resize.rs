//! Per-window observation. No native handles cross the worker boundary.
use super::{ElementRef, Host};
use crate::tasks::{Notifier, TaskError, Tasks};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ResizeBox {
    #[default]
    ContentBox,
    BorderBox,
    DevicePixelContentBox,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutBoxes {
    /// Padding-relative origin followed by logical content size.
    pub content_rect: [f32; 4],
    pub border_size: [f32; 2],
    pub device_content_size: [u32; 2],
}
impl LayoutBoxes {
    fn size(self, kind: ResizeBox) -> [f64; 2] {
        match kind {
            ResizeBox::ContentBox => [self.content_rect[2].into(), self.content_rect[3].into()],
            ResizeBox::BorderBox => self.border_size.map(f64::from),
            ResizeBox::DevicePixelContentBox => self.device_content_size.map(f64::from),
        }
    }
}

#[derive(Clone, Debug)]
pub struct ResizeObserverEntry {
    pub target: u64,
    pub boxes: LayoutBoxes,
}

struct Observation {
    instance: u64,
    kind: ResizeBox,
    last: [f64; 2],
    pending: Option<LayoutBoxes>,
    removed: bool,
}
#[derive(Default)]
struct Subscription {
    targets: Vec<Observation>,
    scheduled: bool,
    signal: Option<Notifier>,
}
impl Subscription {
    fn observe(&mut self, instance: u64, kind: ResizeBox) {
        self.targets.retain(|x| x.instance != instance);
        self.targets.push(Observation {
            instance,
            kind,
            last: [0.; 2],
            pending: None,
            removed: false,
        });
    }
    fn sample(&mut self, measure: &mut impl FnMut(u64) -> Option<LayoutBoxes>) -> bool {
        let mut changed = false;
        self.targets.retain_mut(|target| {
            let boxes = measure(target.instance);
            target.removed = boxes.is_none();
            let boxes = boxes.unwrap_or_default();
            target.pending = (target.last != boxes.size(target.kind)).then_some(boxes);
            // A script must release its ElementRef even if a hidden target
            // disappears after the zero-size entry was already delivered.
            let retire = target.removed && self.signal.is_none();
            changed |= target.pending.is_some() || retire;
            !target.removed || target.pending.is_some() || retire
        });
        changed
    }
    fn take(&mut self) -> Vec<ResizeObserverEntry> {
        let mut entries = Vec::new();
        self.targets.retain_mut(|target| {
            if let Some(boxes) = target.pending.take() {
                target.last = boxes.size(target.kind);
                entries.push(ResizeObserverEntry {
                    target: target.instance,
                    boxes,
                });
            }
            !target.removed
        });
        entries
    }
}
#[derive(Default)]
pub(super) struct Registry {
    available: bool,
    serial: u64,
    observers: BTreeMap<u64, Subscription>,
}

/// Bound to one component task. Cancelling that task invalidates all clones.
#[derive(Clone)]
pub struct ResizeObserver {
    host: Host,
    id: u64,
}
impl ResizeObserver {
    pub fn observe(&self, target: &ElementRef, kind: ResizeBox) -> bool {
        if !std::sync::Arc::ptr_eq(&self.host.0, &target.host.0) {
            return false;
        }
        let mut s = self.host.0.lock().unwrap();
        if !s.index.iter().any(|m| m.node.instance == target.instance) {
            return false;
        }
        let Some(observer) = s.resize.observers.get_mut(&self.id) else {
            return false;
        };
        observer.observe(target.instance, kind);
        true
    }
    pub fn unobserve(&self, target: &ElementRef) {
        if std::sync::Arc::ptr_eq(&self.host.0, &target.host.0)
            && let Some(sub) = self
                .host
                .0
                .lock()
                .unwrap()
                .resize
                .observers
                .get_mut(&self.id)
        {
            sub.targets.retain(|t| t.instance != target.instance);
        }
    }
    pub fn disconnect(&self) {
        if let Some(sub) = self
            .host
            .0
            .lock()
            .unwrap()
            .resize
            .observers
            .get_mut(&self.id)
        {
            sub.targets.clear();
        }
    }
}
struct Registration(ResizeObserver);
impl Drop for Registration {
    fn drop(&mut self) {
        self.0
            .host
            .0
            .lock()
            .unwrap()
            .resize
            .observers
            .remove(&self.0.id);
    }
}
impl<S> Tasks<S> {
    /// Register a frame-driven observer, replacing any task with the same key.
    /// Entries follow observation order. Only the selected box triggers delivery.
    /// Cancelling the task drops pending entries and invalidates the observer.
    pub fn resize_observer(
        &mut self,
        key: &'static str,
        mut callback: impl FnMut(&mut S, Vec<ResizeObserverEntry>, &ResizeObserver) + 'static,
    ) -> Result<ResizeObserver, TaskError> {
        let host = self.host().clone();
        let id = {
            let mut state = host.0.lock().unwrap();
            let r = &mut state.resize;
            if !r.available {
                return Err(TaskError::Unavailable);
            }
            r.serial = r.serial.checked_add(1).ok_or(TaskError::Busy)?;
            r.serial
        };
        let observer = ResizeObserver {
            host: host.clone(),
            id,
        };
        let registration = Registration(observer.clone());
        let signal = self.on_notify(key, move |state| {
            let observer = &registration.0;
            let entries = observer
                .host
                .0
                .lock()
                .unwrap()
                .resize
                .observers
                .get_mut(&id)
                .map(Subscription::take)
                .unwrap_or_default();
            if !entries.is_empty() {
                callback(state, entries, observer)
            }
        })?;
        host.0.lock().unwrap().resize.observers.insert(
            id,
            Subscription {
                targets: Vec::new(),
                signal: Some(signal),
                scheduled: false,
            },
        );
        Ok(observer)
    }
}
impl Host {
    #[doc(hidden)]
    pub fn enable_layout_boxes(&self) {
        self.0.lock().unwrap().resize.available = true;
    }
    #[doc(hidden)]
    pub fn observing_size(&self) -> bool {
        self.0
            .lock()
            .unwrap()
            .resize
            .observers
            .values()
            .any(|s| !s.targets.is_empty())
    }
    /// None means unmounted. A hidden mounted node has zero boxes.
    #[doc(hidden)]
    pub fn sample_sizes(
        &self,
        measure: impl FnMut(u64) -> Option<LayoutBoxes>,
    ) -> (Vec<usize>, Vec<String>) {
        Self::sample_locked(self.0.lock().unwrap(), measure)
    }
    fn sample_locked(
        mut s: std::sync::MutexGuard<'_, super::State>,
        mut measure: impl FnMut(u64) -> Option<LayoutBoxes>,
    ) -> (Vec<usize>, Vec<String>) {
        let mut script = Vec::new();
        let mut signals = Vec::new();
        {
            for (&id, sub) in &mut s.resize.observers {
                if !sub.sample(&mut measure) {
                    continue;
                }
                if let Some(signal) = &sub.signal {
                    signals.push(signal.clone());
                } else if !sub.scheduled {
                    sub.scheduled = true;
                    script.push(id.to_string());
                }
            }
        }
        drop(s);
        (
            signals.iter().filter_map(Notifier::reserve_frame).collect(),
            script,
        )
    }
}
impl Host {
    pub(super) fn observe_size(&self, id: &str, target: &str, kind: &str) -> Option<String> {
        let kind = match kind {
            "content-box" => ResizeBox::ContentBox,
            "border-box" => ResizeBox::BorderBox,
            "device-pixel-content-box" => ResizeBox::DevicePixelContentBox,
            _ => return None,
        };
        let target = target.parse().ok()?;
        let mut s = self.0.lock().unwrap();
        if !s.resize.available || !s.index.iter().any(|m| m.node.instance == target) {
            return None;
        }
        let r = &mut s.resize;
        let key = if id.is_empty() {
            if r.observers.len() >= 1024 {
                return None;
            }
            r.serial = r.serial.checked_add(1)?;
            r.observers.insert(r.serial, Subscription::default());
            r.serial
        } else {
            id.parse().ok()?
        };
        let sub = r.observers.get_mut(&key)?;
        if sub.signal.is_some() {
            return None;
        }
        sub.observe(target, kind);
        Some(key.to_string())
    }
    pub(super) fn release_size(&self, id: &str, target: Option<&str>) {
        let Ok(key) = id.parse::<u64>() else { return };
        let mut s = self.0.lock().unwrap();
        if let Some(sub) = s.resize.observers.get_mut(&key)
            && sub.signal.is_none()
        {
            if let Some(target) = target {
                sub.targets
                    .retain(|t| Some(t.instance) != target.parse().ok());
            } else {
                s.resize.observers.remove(&key);
            }
        }
    }
    pub(super) fn take_sizes(&self, id: &str) -> (Vec<(String, LayoutBoxes)>, Vec<String>) {
        let mut s = self.0.lock().unwrap();
        if let Ok(key) = id.parse::<u64>()
            && let Some(sub) = s.resize.observers.get_mut(&key)
            && sub.signal.is_none()
        {
            sub.scheduled = false;
            let removed = sub
                .targets
                .iter()
                .filter(|t| t.removed)
                .map(|t| t.instance.to_string())
                .collect();
            (
                sub.take()
                    .into_iter()
                    .map(|entry| (entry.target.to_string(), entry.boxes))
                    .collect(),
                removed,
            )
        } else {
            Default::default()
        }
    }
}

/// Stores keys only for observed mounts. Never retain a native handle across layout.
#[doc(hidden)]
pub struct SizeIndex<K>(BTreeMap<u64, (Option<K>, bool)>);
impl<K> Default for SizeIndex<K> {
    fn default() -> Self {
        Self(BTreeMap::new())
    }
}
impl<K: Clone + Ord> SizeIndex<K> {
    pub(super) fn refresh<V>(
        &mut self,
        ids: impl Iterator<Item = u64>,
        nodes: &BTreeMap<K, V>,
        identity: impl Fn(&V) -> u64,
    ) {
        let mut missing = 0;
        for instance in ids {
            let (key, active) = self.0.entry(instance).or_default();
            if *active {
                continue;
            }
            *active = true;
            if !key
                .as_ref()
                .and_then(|k| nodes.get(k))
                .is_some_and(|v| identity(v) == instance)
            {
                *key = None;
                missing += 1;
            }
        }
        self.0.retain(|_, (_, active)| std::mem::take(active));
        if self.0.is_empty() {
            return;
        }
        if missing != 0 {
            for (key, node) in nodes {
                if let Some((slot, _)) = self.0.get_mut(&identity(node))
                    && slot.is_none()
                {
                    *slot = Some(key.clone());
                    missing -= 1;
                    if missing == 0 {
                        break;
                    }
                }
            }
        }
    }
    pub(super) fn lookup<'a, V>(&self, id: u64, nodes: &'a BTreeMap<K, V>) -> Option<&'a V> {
        nodes.get(self.0.get(&id)?.0.as_ref()?)
    }
    pub fn sample<V>(
        &mut self,
        host: &Host,
        nodes: &BTreeMap<K, V>,
        identity: impl Fn(&V) -> u64,
        measure: impl Fn(&V) -> LayoutBoxes,
    ) -> (Vec<usize>, Vec<String>) {
        let s = host.0.lock().unwrap();
        self.refresh(
            s.resize
                .observers
                .values()
                .flat_map(|sub| sub.targets.iter().map(|t| t.instance)),
            nodes,
            identity,
        );
        if self.0.is_empty() {
            return Default::default();
        }
        Host::sample_locked(s, |id| {
            let key = self.0.get(&id)?.0.as_ref()?;
            Some(measure(nodes.get(key)?))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{Element, MountedElement, Viewport};
    #[test]
    fn index_follows_instance_across_key_changes_and_drops_replacements() {
        let host = Host::default();
        host.enable_layout_boxes();
        host.publish_frame(
            Viewport::default(),
            Default::default(),
            vec![MountedElement {
                id: "box".into(),
                node: Element {
                    instance: 9,
                    ..Default::default()
                },
                parents: vec![],
            }],
        );
        let id = host.observe_size("", "9", "content-box").unwrap();
        let mut index = SizeIndex::default();
        let mut nodes = BTreeMap::from([(1, (9, 12.)), (2, (10, 20.))]);
        let mut sample = |map: &BTreeMap<u32, (u64, f32)>| {
            index.sample(
                &host,
                map,
                |v| v.0,
                |v| LayoutBoxes {
                    content_rect: [0., 0., v.1, 1.],
                    ..Default::default()
                },
            );
            host.take_sizes(&id)
                .0
                .into_iter()
                .map(|(_, b)| b.content_rect[2])
                .collect::<Vec<_>>()
        };
        assert_eq!(sample(&nodes), [12.]);
        nodes.insert(1, (10, 21.));
        nodes.insert(2, (9, 12.));
        assert!(sample(&nodes).is_empty());
        nodes.insert(2, (9, 18.));
        assert_eq!(sample(&nodes), [18.]);
        nodes.insert(2, (11, 40.));
        assert_eq!(sample(&nodes), [0.]);
        assert!(sample(&nodes).is_empty());
        assert!(index.0.is_empty());
    }
    #[test]
    fn observer_cleanup_is_independent_of_the_last_visible_size() {
        let host = Host::default();
        let item = MountedElement {
            id: "box".into(),
            node: Element {
                instance: 4,
                ..Default::default()
            },
            parents: vec![],
        };
        host.publish_frame(Viewport::default(), Default::default(), vec![item]);
        assert!(host.observe_size("", "4", "border-box").is_none());
        host.enable_layout_boxes();
        assert!(host.observe_size("", "4", "content").is_none());
        let id = host.observe_size("", "4", "border-box").unwrap();
        let visible = LayoutBoxes {
            border_size: [5., 4.],
            ..Default::default()
        };
        assert_eq!(
            host.sample_sizes(|_| Some(visible)).1,
            std::slice::from_ref(&id)
        );
        assert!(host.sample_sizes(|_| Some(visible)).1.is_empty());
        assert_eq!(host.take_sizes(&id).0[0].1, visible);
        let padding = LayoutBoxes {
            content_rect: [1., 1., 3., 2.],
            ..visible
        };
        assert!(host.sample_sizes(|_| Some(padding)).1.is_empty());
        assert_eq!(
            host.sample_sizes(|_| Some(LayoutBoxes::default())).1,
            std::slice::from_ref(&id)
        );
        assert_eq!(host.take_sizes(&id).0[0].1, LayoutBoxes::default());
        assert_eq!(host.sample_sizes(|_| None).1, std::slice::from_ref(&id));
        assert_eq!(host.take_sizes(&id), (vec![], vec!["4".to_owned()]));
        assert!(!host.observing_size());
        host.release_size(&id, None);
        assert!(host.observe_size(&id, "4", "border-box").is_none());
    }
}
