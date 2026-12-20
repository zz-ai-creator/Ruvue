use super::*;
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PerformanceEntry {
    pub name: String,
    pub entry_type: &'static str,
    pub start_time: f64,
    pub duration: f64,
    pub detail: serde_json::Value,
}
pub(crate) struct PerformanceQueue {
    marks: bool,
    measures: bool,
    pending: VecDeque<Arc<PerformanceEntry>>,
}
pub struct PerformanceObserver {
    window: WebWindow,
    id: u64,
}
impl PerformanceObserver {
    pub fn observe(&self, marks: bool, measures: bool) -> bool {
        self.window
            .subscribe_performance(marks, measures, Some(self.id))
            .is_some()
    }
    pub fn take_records(&self) -> Vec<PerformanceEntry> {
        self.window.take_performance(self.id)
    }
}
impl Drop for PerformanceObserver {
    fn drop(&mut self) {
        self.window
            .host()
            .0
            .lock()
            .unwrap()
            .performance_observers
            .remove(&self.id);
    }
}
impl WebWindow {
    pub fn observe_performance(&self, marks: bool, measures: bool) -> Option<PerformanceObserver> {
        Some(PerformanceObserver {
            window: self.clone(),
            id: self.subscribe_performance(marks, measures, None)?,
        })
    }
    pub(crate) fn subscribe_performance(
        &self,
        marks: bool,
        measures: bool,
        existing: Option<u64>,
    ) -> Option<u64> {
        let host = self.host();
        if !marks && !measures {
            return None;
        }
        let id = existing.unwrap_or_else(|| host.next_subscription());
        let mut s = host.0.lock().unwrap();
        if existing.is_some() {
            let q = s.performance_observers.get_mut(&id)?;
            q.marks = marks;
            q.measures = measures;
            return Some(id);
        }
        if s.performance_observers.len() >= 256 {
            return None;
        }
        s.performance_observers.insert(
            id,
            PerformanceQueue {
                marks,
                measures,
                pending: VecDeque::new(),
            },
        );
        Some(id)
    }
    pub(crate) fn take_performance(&self, id: u64) -> Vec<PerformanceEntry> {
        let host = self.host();
        let mut s = host.0.lock().unwrap();
        let Some(q) = s.performance_observers.get_mut(&id) else {
            return vec![];
        };
        let mut entries = q
            .pending
            .drain(..)
            .map(|entry| (*entry).clone())
            .collect::<Vec<_>>();
        entries.sort_by(|a, b| a.start_time.total_cmp(&b.start_time));
        entries
    }
    pub fn time_origin(&self) -> f64 {
        self.host().0.lock().unwrap().origin.1
    }
    pub fn mark(&self, name: &str) -> PerformanceEntry {
        self.record_mark(name, serde_json::Value::Null)
    }
    pub fn mark_with_detail(
        &self,
        name: &str,
        detail: serde_json::Value,
    ) -> Option<PerformanceEntry> {
        if serde_json::to_vec(&detail).ok()?.len() > WebChanges::MAX_DETAIL {
            return None;
        }
        Some(self.record_mark(name, detail))
    }
    fn record_mark(&self, name: &str, detail: serde_json::Value) -> PerformanceEntry {
        let s = self.host().0.lock().unwrap();
        let start_time = s.origin.elapsed_at(std::time::Instant::now());
        record(
            s,
            PerformanceEntry {
                name: name.into(),
                entry_type: "mark",
                detail,
                start_time,
                duration: 0.,
            },
        )
    }
    pub fn measure(
        &self,
        name: &str,
        start: Option<&str>,
        end: Option<&str>,
    ) -> Option<PerformanceEntry> {
        let s = self.host().0.lock().unwrap();
        let at = |key: &str| {
            s.performance
                .iter()
                .rev()
                .find(|e| e.entry_type == "mark" && e.name == key)
                .map(|e| e.start_time)
        };
        let start_time = match start {
            Some(k) => at(k)?,
            None => 0.,
        };
        let end = match end {
            Some(k) => at(k)?,
            None => s.origin.elapsed_at(std::time::Instant::now()),
        };
        Some(record(
            s,
            PerformanceEntry {
                name: name.into(),
                entry_type: "measure",
                detail: serde_json::Value::Null,
                start_time,
                duration: end - start_time,
            },
        ))
    }
    pub fn clear_marks(&self, name: Option<&str>) {
        self.clear_timing("mark", name)
    }
    pub fn clear_measures(&self, name: Option<&str>) {
        self.clear_timing("measure", name)
    }
    fn clear_timing(&self, kind: &str, name: Option<&str>) {
        self.host()
            .0
            .lock()
            .unwrap()
            .performance
            .retain(|e| e.entry_type != kind || name.is_some_and(|n| n != e.name))
    }
    pub fn get_entries_by_name(&self, name: &str, kind: Option<&str>) -> Vec<PerformanceEntry> {
        self.entries(Some(name), kind)
    }
    pub fn get_entries_by_type(&self, kind: &str) -> Vec<PerformanceEntry> {
        self.entries(None, Some(kind))
    }
    pub fn get_entries(&self) -> Vec<PerformanceEntry> {
        self.entries(None, None)
    }
    fn entries(&self, name: Option<&str>, kind: Option<&str>) -> Vec<PerformanceEntry> {
        let mut entries = self
            .host()
            .0
            .lock()
            .unwrap()
            .performance
            .iter()
            .filter(|e| name.is_none_or(|n| e.name == n) && kind.is_none_or(|k| e.entry_type == k))
            .cloned()
            .collect::<Vec<_>>();
        entries.sort_by(|a, b| a.start_time.total_cmp(&b.start_time));
        entries
    }
}
fn record(mut s: std::sync::MutexGuard<'_, State>, entry: PerformanceEntry) -> PerformanceEntry {
    let was_ready = s.web_ready;
    if s.performance.len() >= 512 {
        s.performance.pop_front();
    }
    let mut shared = None;
    for queue in s.performance_observers.values_mut() {
        let enabled = if entry.entry_type == "mark" {
            queue.marks
        } else {
            queue.measures
        };
        if enabled {
            if queue.pending.len() == 512 {
                queue.pending.pop_front();
            }
            queue.pending.push_back(
                shared
                    .get_or_insert_with(|| Arc::new(entry.clone()))
                    .clone(),
            );
        }
    }
    s.performance.push_back(entry.clone());
    if shared.is_some() {
        s.web_ready |= WebChanges::PERFORMANCE;
    }
    if shared.is_some() && was_ready == 0 {
        let wake = s.wake.clone();
        drop(s);
        if let Some(wake) = wake {
            wake()
        }
    }
    entry
}
#[test]
fn named_timing() {
    let w = Host::default().document().default_view();
    w.mark("a");
    let a = w.mark("a");
    w.mark("b");
    let m = w.measure("work", Some("a"), Some("b")).unwrap();
    assert_eq!(m.start_time, a.start_time);
    assert!(m.duration >= 0.);
    assert_eq!(w.get_entries_by_type("mark").len(), 3);
    w.clear_marks(Some("a"));
    assert!(w.measure("x", Some("a"), None).is_none());
    w.clear_measures(None);
    assert_eq!(w.get_entries().len(), 1);
}

#[test]
fn performance_observers_retain_queued_records_until_drained() {
    let host = Host::default();
    let window = host.document().default_view();
    let observer = window.observe_performance(true, false).unwrap();
    window.mark("a");
    assert!(observer.observe(true, false));
    window.clear_marks(None);
    assert_eq!(host.take_web_ready(), WebChanges::PERFORMANCE);
    assert_eq!(observer.take_records()[0].name, "a");
    assert!(observer.take_records().is_empty());
    window.measure("b", None, None);
    assert_eq!(host.take_web_ready(), 0);
    drop(observer);
    window.mark("c");
    assert_eq!(host.take_web_ready(), 0);
}
