use ruvis::ui::{self, Change, Handle, Role, Scene, Visual, taffy::prelude::*};
use std::collections::{BTreeMap, BTreeSet, HashMap};

const _: () = assert!(ui::CONTRACT_VERSION == 1);
type Row = BTreeMap<String, String>;
#[derive(Default)]
struct Model {
    fields: Row,
    lists: BTreeMap<String, Vec<Row>>,
    switches: usize,
}
enum Extras {
    Panel(ui::Decoration, bool),
    Text(ui::TextStyle),
}
#[derive(Clone, Debug, PartialEq)]
struct Inline(&'static str, f32, bool);
impl Inline {
    fn parse(key: &'static str, value: &str) -> Result<Option<Self>, String> {
        let v = value.trim();
        if v.is_empty() {
            return Ok(None);
        }
        let ratio = matches!(key, "flex-grow" | "flex-shrink");
        let percent = v.ends_with('%');
        let raw = if ratio {
            v
        } else {
            v.strip_suffix('%')
                .or_else(|| v.strip_suffix("px"))
                .unwrap_or(v)
        };
        let n = raw
            .parse::<f32>()
            .ok()
            .filter(|x| {
                x.is_finite()
                    && (*x >= 0. || matches!(key, "left" | "top" | "right" | "bottom" | "margin"))
            })
            .ok_or_else(|| format!("Invalid inline {key}: {value}"))?;
        Ok(Some(Self(key, if percent { n / 100. } else { n }, percent)))
    }
    fn apply(&self, s: &mut Style) {
        let Self(k, n, p) = *self;
        macro_rules! set {
            ($slot:expr) => {
                $slot = if p { percent(n) } else { length(n) }
            };
        }
        match k {
            "width" => set!(s.size.width),
            "height" => set!(s.size.height),
            "min-width" => set!(s.min_size.width),
            "min-height" => set!(s.min_size.height),
            "max-width" => set!(s.max_size.width),
            "max-height" => set!(s.max_size.height),
            "left" => set!(s.inset.left),
            "right" => set!(s.inset.right),
            "top" => set!(s.inset.top),
            "bottom" => set!(s.inset.bottom),
            "gap" => {
                set!(s.gap.width);
                set!(s.gap.height)
            }
            "padding" => {
                set!(s.padding.left);
                set!(s.padding.right);
                set!(s.padding.top);
                set!(s.padding.bottom)
            }
            "margin" => {
                set!(s.margin.left);
                set!(s.margin.right);
                set!(s.margin.top);
                set!(s.margin.bottom)
            }
            "flex-basis" => set!(s.flex_basis),
            "flex-grow" => s.flex_grow = n,
            "flex-shrink" => s.flex_shrink = n,
            _ => unreachable!(),
        }
    }
}
struct Template {
    inline: &'static [(&'static str, &'static str)],
    disabled: Option<&'static str>,
    mask: usize,
    system: bool,
    select: fn(usize, usize, usize) -> usize,
    parent: Option<usize>,
    label: Option<&'static str>,
    transition: &'static [u32],
    editor: Option<&'static str>,
    popup: Option<(&'static str, u32, u32)>,
    list: Option<&'static str>,
    key: Option<&'static str>,
    condition: Option<&'static str>,
    text: Option<&'static str>,
    event: Option<&'static str>,
    switch: Option<(usize, &'static str)>,
    style: fn(usize) -> (Style, Visual, Extras),
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Key(usize, String);
struct Desired {
    key: Key,
    parent: Option<Key>,
    text: Option<String>,
    inline: Vec<Inline>,
    disabled: bool,
}
struct Mounted {
    handle: Handle,
    instance: u64,
    parent: Option<Key>,
    variant: usize,
    text: Option<String>,
    inline: Vec<Inline>,
    disabled: bool,
}
struct Live {
    appearance: ui::Appearance,
    watched: Vec<Key>,
    specs: Vec<Template>,
    order: Vec<Key>,
    mounted: BTreeMap<Key, Mounted>,
    listeners: HashMap<Handle, Key>,
    serial: u64,
    animations: HashMap<Handle, ui::ClockId>,
    overlay: Option<(&'static str, Handle)>,
}
impl Live {
    fn new() -> Self {
        Self {
            specs: templates(),
            appearance: ui::Appearance::Light,
            watched: vec![],
            order: vec![],
            mounted: BTreeMap::new(),
            listeners: HashMap::new(),
            serial: 0,
            animations: HashMap::new(),
            overlay: None,
        }
    }

    // Resolve and validate all links before touching the scene.
    fn plan<'m>(&self, model: &'m Model) -> Result<Vec<Desired>, String> {
        let mut result = vec![];
        let mut scopes: Vec<Vec<(Key, Option<&'m Row>)>> = vec![vec![]; self.specs.len()];
        for (i, t) in self.specs.iter().enumerate() {
            if let Some((id, ..)) = t.popup
                && self.overlay.map(|x| x.0) != Some(id)
            {
                continue;
            }
            let parents = match t.parent {
                None => vec![(None, None)],
                Some(p) => scopes[p]
                    .iter()
                    .map(|(k, r)| (Some(k.clone()), *r))
                    .collect(),
            };
            for (parent, inherited) in parents {
                let mut keys = BTreeSet::new();
                let mut visit = |row: Option<&'m Row>| -> Result<(), String> {
                    let key = if let Some(field) = t.key {
                        let id = row
                            .and_then(|r| r.get(field))
                            .filter(|v| !v.is_empty())
                            .ok_or_else(|| format!("Missing key {field}"))?;
                        if !keys.insert(id) {
                            return Err(format!("Duplicate key {id}"));
                        }
                        id.clone()
                    } else {
                        parent.as_ref().map(|p| p.1.clone()).unwrap_or_default()
                    };
                    let read = |path: &str| {
                        let value = match path.strip_prefix('.') {
                            Some(field) => row.and_then(|r| r.get(field)),
                            None => model.fields.get(path),
                        };
                        value
                            .cloned()
                            .ok_or_else(|| format!("Missing state {path}"))
                    };
                    if let Some(condition) = t.condition {
                        match read(condition)?.as_str() {
                            "false" => return Ok(()),
                            "true" => {}
                            _ => return Err(format!("Expected boolean {condition}")),
                        }
                    }
                    let key = Key(i, key);
                    let text = t.editor.or(t.text).map(read).transpose()?;
                    let mut inline = Vec::new();
                    for &(key, field) in t.inline {
                        if let Some(item) = Inline::parse(key, &read(field)?)? {
                            inline.push(item)
                        }
                    }
                    let disabled = match t.disabled {
                        None | Some("false") => false,
                        Some("true") => true,
                        Some(k) => read(k)?
                            .parse::<bool>()
                            .map_err(|_| format!("Expected boolean {k}"))?,
                    };
                    scopes[i].push((key.clone(), row));
                    result.push(Desired {
                        key,
                        parent: parent.clone(),
                        text,
                        inline,
                        disabled,
                    });
                    Ok(())
                };
                if let Some(list) = t.list {
                    for row in model
                        .lists
                        .get(list)
                        .ok_or_else(|| format!("Missing list {list}"))?
                    {
                        visit(Some(row))?;
                    }
                } else {
                    visit(inherited)?
                }
            }
        }
        Ok(result)
    }
    fn needs_refresh(&self, scene: &Scene, model: &Model) -> bool {
        if self.appearance != scene.appearance() {
            return true;
        }
        self.watched.iter().any(|k| {
            let m = &self.mounted[k];
            let t = &self.specs[k.0];
            if !t.system && t.mask == 0 {
                return false;
            }
            let state = scene.control_state(m.handle).unwrap_or_default();
            let flags = if m.disabled {
                8
            } else {
                state.hover as usize
                    | ((state.pressed as usize) << 1)
                    | ((state.focus_visible as usize) << 2)
            };
            let theme = usize::from(t.system && scene.appearance() == ui::Appearance::Dark);
            let parent = m.parent.as_ref().map_or(0, |k| self.mounted[k].variant);
            m.variant != (t.select)(model.switches * 2 + theme, parent, flags & t.mask)
        })
    }
    fn sync(&mut self, scene: &mut Scene, model: &Model) -> Result<(), String> {
        if model.switches >= (1usize << SWITCH_COUNT) {
            return Err("Unknown switch state".into());
        }
        let desired = self.plan(model)?;
        // Ruvis appends children. Retain the longest desired prefix that can
        // stay in order after removals. Preserve logical IDs across moves.
        let positions: BTreeMap<_, _> = self
            .order
            .iter()
            .enumerate()
            .map(|(i, k)| (k.clone(), i))
            .collect();
        let mut cursor = BTreeMap::new();
        let mut keep = BTreeSet::new();
        for d in &desired {
            let start = cursor.entry(d.parent.clone()).or_insert(0);
            if d.parent.as_ref().is_none_or(|k| keep.contains(k))
                && let Some(pos) = positions.get(&d.key).filter(|pos| **pos >= *start)
            {
                keep.insert(d.key.clone());
                *start = pos + 1;
            } else {
                *start = usize::MAX
            }
        }
        let mut old = std::mem::take(&mut self.mounted);
        for (k, m) in &old {
            if !keep.contains(k) && m.parent.as_ref().is_some_and(|p| keep.contains(p)) {
                if scene.properties(m.handle).is_ok() {
                    scene.remove(m.handle).map_err(|e| format!("{e:?}"))?;
                }
            }
        }
        self.animations.retain(|h, _| scene.properties(*h).is_ok());
        self.listeners.clear();
        self.order.clear();
        self.watched.clear();
        self.appearance = scene.appearance();
        let mut changes = vec![];
        let mut extras = vec![];
        for d in desired {
            let t = &self.specs[d.key.0];
            if t.mask & 7 != 0 {
                self.watched.push(d.key.clone());
            }
            let prev = old.remove(&d.key);
            let state = prev
                .as_ref()
                .filter(|_| t.mask & 7 != 0)
                .and_then(|p| scene.control_state(p.handle).ok())
                .unwrap_or_default();
            let flags = if d.disabled {
                8
            } else {
                state.hover as usize
                    | ((state.pressed as usize) << 1)
                    | ((state.focus_visible as usize) << 2)
            };
            let theme = usize::from(t.system && scene.appearance() == ui::Appearance::Dark);
            let parent = d.parent.as_ref().map_or(0, |k| self.mounted[k].variant);
            let variant = (t.select)(model.switches * 2 + theme, parent, flags & t.mask);
            if keep.contains(&d.key)
                && let Some(p) = &prev
                && p.variant == variant
                && p.text == d.text
                && p.inline == d.inline
                && p.disabled == d.disabled
                && t.switch.is_none()
            {
                if t.event.is_some() {
                    self.listeners.insert(p.handle, d.key.clone());
                }
                self.order.push(d.key.clone());
                self.mounted.insert(d.key, prev.unwrap());
                continue;
            }
            let (mut layout, mut visual, extra) = (t.style)(variant);
            for binding in &d.inline {
                binding.apply(&mut layout)
            }
            if let (Some(text), Visual::Text(value, ..)) = (&d.text, &mut visual) {
                value.clone_from(text);
            }
            let instance = prev.as_ref().map(|m| m.instance).unwrap_or_else(|| {
                self.serial += 1;
                self.serial
            });
            let h = if keep.contains(&d.key) || d.parent.is_none() {
                let h = prev.as_ref().map_or(scene.root(), |p| p.handle);
                let restyle = prev
                    .as_ref()
                    .is_none_or(|p| p.variant != variant || p.inline != d.inline);
                if restyle && t.popup.is_none() {
                    changes.push(Change::Layout(h, Box::new(layout)))
                }
                if restyle || prev.as_ref().is_some_and(|p| p.text != d.text) {
                    if let Some(id) = self.animations.remove(&h) {
                        scene.stop(id);
                    }
                    let ms = t.transition[variant];
                    if ms > 0
                        && prev.is_some()
                        && let Visual::Panel(ui::Ink::Rgb(to), radius) = &visual
                        && let Ok((Visual::Panel(ui::Ink::Rgb(from), _), _)) = scene.properties(h)
                        && from != to
                    {
                        let (from, to, radius) = (*from, *to, *radius);
                        let clock = scene
                            .animate(
                                h,
                                std::time::Duration::from_millis(ms.into()),
                                move |s, h, p| {
                                    let channel = |shift: u32| {
                                        let a = ((from >> shift) & 255) as f32;
                                        let b = ((to >> shift) & 255) as f32;
                                        ((a + (b - a) * p).round() as u32) << shift
                                    };
                                    let color = channel(16) | channel(8) | channel(0);
                                    s.apply(vec![Change::Visual(
                                        h,
                                        Visual::Panel(ui::Ink::Rgb(color), radius),
                                    )])
                                    .unwrap();
                                },
                            )
                            .unwrap();
                        self.animations.insert(h, clock);
                    } else {
                        changes.push(Change::Visual(h, visual))
                    }
                }
                h
            } else if let Some((_, w, h)) = t.popup {
                let owner = self.overlay.unwrap().1;
                scene
                    .popup(owner, w as f32, h as f32, visual)
                    .expect("validated popup owner")
            } else {
                scene
                    .append(
                        self.mounted[d.parent.as_ref().unwrap()].handle,
                        layout,
                        visual,
                    )
                    .unwrap()
            };
            extras.push((h, extra, d.disabled));
            if t.editor.is_some() {
                let value = d.text.as_deref().unwrap();
                if scene.editor(h).is_none_or(|e| e.text() != value) {
                    scene.text_field(h, t.label.unwrap(), value).unwrap();
                }
            } else if let Some((index, label)) = t.switch {
                scene
                    .control(
                        h,
                        t.label.unwrap_or(label),
                        Role::Switch(model.switches & (1 << index) != 0),
                    )
                    .unwrap();
            } else if let Some(event) = t.event {
                scene
                    .control(
                        h,
                        t.label
                            .map(str::to_owned)
                            .unwrap_or_else(|| format!("{} {}", event, d.key.1)),
                        Role::Button,
                    )
                    .unwrap();
            }
            if t.switch.is_some() || t.event.is_some() {
                self.listeners.insert(h, d.key.clone());
            }
            self.order.push(d.key.clone());
            self.mounted.insert(
                d.key,
                Mounted {
                    handle: h,
                    parent: d.parent,
                    instance,
                    variant,
                    text: d.text,
                    inline: d.inline,
                    disabled: d.disabled,
                },
            );
        }
        if !changes.is_empty() {
            scene.apply(changes).map_err(|e| format!("{e:?}"))?
        }
        for (h, extra, disabled) in extras {
            let err = |e| format!("Native style error: {e:?}");
            scene.set_disabled(h, disabled).map_err(err)?;
            match extra {
                Extras::Panel(dec, scroll) => {
                    scene.set_decoration(h, dec).map_err(err)?;
                    scene.set_scroll_y(h, scroll).map_err(err)?
                }
                Extras::Text(text) => scene.set_text_style(h, text).map_err(err)?,
            }
        }
        Ok(())
    }

    fn popup_action(
        &mut self,
        scene: &mut Scene,
        model: &Model,
        h: Handle,
    ) -> Result<bool, String> {
        let Some(k) = self.listeners.get(&h) else {
            return Ok(false);
        };
        let Some((id, op)) = self.specs[k.0].event.and_then(|s| s.split_once('.')) else {
            return Ok(false);
        };
        if op == "show()"
            && scene.active_popup().is_none()
            && scene.bounds(h).ok().flatten().is_some()
        {
            self.overlay = Some((id, h));
            self.sync(scene, model)?;
        } else if op == "close()" && self.overlay.map(|x| x.0) == Some(id) {
            self.overlay = None;
            scene.dismiss();
            self.sync(scene, model)?;
        }
        Ok(true)
    }

    fn dispatch(
        &self,
        model: &mut Model,
        h: Handle,
        action: impl FnOnce(&mut Model, &str, &str),
    ) -> bool {
        let Some(key) = self.listeners.get(&h) else {
            return false;
        };
        let spec = &self.specs[key.0];
        if let Some((bit, _)) = spec.switch {
            model.switches ^= 1 << bit;
        } else if let Some(event) = spec.event {
            if event.contains('.') {
                return false;
            }
            action(model, event, &key.1)
        }
        true
    }
}
