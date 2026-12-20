//! Intersection observations are sampled after layout and delivered on the owning worker.
use super::{ElementRef, Host, SizeIndex};
use crate::tasks::{Notifier, TaskError, Tasks};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::Arc, time::Instant};

#[derive(Clone, Debug)]
pub struct IntersectionOptions {
    thresholds: Vec<f64>,
    margin: [(f32, bool); 4],
}
impl Default for IntersectionOptions {
    fn default() -> Self {
        Self {
            thresholds: vec![0.],
            margin: [(0., false); 4],
        }
    }
}
impl IntersectionOptions {
    /// CSS shorthand in px or %. All percentages resolve against root width.
    pub fn new(mut thresholds: Vec<f64>, margin: &str) -> Option<Self> {
        if thresholds.iter().any(|v| !(0.0..=1.).contains(v)) {
            return None;
        }
        if thresholds.is_empty() {
            thresholds.push(0.)
        }
        thresholds.sort_by(f64::total_cmp);
        let values = margin
            .split_ascii_whitespace()
            .map(|part| {
                let pct = part.ends_with('%');
                let raw = if pct {
                    part.strip_suffix('%')?
                } else {
                    part.strip_suffix("px")?
                };
                let n = raw.parse::<f32>().ok()?;
                (n.is_finite() && !raw.ends_with('.')).then_some((n, pct))
            })
            .collect::<Option<Vec<_>>>()?;
        let margin = match values.as_slice() {
            [a] => [*a; 4],
            [a, b] => [*a, *b, *a, *b],
            [a, b, c] => [*a, *b, *c, *b],
            [a, b, c, d] => [*a, *b, *c, *d],
            _ => return None,
        };
        Some(Self { thresholds, margin })
    }
    pub fn thresholds(&self) -> &[f64] {
        &self.thresholds
    }
    pub fn resolve(&self, width: f32) -> [f32; 4] {
        self.margin
            .map(|(n, pct)| if pct { width * (n / 100.) } else { n })
    }
    pub fn relative(&self) -> bool {
        self.margin.iter().any(|x| x.1)
    }
}

