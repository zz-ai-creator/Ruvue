use super::*;

#[doc(hidden)]
#[derive(PartialEq)]
pub struct MountedElement {
    pub id: String,
    pub is_alias: bool,
    pub node: Element,
    pub parents: Vec<u64>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(tag = "status", content = "value", rename_all = "camelCase")]
pub enum Reply {
    Data(serde_json::Value),
    Applied,
    Unchanged,
    Rejected,
    Cancelled,
    Unsupported,
    Point([f32; 2]),
    Metrics([f32; 3]),
    Text(String),
}

/// A reference pins one mount, never the next occupant of the same ID.
#[derive(Clone)]
pub struct ElementRef {
    host: Host,
    pub(super) id: String,
    instance: u64,
}
impl ElementRef {
    pub fn instance(&self) -> u64 {
        self.instance
    }
    pub fn snapshot(&self) -> Option<Element> {
        self.host.lookup(&self.id, &self.instance.to_string())
    }
    pub fn children(&self, id: &str) -> Vec<Self> {
        self.host.elements(id, Some(self.instance))
    }
    pub fn request(&self, action: Action) -> Option<u64> {
        self.host
            .enqueue(&self.id, Some(self.instance), action, true)
    }
    pub fn listen(&self, listener: Listener) -> Option<u64> {
        self.request(Action::Listen(listener))
    }
    pub fn draw(&self, batch: Vec<Draw>) -> Option<u64> {
        self.request(Action::Drawing(batch))
    }
    pub fn paint(&self, batch: Vec<Paint>) -> Option<u64> {
        self.request(Action::Canvas(batch))
    }
    pub fn animate(&self, animation: Animation) -> Option<u64> {
        self.request(Action::Motion(Motion::Play(animation)))
    }
    pub fn collection(&self, cmd: super::Collection) -> Option<u64> {
        self.request(Action::Collection(cmd))
    }
    pub fn profile(&self, enable: bool) -> Option<u64> {
        self.request(Action::Profile(enable))
    }
    pub fn report(&self) -> Option<u64> {
        self.request(Action::Report)
    }
    pub fn next_frame(&self) -> Option<u64> {
        self.request(Action::NextFrame)
    }
    pub fn focus(&self) -> Option<u64> {
        self.request(Action::Focus)
    }
    /// Queue an absolute logical position for this mounted instance.
    pub fn scroll_to(&self, x: f64, y: f64) -> Option<u64> {
        self.request(Action::Scroll([x, y]))
    }
    /// Queue a relative movement in logical units.
    pub fn scroll_by(&self, x: f64, y: f64) -> Option<u64> {
        self.request(Action::ScrollBy([x, y]))
    }
    /// Queue exact UTF-16 offsets. The editor rejects invalid boundaries.
    pub fn queue_selection(&self, anchor: usize, focus: usize) -> Option<u64> {
        self.request(Action::Select([anchor, focus]))
    }
    /// Seek a keyed list in its current ordering.
    pub fn scroll_to_key(&self, key: u32) -> Option<u64> {
        self.collection(super::Collection::Seek(key))
    }
    /// Seek a zero-based row in a keyed list.
    pub fn scroll_to_index(&self, index: usize) -> Option<u64> {
        self.collection(super::Collection::SeekIndex(index))
    }
    pub fn reveal(&self) -> Option<u64> {
        self.request(Action::Reveal)
    }
}

/// A pull subscription. Changes coalesce until consumed by the next handler.
pub struct Changes<T> {
    last: Option<Option<T>>,
}
impl<T: PartialEq + Clone> Changes<T> {
    pub fn poll(&mut self, current: Option<T>) -> Option<Option<T>> {
        if self.last.as_ref() == Some(&current) {
            return None;
        }
        self.last = Some(current.clone());
        Some(current)
    }
}
impl<T> Default for Changes<T> {
    fn default() -> Self {
        Self { last: None }
    }
}

