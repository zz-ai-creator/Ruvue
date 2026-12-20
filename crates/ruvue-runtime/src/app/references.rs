use super::*;

#[doc(hidden)]
#[derive(PartialEq)]
pub struct MountedElement {
    pub id: String,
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
    pub(super) host: Host,
    id: String,
    pub(super) instance: u64,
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

impl Host {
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
            parents: vec![parent],
            node: Element {
                instance: i,
                ..Default::default()
            },
        }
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
