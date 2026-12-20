use super::*;
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PerformanceEntry {
    pub name: String,
    pub entry_type: &'static str,
    pub start_time: f64,
    pub duration: f64,
}
impl WebWindow {
    pub fn time_origin(&self) -> f64 {
        self.host().0.lock().unwrap().origin.1
    }
    pub fn mark(&self, name: &str) -> PerformanceEntry {
        let mut s = self.host().0.lock().unwrap();
        let start_time = s.origin.elapsed_at(std::time::Instant::now());
        record(
            &mut s,
            PerformanceEntry {
                name: name.into(),
                entry_type: "mark",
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
        let mut s = self.host().0.lock().unwrap();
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
            &mut s,
            PerformanceEntry {
                name: name.into(),
                entry_type: "measure",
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
fn record(s: &mut State, entry: PerformanceEntry) -> PerformanceEntry {
    if s.performance.len() >= 512 {
        s.performance.pop_front();
    }
    s.performance.push_back(entry.clone());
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