#[derive(Default)]
pub struct IntersectionGeometry {
    pub target_rect: [f32; 4],
    pub root_bounds: [f32; 4],
    pub intersection_rect: Option<[f32; 4]>,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IntersectionObserverEntry {
    #[serde(skip)]
    pub target: u64,
    pub time: f64,
    pub bounding_client_rect: [f32; 4],
    pub root_bounds: [f32; 4],
    pub intersection_rect: [f32; 4],
    pub intersection_ratio: f64,
    pub is_intersecting: bool,
}
impl IntersectionGeometry {
    fn entry(self, target: u64, time: f64) -> IntersectionObserverEntry {
        let area = |r: [f32; 4]| f64::from(r[2]) * f64::from(r[3]);
        let is_intersecting = self.intersection_rect.is_some();
        let intersection_rect = self.intersection_rect.unwrap_or_default();
        let total = area(self.target_rect);
        let intersection_ratio = if total > 0. {
            (area(intersection_rect) / total).clamp(0., 1.)
        } else {
            f64::from(is_intersecting)
        };
        IntersectionObserverEntry {
            target,
            time,
            bounding_client_rect: self.target_rect,
            root_bounds: self.root_bounds,
            intersection_rect,
            intersection_ratio,
            is_intersecting,
        }
    }
}
struct Observation {
    instance: u64,
    last: Option<(usize, bool)>,
}
#[derive(Default)]
struct Subscription {
    root: Option<u64>,
    options: IntersectionOptions,
    targets: Vec<Observation>,
    pending: Vec<IntersectionObserverEntry>,
    removed: Vec<String>,
    scheduled: bool,
    signal: Option<Notifier>,
}
impl Subscription {
    fn observe(&mut self, instance: u64) {
        if !self.targets.iter().any(|t| t.instance == instance) {
            self.targets.push(Observation {
                instance,
                last: None,
            })
        }
    }
    fn sample(
        &mut self,
        time: f64,
        mut measure: impl FnMut(u64, &IntersectionOptions) -> Option<IntersectionGeometry>,
    ) {
        self.targets.retain_mut(|t| {
            let geometry = measure(t.instance, &self.options);
            let mounted = geometry.is_some();
            let entry = geometry.unwrap_or_default().entry(t.instance, time);
            let bucket = self
                .options
                .thresholds
                .partition_point(|v| *v <= entry.intersection_ratio);
            let state = (bucket, entry.is_intersecting);
            if t.last.replace(state) != Some(state) {
                self.pending.push(entry)
            }
            if !mounted && self.signal.is_none() {
                self.removed.push(t.instance.to_string())
            }
            mounted
        })
    }
}
#[derive(Default)]
pub(super) struct Registry {
    available: bool,
    serial: u64,
    observers: BTreeMap<u64, Subscription>,
    origin: Option<Instant>,
}
#[derive(Clone)]
pub struct IntersectionObserver {
    host: Host,
    id: u64,
}
impl IntersectionObserver {
    pub fn observe(&self, target: &ElementRef) -> bool {
        if !Arc::ptr_eq(&self.host.0, &target.host.0) {
            return false;
        }
        let mut s = self.host.0.lock().unwrap();
        if !s.index.iter().any(|m| m.node.instance == target.instance) {
            return false;
        }
        let Some(sub) = s.intersections.observers.get_mut(&self.id) else {
            return false;
        };
        sub.observe(target.instance);
        true
    }
    pub fn unobserve(&self, target: &ElementRef) {
        if Arc::ptr_eq(&self.host.0, &target.host.0)
            && let Some(sub) = self
                .host
                .0
                .lock()
                .unwrap()
                .intersections
                .observers
                .get_mut(&self.id)
        {
            sub.targets.retain(|t| t.instance != target.instance)
        }
    }
    pub fn disconnect(&self) {
        if let Some(sub) = self
            .host
            .0
            .lock()
            .unwrap()
            .intersections
            .observers
            .get_mut(&self.id)
        {
            sub.targets.clear()
        }
    }
    pub fn take_records(&self) -> Vec<IntersectionObserverEntry> {
        self.host
            .0
            .lock()
            .unwrap()
            .intersections
            .observers
            .get_mut(&self.id)
            .map(|s| std::mem::take(&mut s.pending))
            .unwrap_or_default()
    }
}
struct Registration(IntersectionObserver);
impl Drop for Registration {
    fn drop(&mut self) {
        self.0
            .host
            .0
            .lock()
            .unwrap()
            .intersections
            .observers
            .remove(&self.0.id);
    }
}
impl<S> Tasks<S> {
    pub fn intersection_observer(
        &mut self,
        key: &'static str,
        root: Option<&ElementRef>,
        options: IntersectionOptions,
        mut callback: impl FnMut(&mut S, Vec<IntersectionObserverEntry>, &IntersectionObserver)
        + 'static,
    ) -> Result<IntersectionObserver, TaskError> {
        let host = self.host().clone();
        let id = {
            let mut s = host.0.lock().unwrap();
            if !s.intersections.available
                || root.is_some_and(|r| {
                    !Arc::ptr_eq(&host.0, &r.host.0)
                        || !s.index.iter().any(|m| m.node.instance == r.instance)
                })
            {
                return Err(TaskError::Unavailable);
            }
            let r = &mut s.intersections;
            r.serial = r.serial.checked_add(1).ok_or(TaskError::Busy)?;
            r.serial
        };
        let observer = IntersectionObserver {
            host: host.clone(),
            id,
        };
        let registration = Registration(observer.clone());
        let signal = self.on_notify(key, move |state| {
            let observer = &registration.0;
            let entries = observer.take_records();
            if !entries.is_empty() {
                callback(state, entries, observer)
            }
        })?;
        host.0.lock().unwrap().intersections.observers.insert(
            id,
            Subscription {
                signal: Some(signal),
                root: root.map(|r| r.instance),
                options,
                ..Default::default()
            },
        );
        Ok(observer)
    }
}

#[derive(Deserialize)]
struct Options {
    root: Option<String>,
    margin: String,
    thresholds: Vec<f64>,
}
impl Host {
    #[doc(hidden)]
    pub fn enable_intersections(&self) {
        self.0.lock().unwrap().intersections.available = true
    }
    pub(super) fn watch_intersection(
        &self,
        id: &str,
        target: &str,
        options: &str,
    ) -> Option<String> {
        let target = target.parse().ok()?;
        let mut s = self.0.lock().unwrap();
        if !s.intersections.available || !s.index.iter().any(|m| m.node.instance == target) {
            return None;
        }
        let key = if id.is_empty() {
            let args: Options = serde_json::from_str(options).ok()?;
            let root = match args.root {
                None => None,
                Some(token) => {
                    let token = token.parse().ok()?;
                    if !s.index.iter().any(|m| m.node.instance == token) {
                        return None;
                    }
                    Some(token)
                }
            };
            let options = IntersectionOptions::new(args.thresholds, &args.margin)?;
            let r = &mut s.intersections;
            if r.observers.len() >= 1024 {
                return None;
            }
            r.serial = r.serial.checked_add(1)?;
            r.observers.insert(
                r.serial,
                Subscription {
                    root,
                    options,
                    ..Default::default()
                },
            );
            r.serial
        } else {
            id.parse().ok()?
        };
        let sub = s.intersections.observers.get_mut(&key)?;
        if sub.signal.is_some() {
            return None;
        }
        sub.observe(target);
        Some(key.to_string())
    }
    pub(super) fn release_intersection(&self, id: &str, token: &str) -> bool {
        let Ok(key) = id.parse::<u64>() else {
            return false;
        };
        let mut s = self.0.lock().unwrap();
        let map = &mut s.intersections.observers;
        if let Some(sub) = map.get_mut(&key)
            && sub.signal.is_none()
        {
            if token == "dispose" {
                map.remove(&key);
                return false;
            }
            if token.is_empty() {
                sub.targets.clear()
            } else {
                sub.targets
                    .retain(|t| Some(t.instance) != token.parse().ok())
            }
            if sub.targets.is_empty() && sub.pending.is_empty() {
                map.remove(&key);
                return false;
            }
            return true;
        }
        false
    }
    pub(super) fn take_intersections(
        &self,
        id: &str,
    ) -> (Vec<(String, IntersectionObserverEntry)>, Vec<String>) {
        if let Ok(key) = id.parse::<u64>()
            && let Some(sub) = self.0.lock().unwrap().intersections.observers.get_mut(&key)
            && sub.signal.is_none()
        {
            sub.scheduled = false;
            return (
                sub.pending
                    .drain(..)
                    .map(|entry| (entry.target.to_string(), entry))
                    .collect(),
                std::mem::take(&mut sub.removed),
            );
        }
        Default::default()
    }
}
impl<K: Clone + Ord> SizeIndex<K> {
    #[doc(hidden)]
    pub fn sample_intersections<V>(
        &mut self,
        host: &Host,
        nodes: &BTreeMap<K, V>,
        identity: impl Fn(&V) -> u64,
        now: Instant,
        measure: impl Fn(&V, Option<&V>, &IntersectionOptions) -> IntersectionGeometry,
    ) -> (Vec<usize>, Vec<String>) {
        let mut s = host.0.lock().unwrap();
        let r = &mut s.intersections;
        self.refresh(
            r.observers.values().flat_map(|sub| {
                sub.root
                    .into_iter()
                    .chain(sub.targets.iter().map(|t| t.instance))
            }),
            nodes,
            identity,
        );
        if r.observers.is_empty() {
            return Default::default();
        }
        let time = now
            .saturating_duration_since(*r.origin.get_or_insert(now))
            .as_secs_f64()
            * 1000.;
        let mut signals = vec![];
        let mut script = vec![];
        for (&id, sub) in &mut r.observers {
            let root = sub.root.and_then(|id| self.lookup(id, nodes));
            let missing = sub.root.is_some() && root.is_none();
            sub.sample(time, |instance, options| {
                self.lookup(instance, nodes).map(|v| {
                    if missing {
                        Default::default()
                    } else {
                        measure(v, root, options)
                    }
                })
            });
            if sub.pending.is_empty() && sub.removed.is_empty() {
                continue;
            }
            if let Some(signal) = &sub.signal {
                signals.push(signal.clone())
            } else if !sub.scheduled {
                sub.scheduled = true;
                script.push(id.to_string())
            }
        }
        drop(s);
        (
            signals.iter().filter_map(Notifier::reserve_frame).collect(),
            script,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn margins_and_thresholds() {
        let o = IntersectionOptions::new(vec![1., 0.25, 0.25, 0.], "5% -2px 10%").unwrap();
        assert_eq!(o.thresholds(), [0., 0.25, 0.25, 1.]);
        assert_eq!(o.resolve(200.), [10., -2., 20., -2.]);
        for invalid in ["", "0", "auto", "1em", "1px 2% 3px 4px 5px", "NaNpx"] {
            assert!(IntersectionOptions::new(vec![], invalid).is_none())
        }
        for bad in [f64::NAN, -0.01, 1.1] {
            assert!(IntersectionOptions::new(vec![bad], "0px").is_none())
        }
    }
    #[test]
    fn preserve_crossings_even_when_delivery_is_delayed() {
        let mut sub = Subscription {
            options: IntersectionOptions::new(vec![0.5], "0px").unwrap(),
            ..Default::default()
        };
        sub.observe(7);
        sub.observe(7);
        for (time, width) in [None, Some(0.), Some(4.), Some(5.), Some(9.), Some(4.)]
            .into_iter()
            .enumerate()
        {
            sub.sample(time as f64, |_, _| {
                Some(IntersectionGeometry {
                    target_rect: [0., 0., 10., 10.],
                    intersection_rect: width.map(|w| [0., 0., w, 10.]),
                    ..Default::default()
                })
            });
        }
        sub.sample(6., |_, _| None);
        assert_eq!(sub.removed, ["7"]);
        assert!(sub.targets.is_empty());
        assert_eq!(
            sub.pending
                .iter()
                .map(|e| (e.time, e.is_intersecting, e.intersection_ratio))
                .collect::<Vec<_>>(),
            [
                (0., false, 0.),
                (1., true, 0.),
                (3., true, 0.5),
                (5., true, 0.4),
                (6., false, 0.)
            ]
        );
        let zero = IntersectionGeometry {
            intersection_rect: Some([0.; 4]),
            ..Default::default()
        }
        .entry(1, 0.);
        assert_eq!(zero.intersection_ratio, 1.);
    }
}