/// Read-only queries against the latest published mount index. No layout flush.
pub struct MountedDocument(Host);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnsupportedSelector;

impl MountedDocument {
    fn matches(&self, id: &str, limit: usize) -> Vec<ElementRef> {
        if id.is_empty() {
            return vec![];
        }
        self.0
            .0
            .lock()
            .unwrap()
            .index
            .iter()
            .filter(|m| !m.is_alias && m.id == id)
            .take(limit)
            .map(|m| ElementRef {
                host: self.0.clone(),
                id: m.id.clone(),
                instance: m.node.instance,
            })
            .collect()
    }

    pub fn get_element_by_id(&self, id: &str) -> Option<ElementRef> {
        self.matches(id, 1).pop()
    }

    /// Only simple, unescaped ASCII ID selectors are supported.
    fn selector_id(selector: &str) -> Result<&str, UnsupportedSelector> {
        let id = selector
            .trim_matches([' ', '\t', '\n', '\r', '\x0c'])
            .strip_prefix('#')
            .ok_or(UnsupportedSelector)?;
        if !id.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
            || !id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
        {
            return Err(UnsupportedSelector);
        }
        Ok(id)
    }

    pub fn query_selector(
        &self,
        selector: &str,
    ) -> Result<Option<ElementRef>, UnsupportedSelector> {
        Ok(self.get_element_by_id(Self::selector_id(selector)?))
    }

    pub fn query_selector_all(
        &self,
        selector: &str,
    ) -> Result<Vec<ElementRef>, UnsupportedSelector> {
        Ok(self.matches(Self::selector_id(selector)?, usize::MAX))
    }
}

impl Host {
    pub fn mounted_document(&self) -> MountedDocument {
        self.track();
        MountedDocument(self.clone())
    }

