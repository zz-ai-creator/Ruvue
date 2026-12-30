//! Immutable logical element attributes available during a synchronous callback.
//! Never borrow Scene or retain a native handle across the worker boundary.
use super::{Selector, Tree, WebError, WebOp as W, WebValue as V};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

struct Entry {
    element: Option<crate::events::Element>,
    focus_blocked: bool,
    disabled: bool,
    tab_index: Option<i8>,
    aria_states: [Option<bool>; 3],
    aria_checked: Option<bool>,
    html_rtl: bool,
    boxless: bool,
    key: u64,
    has_parent: bool,
    parent_key: u64,
    text: std::ops::Range<usize>,
    subtree_end: usize,
    tag: Rc<str>,
    classes: ClassNames,
    attributes: Rc<Attributes>,
}

impl Entry {
    fn parent(&self) -> Option<&u64> {
        self.has_parent.then_some(&self.parent_key)
    }
}

// Most class attributes fit inside the original String header. Keep the bytes
// with the entry so that projection and local toggles need no per-node heap.
const INLINE_BYTES: usize = size_of::<String>() - 2;
enum ClassNames {
    Short { len: u8, bytes: [u8; INLINE_BYTES] },
    Long(Box<str>),
}
impl Default for ClassNames {
    fn default() -> Self {
        Self::Short {
            len: 0,
            bytes: [0; INLINE_BYTES],
        }
    }
}
impl std::ops::Deref for ClassNames {
    type Target = str;
    fn deref(&self) -> &str {
        match self {
            Self::Short { len, bytes } => std::str::from_utf8(&bytes[..usize::from(*len)]).unwrap(),
            Self::Long(value) => value,
        }
    }
}
impl ClassNames {
    fn set<'a>(&mut self, mut classes: impl Iterator<Item = &'a str>) {
        let mut bytes = [0; INLINE_BYTES];
        let mut len = 0;
        while let Some(name) = classes.next() {
            let start = len + usize::from(len != 0);
            let end = start + name.len();
            if end > INLINE_BYTES {
                let mut joined = match std::mem::take(self) {
                    Self::Long(old) => String::from(old),
                    Self::Short { .. } => String::with_capacity(end),
                };
                joined.clear();
                joined.push_str(std::str::from_utf8(&bytes[..len]).unwrap());
                for part in std::iter::once(name).chain(classes) {
                    if !joined.is_empty() {
                        joined.push(' ');
                    }
                    joined.push_str(part);
                }
                *self = Self::Long(joined.into_boxed_str());
                return;
            }
            if len != 0 {
                bytes[len] = b' ';
            }
            bytes[start..end].copy_from_slice(name.as_bytes());
            len = end;
        }
        *self = Self::Short {
            len: len as u8,
            bytes,
        };
    }
}

// Plain elements keep only the data required by traversal and updates.
// Preserve the distinction between absent and explicitly empty attributes.
#[derive(Clone, Default)]
struct Attributes {
    active_descendant: Option<Box<str>>,
    authored_role: Option<String>,
    placeholder: Option<Box<str>>,
    href: Option<Box<str>>,
    data_attrs: Option<Box<[(String, String)]>>,
    button_attrs: Option<Box<[Option<String>; 2]>>,
    id: String,
}
impl std::ops::Deref for Entry {
    type Target = Attributes;
    fn deref(&self) -> &Self::Target {
        &self.attributes
    }
}
impl std::ops::DerefMut for Entry {
    fn deref_mut(&mut self) -> &mut Self::Target {
        Rc::make_mut(&mut self.attributes)
    }
}

// Assignments follow document order, including the last occurrence of a
// duplicate key. A few anonymous boxes can leave holes in an otherwise dense
// range. Bound memory by the number of entries, never by arbitrary key values.
#[derive(Default)]
enum Positions {
    #[default]
    Empty,
    Sequential {
        first: u64,
        len: usize,
    },
    Dense {
        first: u64,
        slots: Vec<u32>,
    },
    Sparse(HashMap<u64, usize>),
}
impl Positions {
    fn rebuild(&mut self, order: &[Entry]) {
        let Some(head) = order.first() else {
            *self = Self::Empty;
            return;
        };
        let mut first = head.key;
        let mut last = first;
        let mut sequential = true;
        for (i, entry) in order.iter().enumerate() {
            sequential &= entry.key.checked_sub(head.key) == Some(i as u64);
            first = first.min(entry.key);
            last = last.max(entry.key);
        }
        if sequential {
            *self = Self::Sequential {
                first,
                len: order.len(),
            };
        } else if order.len() <= u32::MAX as usize
            && last - first < order.len().saturating_mul(2) as u64
        {
            let mut slots = match std::mem::take(self) {
                Self::Dense { slots, .. } => slots,
                _ => Vec::new(),
            };
            slots.clear();
            slots.resize((last - first) as usize + 1, u32::MAX);
            for (i, entry) in order.iter().enumerate() {
                slots[(entry.key - first) as usize] = i as u32;
            }
            *self = Self::Dense { first, slots };
        } else {
            let mut map = match std::mem::take(self) {
                Self::Sparse(map) => map,
                _ => HashMap::new(),
            };
            map.clear();
            map.reserve(order.len());
            map.extend(order.iter().enumerate().map(|(i, entry)| (entry.key, i)));
            *self = Self::Sparse(map);
        }
    }
    fn get(&self, key: u64) -> Option<usize> {
        let offset = |first| usize::try_from(key.checked_sub(first)?).ok();
        match self {
            Self::Empty => None,
            Self::Sequential { first, len } => {
                let i = offset(*first)?;
                (i < *len).then_some(i)
            }
            Self::Dense { first, slots } => {
                let i = *slots.get(offset(*first)?)?;
                (i != u32::MAX).then_some(i as usize)
            }
            Self::Sparse(map) => map.get(&key).copied(),
        }
    }
}

#[derive(Default)]
#[doc(hidden)]
pub struct ListenerDocument {
    order: Vec<Entry>,
    tags: HashSet<Rc<str>>,
    empty_attributes: Rc<Attributes>,
    content: String,
    // Keep original byte offsets stable across variable-length writes.
    // Preorder, unlike a byte offset, distinguishes adjacent empty leaves.
    text_edits: BTreeMap<usize, String>,
    open: Vec<usize>,
    // Choices are registered on mount. A projection can move a live instance.
    choices: HashMap<u64, crate::events::ScriptChoice>,
    listeners: crate::events::ScriptListeners,
    scripts: HashMap<u64, Vec<crate::events::ScriptSite>>,
    positions: Positions,
    first_id: HashMap<String, u64>,
    cursor: usize,
    reindex: bool,
}

