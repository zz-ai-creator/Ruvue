//! Immutable logical element attributes available during a synchronous callback.
//! Never borrow Scene or retain a native handle across the worker boundary.
use super::{Selector, Tree, WebError, WebOp as W, WebValue as V};
use std::collections::HashMap;

#[derive(Default)]
struct Entry {
    element: Option<crate::events::Element>,
    focus_blocked: bool,
    disabled: bool,
    tab_index: Option<i8>,
    aria_states: [Option<bool>; 3],
    active_descendant: Option<Box<str>>,
    aria_checked: Option<bool>,
    html_rtl: bool,
    key: u64,
    parent: Option<u64>,
    text: std::ops::Range<usize>,
    tag: String,
    authored_role: Option<String>,
    placeholder: Option<Box<str>>,
    button_attrs: Option<Box<[Option<String>; 2]>>,
    id: String,
    classes: String,
}

#[derive(Default)]
#[doc(hidden)]
pub struct ListenerDocument {
    order: Vec<Entry>,
    content: String,
    open: Vec<usize>,
    // Choices are registered on mount. A projection can move a live instance.
    choices: HashMap<u64, crate::events::ScriptChoice>,
    scripts: HashMap<u64, Vec<crate::events::ScriptSite>>,
    positions: HashMap<u64, usize>,
    first_id: HashMap<String, u64>,
    cursor: usize,
    reindex: bool,
}

impl Tree for ListenerDocument {
    type Key = u64;
    fn parent(&self, key: &u64) -> Option<&u64> {
        self.get(key)?.parent.as_ref()
    }
    fn html_rtl(&self, key: &u64) -> bool {
        self.get(key).is_some_and(|node| node.html_rtl)
    }
    fn tag(&self, key: &u64) -> &str {
        self.get(key).map_or("", |n| n.tag.as_str())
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
        self.order.get(*self.positions.get(key)?)
    }
    pub fn set_html_rtl(&mut self, key: u64, rtl: bool) {
        if let Some(entry) = self.order[..self.cursor]
            .last_mut()
            .filter(|entry| entry.key == key)
        {
            entry.html_rtl = rtl;
        }
    }
    pub fn associate(&mut self, key: u64, element: crate::events::Element, focus_blocked: bool) {
        if let Some(i) = self.positions.get(&key) {
            self.order[*i].element = Some(element);
            self.order[*i].focus_blocked = focus_blocked;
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
    pub fn begin(&mut self) {
        self.cursor = 0;
        self.content.clear();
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
            entry.active_descendant = active.map(Into::into);
            entry.aria_checked = checked;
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
            self.order.push(Entry::default())
        }
        let entry = &mut self.order[i];
        entry.html_rtl = false;
        entry.disabled = false;
        entry.tab_index = None;
        entry.aria_states = [None; 3];
        entry.active_descendant = None;
        entry.aria_checked = None;
        entry.button_attrs = None;
        entry.placeholder = None;
        if entry.authored_role.as_deref() != authored_role {
            entry.authored_role = authored_role.map(str::to_owned);
        }
        let id = id.unwrap_or_default();
        if entry.key != key || entry.id != id {
            self.reindex = true;
            if entry.key != key {
                entry.element = None;
            }
            entry.key = key;
            id.clone_into(&mut entry.id);
        }
        entry.parent = parent;
        entry.text = self.content.len()..self.content.len();
        if entry.tag != tag {
            tag.clone_into(&mut entry.tag);
        }
        entry.classes.clear();
        for c in classes {
            if !entry.classes.is_empty() {
                entry.classes.push(' ');
            }
            entry.classes.push_str(c);
        }
    }
    pub fn register_choice(&mut self, key: u64, choice: crate::events::ScriptChoice) {
        if self.positions.contains_key(&key) {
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
        self.positions.clear();
        self.first_id.clear();
        for (i, node) in self.order.iter().enumerate() {
            self.positions.insert(node.key, i);
            if !node.id.is_empty() {
                self.first_id.entry(node.id.clone()).or_insert(node.key);
            }
        }
        self.choices
            .retain(|key, _| self.positions.contains_key(key));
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
        let Some(&index) = self.positions.get(&key) else {
            return V::Missing;
        };
        let node = &self.order[index];
        let one = |id: Option<u64>| id.map(|v| V::Nodes(vec![v])).unwrap_or(V::Missing);
        let mut children = self.order[index + 1..]
            .iter()
            .filter(|n| n.parent == Some(key))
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
            W::TemplatePhase(name, capture) => V::Classes(
                self.scripts
                    .get(&key)
                    .into_iter()
                    .flatten()
                    .filter_map(|s| s.token(&name, capture))
                    .collect(),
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
            W::EventPath(bubbles, name) => {
                let path = std::iter::successors(Some(key), |k| self.parent(k).copied())
                    .take(self.order.len())
                    .collect();
                V::event_path(path, bubbles, &name)
            }
            W::Parent => one(node.parent),
            W::Children => V::Nodes(children.collect()),
            W::ChildCount => V::Number(children.count() as f64),
            W::ChildAt(i) => one(children.nth(i)),
            W::LastChild => one(children.next_back()),
            W::NamedItem(id) => one(children.find(|k| self.id(k) == Some(id.as_str()))),
            W::Next => one(self.order[index + 1..]
                .iter()
                .find(|n| n.parent == node.parent)
                .map(|n| n.key)),
            W::Previous => one(self.order[..index]
                .iter()
                .rev()
                .find(|n| n.parent == node.parent)
                .map(|n| n.key)),
            W::Contains(k) => V::Bool(self.ancestors(k).any(|id| id == key)),
            W::Matches(_) => V::Bool(selector.unwrap().matches(self, &key)),
            W::Closest(_) => one(self
                .ancestors(key)
                .find(|k| selector.as_ref().unwrap().matches(self, k))),
            W::TextContent => V::Text(self.content[node.text.clone()].to_owned()),
            W::Disabled => V::Bool(node.disabled),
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
                V::Text(node.classes.clone())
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
        let V::EventPath(path, steps, true) = doc.query(3, W::EventPath(true, "click".into()))
        else {
            panic!("missing path")
        };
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
        let V::EventPath(_, load, false) = doc.query(3, W::EventPath(true, "load".into())) else {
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
        let V::EventPath(_, steps, true) = doc.query(3, W::EventPath(false, "focus".into())) else {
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
}