    pub fn revision(&self) -> u64 {
        self.0.lock().unwrap().revision
    }
    pub fn elements(&self, id: &str, scope: Option<u64>) -> Vec<ElementRef> {
        let s = self.0.lock().unwrap();
        s.index
            .iter()
            .filter(|m| m.id == id && scope.is_none_or(|i| m.parents.contains(&i)))
            .map(|m| ElementRef {
                host: self.clone(),
                id: id.to_owned(),
                instance: m.node.instance,
            })
            .collect()
    }
    pub fn reference(&self, id: &str) -> Option<ElementRef> {
        let s = self.0.lock().unwrap();
        Some(ElementRef {
            host: self.clone(),
            id: id.to_owned(),
            instance: s.nodes.get(id)?.instance,
        })
    }
    pub(super) fn lookup(&self, id: &str, token: &str) -> Option<Element> {
        let i = token.parse::<u64>().ok()?;
        self.0
            .lock()
            .unwrap()
            .index
            .iter()
            .find(|m| m.node.instance == i && m.id == id)
            .map(|m| m.node.clone())
    }
    #[doc(hidden)]
    pub fn finish(&self, ticket: u64, reply: Reply) {
        if ticket == 0 {
            return;
        }
        let mut s = self.0.lock().unwrap();
        s.results.insert(ticket, reply);
        if s.results.len() > 256 {
            s.results.pop_first();
        }
    }
    /// One consumer per ticket. Missing and evicted tickets return None.
    pub fn take_result(&self, ticket: u64) -> Option<Reply> {
        self.0.lock().unwrap().results.remove(&ticket)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(i: u64, parent: u64) -> MountedElement {
        MountedElement {
            id: "item".into(),
            is_alias: false,
            parents: vec![parent],
            node: Element {
                instance: i,
                ..Default::default()
            },
        }
    }
    #[test]
    fn mounted_queries() {
        let host = Host::default();
        let doc = host.mounted_document();
        assert!(host.tracking());
        assert!(doc.get_element_by_id("item").is_none());
        let mut alias = row(1, 0);
        alias.is_alias = true;
        host.publish_frame(
            Viewport::default(),
            BTreeMap::new(),
            vec![alias, row(9, 0), row(2, 0)],
        );
        assert_eq!(doc.get_element_by_id("item").unwrap().instance(), 9);
        assert_eq!(
            doc.query_selector(" #item ").unwrap().unwrap().instance(),
            9
        );
        for invalid in ["#", "div", "#item.x", "#1", "[id]", "#item, #item"] {
            assert!(doc.query_selector_all(invalid).is_err());
        }
        let args = ["mountedQuery", "all", "#item"].map(|v| crate::Value::String(v.into()));
        let crate::Value::String(reply) = host.dispatch(&args, false).unwrap() else {
            panic!()
        };
        assert_eq!(reply, r#"[["item","9"],["item","2"]]"#);
        let refs = doc.query_selector_all("#item").unwrap();
        assert_eq!(
            refs.iter().map(ElementRef::instance).collect::<Vec<_>>(),
            [9, 2]
        );
        host.publish_frame(Viewport::default(), BTreeMap::new(), vec![row(2, 0)]);
        assert!(refs[0].snapshot().is_none());
        assert!(refs[0].focus().is_none());
        assert!(refs[1].queue_selection(0, 1).is_none());
        assert!(refs[1].scroll_by(f64::NAN, 0.).is_none());
        assert!(refs[1].scroll_by(0., 8.).is_some());
        assert!(matches!(host.drain()[0].2, Action::ScrollBy([0., 8.])));
        assert_eq!(doc.get_element_by_id("item").unwrap().instance(), 2);
    }
    #[test]
    fn scope_move_replace_and_pressure() {
        let h = Host::default();
        let frame = |rows| h.publish_frame(Viewport::default(), BTreeMap::new(), rows);
        frame(vec![row(3, 1), row(4, 2)]);
        let first = h.elements("item", Some(1)).remove(0);
        assert!(h.reference("item").is_none());
        let version = h.revision();
        frame(vec![row(3, 1), row(4, 2)]);
        assert_eq!(version, h.revision());
        frame(vec![row(4, 2), row(3, 1)]);
        assert_eq!(h.elements("item", None)[1].instance(), first.instance());
        assert_eq!(first.snapshot().unwrap().instance, 3);
        let ticket = first.focus().unwrap();
        frame(vec![row(4, 2), row(5, 1)]);
        assert!(first.snapshot().is_none() && first.focus().is_none());
        assert_eq!(h.drain()[0].1, 3);
        h.finish(ticket, Reply::Cancelled);
        assert_eq!(h.take_result(ticket), Some(Reply::Cancelled));
        assert_eq!(h.take_result(ticket), None);
        let next = &h.elements("item", Some(1))[0];
        for _ in 0..256 {
            assert!(next.focus().is_some());
        }
        assert!(next.focus().is_none());
        for i in 1..=300 {
            h.finish(i, Reply::Applied);
        }
        assert_eq!(h.take_result(44), None);
        assert_eq!(h.take_result(45), Some(Reply::Applied));
    }
    #[test]
    #[ignore = "release performance probe"]
    fn frame_cost() {
        use std::time::Instant;
        for size in [10, 1000, 10000] {
            let h = Host::default();
            let mut times = vec![];
            let mut reads = vec![];
            for sample in 0..220 {
                let start = Instant::now();
                let rows = (0..size).map(|i| row(i, i + 1)).collect();
                h.publish_frame(Viewport::default(), BTreeMap::new(), rows);
                let split = Instant::now();
                let el = h.elements("item", Some(size)).remove(0);
                let t = el.focus().unwrap();
                assert_eq!(h.drain()[0].3, t);
                h.finish(t, Reply::Applied);
                assert_eq!(h.take_result(t), Some(Reply::Applied));
                if sample >= 20 {
                    reads.push(split.elapsed().as_nanos());
                    times.push((split - start).as_nanos());
                }
            }
            times.sort();
            reads.sort();
            println!(
                "nodes={size} publish_ns={}/{} request_ns={}/{}",
                times[99], times[189], reads[99], reads[189]
            );
        }
    }
}