impl Tree for ListenerDocument {
    type Key = u64;
    fn parent(&self, key: &u64) -> Option<&u64> {
        self.get(key)?.parent()
    }
    fn attribute(&self, key: &u64, name: &str) -> Option<&str> {
        let node = self.get(key)?;
        if name.eq_ignore_ascii_case("id") {
            return self.id(key);
        }
        if name.eq_ignore_ascii_case("role") {
            return node.authored_role.as_deref();
        }
        node.data_attrs
            .as_deref()?
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
    fn html_rtl(&self, key: &u64) -> bool {
        self.get(key).is_some_and(|node| node.html_rtl)
    }
    fn tag(&self, key: &u64) -> &str {
        self.get(key).map_or("", |n| n.tag.as_ref())
    }
    fn id(&self, key: &u64) -> Option<&str> {
        self.get(key)
            .map(|n| n.id.as_str())
            .filter(|s| !s.is_empty())
    }
    fn has_class(&self, key: &u64, name: &str) -> bool {
        self.get(key)
            .is_some_and(|n| n.classes.split_ascii_whitespace().any(|c| c == name))
    }
}
impl ListenerDocument {
    fn get(&self, key: &u64) -> Option<&Entry> {
        self.order.get(self.positions.get(*key)?)
    }
    fn patch_position(&self, key: u64) -> Option<usize> {
        if self.reindex || self.cursor != self.order.len() || !self.open.is_empty() {
            return None;
        }
        self.positions.get(key)
    }
    pub fn set_layout_flags(&mut self, key: u64, rtl: bool, boxless: bool) {
        if let Some(entry) = self.order[..self.cursor]
            .last_mut()
            .filter(|entry| entry.key == key)
        {
            entry.html_rtl = rtl;
            entry.boxless = boxless;
        }
    }
    pub fn boxless(&self, key: u64) -> bool {
        self.get(&key).is_some_and(|entry| entry.boxless)
    }
    pub fn associate(
        &mut self,
        router: &crate::events::Router,
        key: u64,
        element: crate::events::Element,
        focus_blocked: bool,
    ) {
        if let Some(i) = self.positions.get(key) {
            self.listeners.attach(router);
            self.order[i].element = Some(element);
            self.order[i].focus_blocked = focus_blocked;
        }
    }
    /// Reject known inert targets before exposing a pending focus to activeElement.
    pub fn focus_candidate(&self, key: u64) -> Option<crate::events::Element> {
        self.get(&key).filter(|entry| !entry.focus_blocked)?.element
    }
    pub fn instance_of(&self, element: crate::events::Element) -> Option<u64> {
        self.order
            .iter()
            .find(|entry| entry.element == Some(element))
            .map(|entry| entry.key)
    }
    pub fn element(&self, key: u64) -> Option<crate::events::Element> {
        self.get(&key)?.element
    }
    // A projection usually contains thousands of repeated element names.
    // The temporary dictionary never holds tags across begin() boundaries.
    fn tag_name(tags: &mut HashSet<Rc<str>>, tag: &str) -> Rc<str> {
        if let Some(stored) = tags.get(tag) {
            return stored.clone();
        }
        let value: Rc<str> = tag.into();
        tags.insert(value.clone());
        value
    }
    pub fn begin_with_capacity(&mut self, count: usize) {
        self.begin();
        self.order
            .reserve_exact(count.saturating_sub(self.order.len()));
    }
    pub fn begin(&mut self) {
        self.cursor = 0;
        self.content.clear();
        self.tags.clear();
        self.text_edits.clear();
        self.open.clear();
    }
    // Projection visits elements in preorder. Keep one text buffer and record
    // each subtree's range, including anonymous text between sibling elements.
    fn close_until(&mut self, parent: Option<u64>) {
        while let Some(&i) = self.open.last() {
            if Some(self.order[i].key) == parent {
                break;
            }
            self.order[i].text.end = self.content.len();
            self.order[i].subtree_end = self.cursor;
            self.open.pop();
        }
    }
    pub fn control_attributes(&mut self, key: u64, disabled: bool, tab_index: Option<i8>) {
        if let Some(entry) = self.order[..self.cursor]
            .last_mut()
            .filter(|e| e.key == key)
        {
            entry.disabled = disabled;
            entry.tab_index = tab_index;
        }
    }
    pub fn placeholder(&mut self, key: u64, value: &str) {
        if let Some(entry) = self.order[..self.cursor]
            .last_mut()
            .filter(|e| e.key == key)
        {
            entry.placeholder = Some(value.into());
        }
    }
    pub fn aria_states(
        &mut self,
        key: u64,
        disabled: Option<bool>,
        selected: Option<bool>,
        multi: Option<bool>,
    ) {
        if let Some(entry) = self.order[..self.cursor]
            .last_mut()
            .filter(|e| e.key == key)
        {
            entry.aria_states = [disabled, selected, multi];
        }
    }
    pub fn composite_attributes(&mut self, key: u64, active: Option<&str>, checked: Option<bool>) {
        if let Some(entry) = self.order[..self.cursor]
            .last_mut()
            .filter(|e| e.key == key)
        {
            if entry.active_descendant.as_deref() != active {
                entry.active_descendant = active.map(Into::into);
            }
            entry.aria_checked = checked;
        }
    }
    pub fn anchor_href(&mut self, key: u64, href: &str) {
        if let Some(entry) = self.order[..self.cursor]
            .last_mut()
            .filter(|e| e.key == key && e.tag.as_ref() == "a")
        {
            entry.href = Some(href.into());
        }
    }
    pub fn data_attributes(&mut self, key: u64, attrs: &[(String, String)]) {
        if let Some(entry) = self.order[..self.cursor]
            .last_mut()
            .filter(|e| e.key == key)
        {
            entry.data_attrs = Some(attrs.into());
        }
    }
    pub fn button_attributes(&mut self, key: u64, attrs: &[Option<String>; 2]) {
        if let Some(entry) = self.order[..self.cursor]
            .last_mut()
            .filter(|e| e.key == key)
        {
            entry.button_attrs = Some(Box::new(attrs.clone()));
        }
    }
    /// Patch a complete text leaf in a finished snapshot. Anonymous content,
    /// children, and stale mappings require a fresh document traversal.
    pub fn replace_leaf_text(&mut self, key: u64, old: &str, new: &str) -> bool {
        let Some(i) = self.patch_position(key) else {
            return false;
        };
        let node = &self.order[i];
        let range = node.text.clone();
        let current = self
            .text_edits
            .get(&i)
            .map(String::as_str)
            .or_else(|| self.content.get(range.clone()));
        if node.subtree_end != i + 1 || current != Some(old) {
            return false;
        }
        if new.len() == range.len() {
            if old.len() != new.len() {
                self.text_edits.remove(&i);
            }
            self.content.replace_range(range, new);
        } else {
            new.clone_into(self.text_edits.entry(i).or_default());
        }
        true
    }
    fn text_content(&self, i: usize) -> String {
        let node = &self.order[i];
        if self.text_edits.is_empty() {
            return self.content[node.text.clone()].to_owned();
        }
        if node.subtree_end == i + 1 {
            return self
                .text_edits
                .get(&i)
                .cloned()
                .unwrap_or_else(|| self.content[node.text.clone()].to_owned());
        }
        let mut text = String::with_capacity(node.text.len());
        let mut start = node.text.start;
        for (&leaf, value) in self.text_edits.range(i..node.subtree_end) {
            let range = &self.order[leaf].text;
            text.push_str(&self.content[start..range.start]);
            text.push_str(value);
            start = range.end;
        }
        text.push_str(&self.content[start..node.text.end]);
        text
    }
    pub fn append_text(&mut self, owner: u64, value: &str) {
        self.close_until(Some(owner));
        if !self.open.is_empty() {
            self.content.push_str(value);
        }
    }
    pub fn push<'a>(
        &mut self,
        key: u64,
        parent: Option<u64>,
        tag: &str,
        id: Option<&str>,
        authored_role: Option<&str>,
        classes: impl Iterator<Item = &'a str>,
    ) {
        self.close_until(parent);
        let i = self.cursor;
        self.open.push(i);
        self.cursor += 1;
        if self.order.len() == i {
            self.reindex = true;
            self.order.push(Entry {
                element: None,
                focus_blocked: false,
                disabled: false,
                tab_index: None,
                aria_states: [None; 3],
                aria_checked: None,
                html_rtl: false,
                boxless: false,
                key,
                has_parent: parent.is_some(),
                parent_key: parent.unwrap_or_default(),
                text: self.content.len()..self.content.len(),
                subtree_end: 0,
                tag: Self::tag_name(&mut self.tags, tag),
                classes: ClassNames::default(),
                attributes: self.empty_attributes.clone(),
            })
        }
        let entry = &mut self.order[i];
        entry.html_rtl = false;
        entry.boxless = false;
        entry.disabled = false;
        entry.tab_index = None;
        entry.aria_states = [None; 3];
        entry.aria_checked = None;
        let id = id.unwrap_or_default();
        let changed_id = entry.id != id;
        if entry.key != key || changed_id {
            self.reindex = true;
            if entry.key != key {
                entry.element = None;
            }
            entry.key = key;
        }
        if id.is_empty() && authored_role.is_none() {
            if !Rc::ptr_eq(&entry.attributes, &self.empty_attributes) {
                entry.attributes = self.empty_attributes.clone();
            }
        } else {
            let attrs = Rc::make_mut(&mut entry.attributes);
            attrs.active_descendant = None;
            attrs.href = None;
            attrs.data_attrs = None;
            attrs.button_attrs = None;
            attrs.placeholder = None;
            if attrs.authored_role.as_deref() != authored_role {
                attrs.authored_role = authored_role.map(str::to_owned);
            }
            if changed_id {
                id.clone_into(&mut attrs.id);
            }
        }
        entry.has_parent = parent.is_some();
        entry.parent_key = parent.unwrap_or_default();
        entry.text = self.content.len()..self.content.len();
        if entry.tag.as_ref() != tag {
            entry.tag = Self::tag_name(&mut self.tags, tag);
        }
        entry.classes.set(classes);
    }
    /// Refresh selector and class attribute queries for one surviving element.
    pub fn replace_classes<'a>(
        &mut self,
        key: u64,
        classes: impl Iterator<Item = &'a str>,
    ) -> bool {
        let Some(index) = self.patch_position(key) else {
            return false;
        };
        self.order[index].classes.set(classes);
        true
    }
    pub fn register_choice(&mut self, key: u64, choice: crate::events::ScriptChoice) {
        if self.positions.get(key).is_some() {
            self.choices.insert(key, choice);
        }
    }
    pub fn register_script(&mut self, key: u64, site: crate::events::ScriptSite) {
        let group = self.scripts.entry(key).or_default();
        group.retain(|s| s.alive());
        group.push(site);
    }
    pub fn finish(&mut self) {
        self.close_until(None);
        self.scripts.retain(|_, group| {
            group.retain(|s| s.alive());
            !group.is_empty()
        });
        // Attribute-only updates preserve both indexes. Reordering can change
        // the first match for duplicate IDs even when all keys survive.
        if !self.reindex && self.cursor == self.order.len() {
            return;
        }
        self.order.truncate(self.cursor);
        self.positions.rebuild(&self.order);
        self.first_id.clear();
        for node in &self.order {
            if !node.id.is_empty() {
                self.first_id.entry(node.id.clone()).or_insert(node.key);
            }
        }
        self.choices
            .retain(|key, _| self.positions.get(*key).is_some());
        self.reindex = false;
    }
    fn ancestors(&self, key: u64) -> impl Iterator<Item = u64> + '_ {
        std::iter::successors(Some(key), |k| self.parent(k).copied())
    }
    pub fn query(&self, key: u64, op: W) -> V {
        if key == 0
            && let W::ById(id) = &op
        {
            return V::Nodes(self.first_id.get(id).copied().into_iter().collect());
        }
        let selector = match &op {
            W::First(s) | W::All(s) | W::Matches(s) | W::Closest(s) => match Selector::parse(s) {
                Ok(s) => Some(s),
                Err(_) => return V::InvalidSelector,
            },
            _ => None,
        };
        if matches!(op, W::First(_) | W::All(_) | W::ById(_)) {
            let limit = if matches!(op, W::All(_)) {
                usize::MAX
            } else {
                1
            };
            return V::Nodes(
                self.order
                    .iter()
                    .filter(|n| {
                        if key != 0 && !self.ancestors(n.key).skip(1).any(|p| p == key) {
                            return false;
                        }
                        match &op {
                            W::ById(id) => !id.is_empty() && *id == n.id,
                            _ => selector.as_ref().unwrap().matches(self, &n.key),
                        }
                    })
                    .take(limit)
                    .map(|n| n.key)
                    .collect(),
            );
        }
        let Some(index) = self.positions.get(key) else {
            return V::Missing;
        };
        let node = &self.order[index];
        let one = |id: Option<u64>| id.map(|v| V::Nodes(vec![v])).unwrap_or(V::Missing);
        let mut children = self.order[index + 1..]
            .iter()
            .filter(|n| n.parent() == Some(&key))
            .map(|n| n.key);
        match op {
            W::CanUse | W::Connected => V::Bool(true),
            W::ChoiceBegin => self
                .choices
                .get(&key)
                .and_then(|c| c.begin())
                .map_or(V::Missing, V::Classes),
            W::ChoiceFinish(cancel) => V::Bool(
                self.choices
                    .get(&key)
                    .and_then(|c| c.finish(cancel))
                    .unwrap_or(false),
            ),
            W::ChoiceState => self
                .choices
                .get(&key)
                .and_then(|c| c.state())
                .map_or(V::Missing, |s| {
                    V::Number((u8::from(s.checked) + 2 * u8::from(s.indeterminate)).into())
                }),
            W::ScriptPhase(name, capture) => V::Classes(
                node.element
                    .map(|el| self.listeners.phase(el, &name, capture))
                    .unwrap_or_default(),
            ),
            W::TemplateClaim(id, target, flags, guards) => {
                let Some(target) = target.parse().ok().and_then(|key| self.element(key)) else {
                    return V::Missing;
                };
                let Some(id) = id.parse().ok() else {
                    return V::Missing;
                };
                self.scripts
                    .get(&key)
                    .into_iter()
                    .flatten()
                    .find_map(|s| {
                        let (method, row, effects) = s.claim(id, target, flags, &guards)?;
                        Some(V::TemplateCall(method, row, effects, s.generation.clone()))
                    })
                    .unwrap_or(V::Missing)
            }
            W::EventPath(bubbles, name, interface) => {
                let path = std::iter::successors(Some(key), |k| self.parent(k).copied())
                    .take(self.order.len())
                    .collect();
                V::event_path(path, bubbles, &name, &interface)
            }
            W::Parent => one(node.parent().copied()),
            W::Children => V::Nodes(children.collect()),
            W::ChildCount => V::Number(children.count() as f64),
            W::ChildAt(i) => one(children.nth(i)),
            W::LastChild => one(children.next_back()),
            W::NamedItem(id) => one(children.find(|k| self.id(k) == Some(id.as_str()))),
            W::Next => one(self.order[index + 1..]
                .iter()
                .find(|n| n.parent() == node.parent())
                .map(|n| n.key)),
            W::Previous => one(self.order[..index]
                .iter()
                .rev()
                .find(|n| n.parent() == node.parent())
                .map(|n| n.key)),
            W::Contains(k) => V::Bool(self.ancestors(k).any(|id| id == key)),
            W::Matches(_) => V::Bool(selector.unwrap().matches(self, &key)),
            W::Closest(_) => one(self
                .ancestors(key)
                .find(|k| selector.as_ref().unwrap().matches(self, k))),
            W::TextContent => V::Text(self.text_content(index)),
            W::Disabled => V::Bool(node.disabled),
            W::Attribute(s)
                if matches!(
                    s.as_str(),
                    "aria-level"
                        | "aria-posinset"
                        | "aria-setsize"
                        | "aria-valuetext"
                        | "aria-hidden"
                        | "aria-owns"
                        | "aria-roledescription"
                        | "aria-expanded"
                        | "aria-orientation"
                ) || s.eq_ignore_ascii_case("type")
                    || s == "aria-checked"
                        && node.data_attrs.as_deref().is_some_and(|attrs| {
                            attrs.iter().any(|(key, _)| key == "aria-checked")
                        })
                    || s.get(..5)
                        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("data-")) =>
            {
                node.data_attrs
                    .as_deref()
                    .unwrap_or_default()
                    .iter()
                    .find(|(name, _)| name.eq_ignore_ascii_case(&s))
                    .map(|(_, v)| V::Text(v.clone()))
                    .unwrap_or(V::Missing)
            }
            W::Attribute(s) if s.eq_ignore_ascii_case("href") => node
                .href
                .as_deref()
                .map(|v| V::Text(v.to_owned()))
                .unwrap_or(V::Missing),
            W::Attribute(s) if s.eq_ignore_ascii_case("disabled") => {
                if node.disabled {
                    V::Text(String::new())
                } else {
                    V::Missing
                }
            }
            W::Attribute(s) if s.eq_ignore_ascii_case("tabindex") => node
                .tab_index
                .map(|i| V::Text(i.to_string()))
                .unwrap_or(V::Missing),
            W::Attribute(s)
                if s.eq_ignore_ascii_case("aria-disabled")
                    || s.eq_ignore_ascii_case("aria-selected")
                    || s.eq_ignore_ascii_case("aria-multiselectable") =>
            {
                let i = if s.eq_ignore_ascii_case("aria-disabled") {
                    0
                } else if s.eq_ignore_ascii_case("aria-selected") {
                    1
                } else {
                    2
                };
                node.aria_states[i]
                    .map(|v| V::Text(v.to_string()))
                    .unwrap_or(V::Missing)
            }
            W::Attribute(s) if s.eq_ignore_ascii_case("aria-activedescendant") => node
                .active_descendant
                .as_deref()
                .map(|s| V::Text(s.to_owned()))
                .unwrap_or(V::Missing),
            W::Attribute(s) if s.eq_ignore_ascii_case("aria-checked") => node
                .aria_checked
                .map(|v| V::Text(v.to_string()))
                .unwrap_or(V::Missing),
            W::LocalName => V::Text(node.tag.to_ascii_lowercase()),
            W::Attribute(s)
                if s.eq_ignore_ascii_case("name") || s.eq_ignore_ascii_case("value") =>
            {
                node.button_attrs
                    .as_ref()
                    .and_then(|attrs| attrs[usize::from(s.eq_ignore_ascii_case("value"))].clone())
                    .map(V::Text)
                    .unwrap_or(V::Missing)
            }
            W::Attribute(s) if s.eq_ignore_ascii_case("role") => node
                .authored_role
                .clone()
                .map(V::Text)
                .unwrap_or(V::Missing),
            W::Attribute(s) if s.eq_ignore_ascii_case("id") => self
                .id(&key)
                .map(|s| V::Text(s.into()))
                .unwrap_or(V::Missing),
            W::Attribute(s) if s.eq_ignore_ascii_case("class") && !node.classes.is_empty() => {
                V::Text(node.classes.to_owned())
            }
            W::Attribute(s) if s.eq_ignore_ascii_case("placeholder") => node
                .placeholder
                .as_deref()
                .map(|value| V::Text(value.into()))
                .unwrap_or(V::Missing),
            W::Attribute(_) => V::Missing,
            W::Classes => {
                let mut names = vec![];
                for c in node.classes.split_ascii_whitespace() {
                    if !names.iter().any(|v| v == c) {
                        names.push(c.to_owned())
                    }
                }
                V::Classes(names)
            }
            _ => V::Failure(WebError::CallbackException),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn document_index_rebuilds_across_holes_duplicates_and_key_extremes() {
        let mut doc = ListenerDocument::default();
        let max = u64::MAX;
        for keys in [
            &[max - 2, max - 1, max][..],
            &[max, max - 3, max - 2, max],
            &[max - 2, max, max - 3],
            &[0, max, 0, max - 1],
            &[0, max, 0, max - 1],
            &[max, 1, max],
            &[0, 1, 2],
            &[],
        ] {
            doc.begin();
            for (i, &key) in keys.iter().enumerate() {
                doc.push(key, None, "span", Some("same"), None, [].into_iter());
                doc.append_text(key, &i.to_string());
            }
            doc.finish();
            let first = keys.first().copied().into_iter().collect::<Vec<_>>();
            assert!(matches!(doc.query(0, W::ById("same".into())), V::Nodes(v) if v == first));
            for key in [0, 1, 2, 3, max - 3, max - 2, max - 1, max] {
                let expected = keys.iter().rposition(|&other| other == key);
                assert_eq!(doc.positions.get(key), expected);
                if let Some(i) = expected {
                    assert!(doc.replace_leaf_text(key, &i.to_string(), "edited"));
                    assert!(doc.replace_classes(key, ["changed"].into_iter()));
                    assert_eq!(&*doc.order[i].classes, "changed");
                    assert!(matches!(doc.query(key, W::TextContent), V::Text(t) if t == "edited"));
                } else {
                    assert!(!doc.replace_leaf_text(key, "", "missing"));
                    assert!(!doc.replace_classes(key, ["missing"].into_iter()));
                }
            }
        }
        assert!(matches!(doc.positions, Positions::Empty));
    }

    #[test]
    fn short_classes_and_heap_fallback_preserve_separators_and_utf8() {
        assert!(size_of::<ClassNames>() <= size_of::<String>());
        let mut doc = ListenerDocument::default();
        doc.begin();
        doc.push(0, None, "div", None, None, [].into_iter());
        doc.push(1, Some(0), "div", None, None, [].into_iter());
        doc.finish();
        assert_eq!(doc.parent(&1), Some(&0));
        assert_eq!(doc.parent(&0), None);
        assert!(matches!(doc.positions, Positions::Sequential { .. }));
        let exact = "a".repeat(INLINE_BYTES - " 中".len());
        let long = "字".repeat(INLINE_BYTES);
        for names in [
            vec![exact.as_str(), "中"],
            vec![exact.as_str(), "中文"],
            vec!["", &long, "", "🙂", &long],
            vec!["short", "middle", "", "尾"],
            vec![],
        ] {
            let expected = names.iter().fold(String::new(), |mut s, name| {
                if !s.is_empty() {
                    s.push(' ');
                }
                s.push_str(name);
                s
            });
            assert!(doc.replace_classes(1, names.into_iter()));
            assert_eq!(&*doc.order[1].classes, expected);
            assert_eq!(
                matches!(doc.order[1].classes, ClassNames::Short { .. }),
                expected.len() <= INLINE_BYTES
            );
            if expected.is_empty() {
                assert!(matches!(
                    doc.query(1, W::Attribute("class".into())),
                    V::Missing
                ));
            } else {
                assert!(
                    matches!(doc.query(1, W::Attribute("class".into())), V::Text(t) if t == expected)
                );
            }
        }
    }

    #[test]
    fn optional_attributes_are_isolated_and_reset_on_reprojection() {
        let mut doc = ListenerDocument::default();
        doc.begin();
        doc.push(1, None, "div", None, None, [].into_iter());
        doc.push(2, None, "a", None, None, [].into_iter());
        doc.anchor_href(2, "");
        doc.data_attributes(2, &[("data-test".into(), "yes".into())]);
        doc.push(3, None, "a", None, None, [].into_iter());
        doc.finish();
        assert!(Rc::ptr_eq(
            &doc.order[0].attributes,
            &doc.order[2].attributes
        ));
        assert!(matches!(doc.query(2, W::Attribute("href".into())), V::Text(t) if t.is_empty()));
        assert!(matches!(
            doc.query(3, W::Attribute("href".into())),
            V::Missing
        ));

        doc.begin();
        doc.push(1, None, "a", Some("target"), Some("link"), [].into_iter());
        doc.push(2, None, "div", None, None, [].into_iter());
        doc.push(3, None, "a", None, None, [].into_iter());
        doc.finish();
        assert!(Rc::ptr_eq(
            &doc.order[1].attributes,
            &doc.order[2].attributes
        ));
        assert!(matches!(doc.query(0, W::ById("target".into())), V::Nodes(v) if v == [1]));
        assert!(matches!(
            doc.query(2, W::Attribute("data-test".into())),
            V::Missing
        ));
        assert!(matches!(doc.query(2, W::LocalName), V::Text(t) if t == "div"));

        doc.begin();
        doc.push(1, None, "a", None, None, [].into_iter());
        doc.finish();
        assert!(matches!(doc.query(0, W::ById("target".into())), V::Nodes(v) if v.is_empty()));
        assert!(matches!(
            doc.query(1, W::Attribute("role".into())),
            V::Missing
        ));
    }

    #[test]
    fn class_patch_updates_selectors_and_attributes_without_changing_other_nodes() {
        let mut doc = ListenerDocument::default();
        doc.begin();
        doc.push(1, None, "div", None, None, ["outer"].into_iter());
        doc.push(2, Some(1), "div", None, None, ["item", "old"].into_iter());
        doc.append_text(2, "中");
        doc.finish();
        assert!(!doc.replace_classes(99, ["missing"].into_iter()));
        assert!(doc.replace_classes(2, ["item", "active"].into_iter()));
        assert!(matches!(
            doc.query(2, W::Matches(".active".into())),
            V::Bool(true)
        ));
        assert!(matches!(
            doc.query(2, W::Matches(".old".into())),
            V::Bool(false)
        ));
        assert!(matches!(doc.query(2,W::Attribute("class".into())),V::Text(s) if s=="item active"));
        assert!(matches!(doc.query(1,W::TextContent),V::Text(s) if s=="中"));
        assert!(doc.replace_classes(2, std::iter::empty()));
        assert!(matches!(
            doc.query(2, W::Matches(".active".into())),
            V::Bool(false)
        ));
        assert!(matches!(
            doc.query(1, W::Matches(".outer".into())),
            V::Bool(true)
        ));
    }

    #[test]
    fn script_registration_survives_only_a_same_instance_handle_rebuild() {
        use crate::events::{Options, Router};
        let host = crate::app::Host::default();
        let tree = Router::default();
        let mut doc = ListenerDocument::default();
        let mount = |doc: &mut ListenerDocument, instance| {
            let el = tree.mount(None).unwrap();
            doc.begin();
            doc.push(instance, None, "button", None, None, [].into_iter());
            doc.finish();
            doc.associate(&tree, instance, el, false);
            el
        };
        let phase = |doc: &ListenerDocument, instance| {
            let V::Classes(tokens) = doc.query(instance, W::ScriptPhase("notify".into(), false))
            else {
                panic!("missing phase");
            };
            tokens
        };
        let first = mount(&mut doc, 1);
        let mut reg = host.registration(7, 1, "notify", false, false);
        reg.script_listener(false, |_, _| {});
        assert!(reg.bind(&tree, Some(first)));
        let vm_key = reg.script_order();
        assert_eq!(phase(&doc, 1), std::slice::from_ref(&vm_key));
        assert!(tree.unmount(first));
        let replacement = mount(&mut doc, 1);
        let template = tree
            .listen(replacement, "notify", Options::default(), |_, _| {})
            .unwrap();
        assert!(reg.bind(&tree, Some(replacement)));
        assert_eq!(phase(&doc, 1), [template.sequence().to_string(), vm_key]);
        assert!(tree.unmount(replacement));
        assert!(!reg.bind(&tree, None));
        let _new_instance = mount(&mut doc, 2);
        assert!(phase(&doc, 2).is_empty());
    }

    #[test]
    fn rebuilding_a_handle_cannot_revive_a_removed_or_consumed_script_listener() {
        use crate::events::{Event, EventInit, Router};
        use std::{cell::Cell, rc::Rc};
        let host = crate::app::Host::default();
        let tree = Router::default();
        let hits = Rc::new(Cell::new(0));
        let mut once = host.registration(1, 7, "ready", true, true);
        let mut removed = host.registration(2, 7, "ready", false, false);
        let count = hits.clone();
        once.script_listener(false, move |_, _| count.set(count.get() + 1));
        removed.script_listener(false, |_, _| panic!("retired subscription"));
        let mut node = tree.mount(None).unwrap();
        assert!(once.bind(&tree, Some(node)));
        assert!(removed.bind(&tree, Some(node)));
        let key = once.script_order();
        assert_ne!(key, removed.script_order());
        assert!(host.unsubscribe(2));
        for _ in 0..2 {
            assert!(tree.unmount(node));
            node = tree.mount(None).unwrap();
            assert!(!removed.bind(&tree, Some(node)));
            assert!(once.bind(&tree, Some(node)));
            assert_eq!(once.script_order(), key);
        }
        let fire = |target| {
            tree.dispatch(target, &Event::custom("ready", (), EventInit::default()))
                .unwrap();
        };
        fire(node);
        assert_eq!(hits.get(), 1);
        assert!(!once.active());
        assert!(tree.unmount(node));
        let target = tree.mount(None).unwrap();
        assert!(!once.bind(&tree, Some(target)));
        fire(target);
        assert_eq!(hits.get(), 1);
        let mut fresh = host.registration(3, 8, "ready", true, true);
        fresh.script_listener(false, |_, _| {});
        assert!(fresh.bind(&tree, Some(target)));
        assert_ne!(key, fresh.script_order());
    }

    #[test]
    fn script_phase_uses_router_order_and_exact_name_per_mount() {
        use crate::events::{Options, Router};
        let host = crate::app::Host::default();
        let tree = Router::default();
        let el = tree.mount(None).unwrap();
        let mut doc = ListenerDocument::default();
        doc.begin();
        doc.push(1, None, "button", None, None, [].into_iter());
        doc.finish();
        doc.associate(&tree, 1, el, false);
        let phase = |name: &str, capture| {
            let V::Classes(tokens) = doc.query(1, W::ScriptPhase(name.into(), capture)) else {
                panic!("missing listener snapshot");
            };
            tokens
        };
        let first = tree
            .listen(el, "notify", Options::default(), |_, _| {})
            .unwrap();
        let mut reg = host.registration(7, 1, "notify", false, false);
        reg.script_listener(false, |_, _| {});
        assert!(reg.bind(&tree, Some(el)));
        let id = reg.script_order();
        assert!(reg.bind(&tree, Some(el)));
        let snapshot = phase("notify", false);
        assert_eq!(snapshot, [first.sequence().to_string(), id.clone()]);
        assert!(phase("Notify", false).is_empty());
        assert!(phase("notify", true).is_empty());
        let last = tree
            .listen(el, "notify", Options::default(), |_, _| {})
            .unwrap();
        assert!(tree.remove(el, first));
        assert_eq!(snapshot.len(), 2);
        assert_eq!(phase("notify", false), [id, last.sequence().to_string()]);
        assert!(tree.unmount(el));
        let other = tree.mount(None).unwrap();
        assert!(reg.bind(&tree, Some(other)));
        assert!(phase("notify", false).is_empty());
    }

    #[test]
    fn href_on_menu_anchor_is_the_authored_value_and_resets() {
        let mut doc = ListenerDocument::default();
        for value in [Some("#copy"), Some(""), None, Some("#paste")] {
            doc.begin();
            doc.push(
                1,
                None,
                "a",
                Some("entry"),
                Some("menuitem"),
                [].into_iter(),
            );
            if let Some(href) = value {
                doc.anchor_href(1, href);
            }
            doc.finish();
            match doc.query(1, W::Attribute("HREF".into())) {
                V::Text(text) => assert_eq!(Some(text.as_str()), value),
                V::Missing => assert!(value.is_none()),
                _ => panic!("unexpected href"),
            }
        }
    }

    #[test]
    fn placeholder_distinguishes_empty_from_missing_on_reprojection() {
        let mut doc = ListenerDocument::default();
        for value in [Some("First"), Some(""), None, Some("Next")] {
            doc.begin();
            doc.push(1, None, "input", None, None, [].into_iter());
            if let Some(text) = value {
                doc.placeholder(1, text);
            }
            doc.finish();
            match doc.query(1, W::Attribute("PLACEHOLDER".into())) {
                V::Text(text) => assert_eq!(Some(text.as_str()), value),
                V::Missing => assert!(value.is_none()),
                _ => panic!("unexpected placeholder"),
            }
            assert!(matches!(
                doc.query(1, W::Attribute("class".into())),
                V::Missing
            ));
        }
    }

    #[test]
    fn aria_attributes_preserve_false_and_reset_on_reprojection() {
        let mut doc = ListenerDocument::default();
        for value in [Some(false), Some(true), None] {
            doc.begin();
            doc.push(1, None, "ul", None, Some("listbox"), [].into_iter());
            if value.is_some() {
                doc.aria_states(1, None, None, value);
            }
            doc.push(2, Some(1), "li", None, Some("option"), [].into_iter());
            if value.is_some() {
                doc.aria_states(2, value.map(|v| !v), value, None);
            }
            doc.finish();
            for (key, name, state) in [
                (1, "aria-MULTISELECTABLE", value),
                (2, "aria-selected", value),
                (2, "ARIA-Disabled", value.map(|v| !v)),
                (1, "aria-disabled", None),
            ] {
                match (doc.query(key, W::Attribute(name.into())), state) {
                    (V::Text(text), Some(expected)) => assert_eq!(text, expected.to_string()),
                    (V::Missing, None) => (),
                    _ => panic!("wrong {name} projection"),
                }
            }
            assert!(matches!(doc.query(2, W::Disabled), V::Bool(false)));
        }
    }

    #[test]
    fn control_attributes_reset_on_reprojection_even_when_the_key_survives() {
        let mut doc = ListenerDocument::default();
        for (key, disabled, index) in [
            (1, true, Some(-1)),
            (1, false, Some(0)),
            (1, false, None),
            (2, true, None),
        ] {
            doc.begin();
            doc.push(key, None, "button", None, None, [].into_iter());
            if disabled || index.is_some() {
                doc.control_attributes(key, disabled, index);
            }
            doc.finish();
            assert!(matches!(doc.query(key, W::Disabled), V::Bool(b) if b == disabled));
            match doc.query(key, W::Attribute("DISABLED".into())) {
                V::Text(s) => assert!(disabled && s.is_empty()),
                V::Missing => assert!(!disabled),
                _ => panic!("unexpected disabled attribute"),
            }
            match doc.query(key, W::Attribute("tabIndex".into())) {
                V::Text(s) => assert_eq!(s, index.unwrap().to_string()),
                V::Missing => assert!(index.is_none()),
                _ => panic!("unexpected tabindex"),
            }
        }
    }

    #[test]
    fn choice_routes_follow_instances_across_reordering_and_expire_on_removal() {
        let mut doc = ListenerDocument::default();
        let router = crate::events::Router::default();
        let project = |doc: &mut ListenerDocument, keys: &[u64]| {
            doc.begin();
            for &key in keys {
                doc.push(key, None, "input", None, None, [].into_iter());
            }
            doc.finish();
        };
        project(&mut doc, &[1, 2]);
        for key in [1, 2] {
            let el = router.mount(None).unwrap();
            router.set_radio(el, "group".into(), key == 1).unwrap();
            doc.register_choice(key, router.script_choice(el, "select", &key.to_string()));
        }
        project(&mut doc, &[2, 1]);
        assert!(matches!(doc.query(2, W::ChoiceBegin), V::Classes(m) if m == ["select", "2"]));
        assert!(matches!(doc.query(1, W::ChoiceState), V::Number(0.0)));
        assert!(matches!(
            doc.query(2, W::ChoiceFinish(true)),
            V::Bool(false)
        ));
        assert!(matches!(doc.query(1, W::ChoiceState), V::Number(1.0)));
        project(&mut doc, &[1]);
        project(&mut doc, &[1, 2]);
        assert!(matches!(doc.query(2, W::ChoiceBegin), V::Missing));
    }

    #[test]
    fn leaf_edit_keeps_ancestor_text_and_sibling_offsets_and_rejects_stale_targets() {
        let mut doc = ListenerDocument::default();
        doc.begin();
        doc.push(1, None, "div", None, None, [].into_iter());
        doc.append_text(1, "<");
        doc.push(2, Some(1), "span", None, None, [].into_iter());
        doc.append_text(2, "a");
        doc.append_text(1, ">");
        doc.push(3, None, "button", None, None, [].into_iter());
        doc.append_text(3, "other");
        doc.finish();
        assert!(!doc.replace_leaf_text(1, "<a>", "wrong"));
        assert!(!doc.replace_leaf_text(7, "", "wrong"));
        assert!(!doc.replace_leaf_text(2, "b", "wrong"));
        assert!(doc.replace_leaf_text(2, "a", "你好"));
        assert!(matches!(doc.query(1,W::TextContent),V::Text(t) if t=="<你好>"));
        assert!(doc.replace_leaf_text(2, "你好", "😃"));
        assert!(doc.replace_leaf_text(3, "other", "after"));
        assert!(matches!(doc.query(1,W::TextContent),V::Text(t) if t=="<😃>"));
        assert!(matches!(doc.query(2,W::TextContent),V::Text(t) if t=="😃"));
        assert!(matches!(doc.query(3,W::TextContent),V::Text(t) if t=="after"));
    }

    #[test]
    fn variable_leaf_edits_respect_empty_siblings_anonymous_text_and_separate_roots() {
        let mut doc = ListenerDocument::default();
        doc.begin();
        doc.push(91, None, "div", None, None, [].into_iter());
        doc.append_text(91, "<");
        doc.push(92, Some(91), "span", None, None, [].into_iter());
        doc.push(93, Some(91), "span", None, None, [].into_iter());
        doc.push(94, Some(93), "em", None, None, [].into_iter());
        doc.push(95, Some(93), "em", None, None, [].into_iter());
        doc.append_text(95, "x");
        doc.append_text(93, ">");
        doc.push(96, Some(91), "span", None, None, [].into_iter());
        doc.push(97, None, "div", None, None, [].into_iter());
        doc.finish();

        // 92 and 94 start at the same byte, as do 96 and the other root.
        // A byte offset alone cannot order the edits or delimit the subtree.
        assert!(doc.replace_leaf_text(97, "", "outside"));
        assert!(doc.replace_leaf_text(96, "", "后"));
        assert!(doc.replace_leaf_text(95, "x", "😃"));
        assert!(doc.replace_leaf_text(94, "", "🙂"));
        assert!(doc.replace_leaf_text(92, "", "前"));
        // Variable-length updates do not move later siblings in the snapshot.
        assert_eq!(doc.content, "<x>");
        assert_eq!(doc.text_edits.len(), 5);
        assert!(doc.replace_classes(95, ["changed"].into_iter()));
        assert!(!doc.replace_leaf_text(95, "x", "stale"));
        assert!(!doc.replace_leaf_text(93, "🙂😃>", "not a leaf"));
        assert!(matches!(doc.query(91,W::TextContent),V::Text(t) if t=="<前🙂😃>后"));
        assert!(matches!(doc.query(93,W::TextContent),V::Text(t) if t=="🙂😃>"));
        assert!(matches!(doc.query(97,W::TextContent),V::Text(t) if t=="outside"));

        assert!(doc.replace_leaf_text(95, "😃", "中"));
        assert!(doc.replace_leaf_text(95, "中", "y"));
        assert!(doc.replace_leaf_text(95, "y", "z"));
        assert!(doc.replace_leaf_text(94, "🙂", ""));
        assert_eq!(doc.content, "<z>");
        assert_eq!(doc.text_edits.len(), 3);
        assert!(matches!(
            doc.query(95, W::Matches(".changed".into())),
            V::Bool(true)
        ));
        assert!(matches!(doc.query(91,W::TextContent),V::Text(t) if t=="<前z>后"));
        assert!(matches!(doc.query(94,W::TextContent),V::Text(t) if t.is_empty()));
        assert!(matches!(doc.query(95,W::TextContent),V::Text(t) if t=="z"));
    }

    #[test]
    fn sparse_keys_and_reprojection_validate_positions_and_discard_old_edits() {
        let mut doc = ListenerDocument::default();
        let original = [70, u64::MAX, 71, 4];
        for keys in [original, original, [4, 71, 70, u64::MAX]] {
            doc.begin();
            for key in keys {
                doc.push(key, None, "span", None, None, [].into_iter());
                doc.append_text(key, "a");
            }
            assert!(!doc.replace_leaf_text(71, "a", "unfinished"));
            doc.finish();
            for key in keys {
                assert!(matches!(doc.query(key,W::TextContent),V::Text(t) if t=="a"));
            }
            assert!(!doc.replace_leaf_text(72, "a", "missing"));
            assert!(!doc.replace_classes(72, ["missing"].into_iter()));
            assert!(doc.replace_classes(71, ["edited"].into_iter()));
            assert!(doc.replace_leaf_text(71, "a", "long"));
            assert!(doc.replace_leaf_text(u64::MAX, "a", "b"));
            assert!(matches!(
                doc.query(71, W::Matches(".edited".into())),
                V::Bool(true)
            ));
            assert!(matches!(doc.query(71,W::TextContent),V::Text(t) if t=="long"));
            assert!(matches!(doc.query(u64::MAX,W::TextContent),V::Text(t) if t=="b"));
            assert!(matches!(doc.query(4,W::TextContent),V::Text(t) if t=="a"));
        }
        doc.begin();
        doc.push(70, None, "span", None, None, [].into_iter());
        doc.finish();
        assert!(!doc.replace_leaf_text(71, "long", "gone"));
        assert!(matches!(doc.query(71, W::TextContent), V::Missing));
    }

    #[test]
    fn text_content_includes_anonymous_siblings_in_order_and_resets_on_reuse() {
        let mut doc = ListenerDocument::default();
        doc.begin();
        doc.push(1, None, "button", None, None, [].into_iter());
        doc.append_text(1, "前 ");
        doc.push(2, Some(1), "span", None, None, [].into_iter());
        doc.append_text(2, "中");
        doc.append_text(1, " 后");
        doc.push(3, None, "button", None, None, [].into_iter());
        doc.append_text(3, "外");
        doc.finish();
        assert!(matches!(doc.query(1,W::TextContent),V::Text(t) if t=="前 中 后"));
        assert!(matches!(doc.query(2,W::TextContent),V::Text(t) if t=="中"));
        doc.begin();
        doc.push(1, None, "button", None, None, [].into_iter());
        doc.finish();
        assert!(matches!(doc.query(1,W::TextContent),V::Text(t) if t.is_empty()));
        assert!(matches!(doc.query(2, W::TextContent), V::Missing));
    }

    #[test]
    fn callback_queries_follow_logical_order_and_drop_removed_nodes() {
        let mut doc = ListenerDocument::default();
        doc.begin();
        doc.push(1, None, "details", None, None, [].into_iter());
        doc.push(2, Some(1), "summary", Some("same"), None, [].into_iter());
        doc.push(
            3,
            Some(1),
            "button",
            Some("same"),
            Some("menuitem"),
            ["row"].into_iter(),
        );
        doc.finish();
        let nodes = |value| match value {
            V::Nodes(v) => v,
            _ => panic!("expected node list"),
        };
        assert_eq!(nodes(doc.query(0, W::ById("same".into()))), [2]);
        assert!(matches!(doc.query(3, W::Attribute("ROLE".into())),V::Text(s) if s=="menuitem"));
        assert_eq!(
            nodes(doc.query(1, W::All("details > button.row".into()))),
            [3]
        );
        assert_eq!(nodes(doc.query(3, W::Previous)), [2]);
        let V::EventPath(path, steps, true, true) =
            doc.query(3, W::EventPath(true, "click".into(), "MouseEvent".into()))
        else {
            panic!("missing path")
        };
        for (name, interface, expected) in [
            ("click", "PointerEvent", true),
            ("click", "WheelEvent", false),
            ("click", "DragEvent", false),
            ("click", "Event", false),
            ("click", "CustomEvent", false),
            ("Click", "MouseEvent", false),
            ("dblclick", "PointerEvent", false),
        ] {
            let V::EventPath(other_path, other_steps, true, activation) =
                doc.query(3, W::EventPath(true, name.into(), interface.into()))
            else {
                panic!("missing path")
            };
            assert_eq!(activation, expected, "{name} {interface}");
            assert_eq!(other_path, path);
            assert_eq!(other_steps, steps);
        }
        assert_eq!(path, ["3", "1"]);
        assert_eq!(
            steps,
            [
                (3, true, 1),
                (2, true, 1),
                (1, true, 1),
                (0, true, 2),
                (0, false, 2),
                (1, false, 3),
                (2, false, 3),
                (3, false, 3)
            ]
        );
        let V::EventPath(_, load, false, false) =
            doc.query(3, W::EventPath(true, "load".into(), "Event".into()))
        else {
            panic!("load should end at Document")
        };
        assert_eq!(
            load,
            [
                (2, true, 1),
                (1, true, 1),
                (0, true, 2),
                (0, false, 2),
                (1, false, 3),
                (2, false, 3)
            ]
        );
        let V::EventPath(_, steps, true, false) =
            doc.query(3, W::EventPath(false, "focus".into(), "FocusEvent".into()))
        else {
            panic!("missing target")
        };
        assert_eq!(
            steps,
            [
                (3, true, 1),
                (2, true, 1),
                (1, true, 1),
                (0, true, 2),
                (0, false, 2)
            ]
        );
        assert!(matches!(
            doc.query(0, W::First("[".into())),
            V::InvalidSelector
        ));
        doc.begin();
        doc.push(3, None, "button", Some("same"), None, [].into_iter());
        doc.push(2, None, "summary", Some("same"), None, [].into_iter());
        doc.push(1, None, "details", None, None, [].into_iter());
        doc.finish();
        assert_eq!(nodes(doc.query(0, W::ById("same".into()))), [3]);
        doc.begin();
        doc.push(3, None, "button", Some("same"), None, [].into_iter());
        doc.finish();
        assert_eq!(nodes(doc.query(0, W::ById("same".into()))), [3]);
        assert!(nodes(doc.query(0, W::All(".row".into()))).is_empty());
        assert!(matches!(doc.query(3, W::Parent), V::Missing));
        assert!(matches!(
            doc.query(3, W::Attribute("role".into())),
            V::Missing
        ));
        assert!(matches!(doc.query(2, W::LocalName), V::Missing));
    }
    #[test]
    fn attribute_selectors_read_the_current_mount() {
        let mut doc = ListenerDocument::default();
        for role in [Some("tab"), Some("option"), None] {
            doc.begin();
            doc.push(1, None, "div", None, None, [].into_iter());
            doc.push(
                2,
                Some(1),
                "button",
                Some("page"),
                role,
                ["item"].into_iter(),
            );
            if role.is_some() {
                doc.data_attributes(
                    2,
                    &[
                        ("data-empty".into(), "".into()),
                        ("data-key".into(), "a ] b".into()),
                    ],
                );
            }
            doc.push(3, Some(2), "span", None, None, [].into_iter());
            doc.finish();
            let tab = role == Some("tab");
            for s in [
                "button[role=\"tab\"]",
                "div > .item[ROLE = 'tab'][data-key='a ] b']",
                "[role=tab][data-empty]",
            ] {
                assert!(matches!(doc.query(2,W::Matches(s.into())),V::Bool(b) if b==tab));
                for (key, op) in [
                    (1, W::First(s.into())),
                    (0, W::All(s.into())),
                    (3, W::Closest(s.into())),
                ] {
                    assert!(match doc.query(key, op) {
                        V::Missing => key == 3 && !tab,
                        V::Nodes(v) =>
                            if tab {
                                v == [2]
                            } else {
                                key != 3 && v.is_empty()
                            },
                        _ => false,
                    });
                }
            }
            for s in ["[role]", "[DATA-empty='']"] {
                assert!(
                    matches!(doc.query(2,W::Matches(s.into())),V::Bool(b) if b==role.is_some())
                );
            }
            for s in [
                "[data-*]",
                "[role=]",
                "[role~=tab]",
                "[role='tab]",
                "[role=tab i]",
            ] {
                assert!(matches!(
                    doc.query(2, W::Matches(s.into())),
                    V::InvalidSelector
                ));
            }
        }
    }
}
