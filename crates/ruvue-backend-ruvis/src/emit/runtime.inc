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
enum Inline {
    Measure(&'static str, f32, bool),
    Hidden,
    Paint(&'static str, u32, bool),
}
impl Inline {
    fn parse(key: &'static str, value: &str) -> Result<Option<Self>, String> {
        let v = value.trim();
        if key == "v-show" {
            return match v {
                "true" => Ok(None),
                "false" => Ok(Some(Self::Hidden)),
                _ => Err("Expected a boolean v-show value".into()),
            };
        }
        if !v.is_empty() && matches!(key, "color" | "background") {
            if v == "transparent" {
                return Ok(Some(Self::Paint(key, 0, true)));
            }
            let hex = v
                .strip_prefix('#')
                .filter(|h| {
                    matches!(h.len(), 3 | 6 | 8) && h.bytes().all(|b| b.is_ascii_hexdigit())
                })
                .ok_or_else(|| format!("Invalid inline {key}: {v}"))?;
            let expanded = if hex.len() == 3 {
                hex.chars().flat_map(|c| [c, c]).collect()
            } else {
                hex.to_owned()
            };
            return Ok(Some(Self::Paint(
                key,
                u32::from_str_radix(&expanded, 16).unwrap(),
                hex.len() == 8,
            )));
        }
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
        Ok(Some(Self::Measure(
            key,
            if percent { n / 100. } else { n },
            percent,
        )))
    }
    fn apply(&self, s: &mut Style, visual: &mut Visual) {
        let (k, n, p) = match *self {
            Self::Hidden => {
                s.display = Display::None;
                return;
            }
            Self::Paint(key, color, alpha) => {
                let ink = if alpha {
                    ui::Ink::Rgba(color)
                } else {
                    ui::Ink::Rgb(color)
                };
                match (key, &mut *visual) {
                    ("color", Visual::Text(_, _, _, c)) => *c = ink,
                    ("background", Visual::Panel(c, _)) => *c = ink,
                    ("background", Visual::Empty) => *visual = Visual::Panel(ink, 0.),
                    _ => {}
                }
                return;
            }
            Self::Measure(k, n, p) => (k, n, p),
        };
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
#[derive(Clone, Copy)]
struct Effects {
    gradient: Option<ui::LinearGradient>,
    z: i32,
    opacity: f32,
    transform: ui::Affine,
    opacity_ms: u32,
    transform_ms: u32,
}
fn solid(v: &Visual) -> Option<u32> {
    match v {
        Visual::Panel(ui::Ink::Rgb(c), _) | Visual::Text(_, _, _, ui::Ink::Rgb(c)) => Some(*c),
        _ => None,
    }
}
struct Template {
    effects: fn(usize) -> Effects,
    language: Option<&'static str>,
    generation: Option<&'static str>,
    label_field: Option<&'static str>,
    inline: &'static [(&'static str, &'static str)],
    disabled: Option<&'static str>,
    mask: usize,
    class_fields: &'static [&'static str],
    system: bool,
    select: fn(usize, usize, usize) -> usize,
    parent: Option<usize>,
    label: Option<&'static str>,
    transition: &'static [u32],
    local_colors: &'static [bool],
    model_owner: Option<(usize, &'static str)>,
    editor: Option<&'static str>,
    popup: Option<(&'static str, u32, u32)>,
    list: Option<&'static str>,
    key: Option<&'static str>,
    condition: Option<&'static str>,
    text: Option<&'static str>,
    event: Option<&'static str>,
    switch: Option<(usize, &'static str)>,
    style: fn(usize, [f32; 2]) -> (Style, Visual, Extras),
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Key(usize, String);
struct Desired {
    key: Key,
    parent: Option<Key>,
    text: Option<String>,
    inline: Vec<Inline>,
    disabled: bool,
    classes: usize,
    generation: Option<String>,
    label: Option<String>,
}
struct Mounted {
    handle: Handle,
    instance: u64,
    parent: Option<Key>,
    variant: usize,
    text: Option<String>,
    inline: Vec<Inline>,
    disabled: bool,
    classes: usize,
    generation: Option<String>,
    label: Option<String>,
}
fn style_group(viewport: [f32; 2], switches: usize, theme: usize) -> usize {
    let width = viewport[0];
    let band = BREAKPOINTS.partition_point(|&n| (n as f32) < width)
        + BREAKPOINTS.partition_point(|&n| (n as f32) <= width);
    ((band << SWITCH_COUNT) + switches) * 2 + theme
}
struct Live {
    viewport: [f32; 2],
    appearance: ui::Appearance,
    watched: Vec<Key>,
    specs: Vec<Template>,
    order: Vec<Key>,
    mounted: BTreeMap<Key, Mounted>,
    listeners: HashMap<Handle, Key>,
    serial: u64,
    motion: HashMap<(Handle, usize), ui::ClockId>,
    animations: HashMap<Handle, ui::ClockId>,
    overlay: Option<(&'static str, Handle)>,
}
impl Live {
    fn new() -> Self {
        Self {
            specs: templates(),
            viewport: [0.; 2],
            appearance: ui::Appearance::Light,
            watched: vec![],
            order: vec![],
            mounted: BTreeMap::new(),
            listeners: HashMap::new(),
            serial: 0,
            animations: HashMap::new(),
            motion: HashMap::new(),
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
                    let generation = t.generation.map(read).transpose()?;
                    let label = t
                        .label_field
                        .map(read)
                        .transpose()?
                        .or_else(|| t.label.map(str::to_owned));
                    if label.as_ref().is_some_and(|s| s.trim().is_empty()) {
                        return Err("Expected a nonempty accessible label".into());
                    }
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
                    let mut classes = 0;
                    for (index, path) in t.class_fields.iter().enumerate() {
                        match read(path)?.as_str() {
                            "true" => classes |= 1 << (index + 4),
                            "false" => {}
                            _ => return Err(format!("Expected boolean class field {path}")),
                        }
                    }
                    scopes[i].push((key.clone(), row));
                    result.push(Desired {
                        key,
                        parent: parent.clone(),
                        text,
                        inline,
                        disabled,
                        classes,
                        generation,
                        label,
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
        if self.viewport != scene.logical_size() || self.appearance != scene.appearance() {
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
            m.variant
                != (t.select)(
                    style_group(scene.logical_size(), model.switches, theme),
                    parent,
                    (flags & t.mask) | m.classes,
                )
        })
    }
    fn sync(&mut self, scene: &mut Scene, model: &Model) -> Result<(), String> {
        if model.switches >= (1usize << SWITCH_COUNT) {
            return Err("Unknown switch state".into());
        }
        let mut dialogs = self
            .specs
            .iter()
            .filter_map(|t| t.popup.map(|p| p.0))
            .filter(|id| model.fields.get(*id).is_some_and(|v| v == "true"));
        let requested = dialogs.next();
        if dialogs.next().is_some() {
            return Err("Only one modal dialog can be active".into());
        }
        if requested != self.overlay.map(|o| o.0) {
            if self.overlay.take().is_some() {
                scene.dismiss();
            }
            self.overlay = requested.map(|id| (id, scene.focused().unwrap_or(scene.root())));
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
        self.motion.retain(|(h, _), _| scene.properties(*h).is_ok());
        self.animations.retain(|h, _| scene.properties(*h).is_ok());
        self.listeners.clear();
        self.order.clear();
        self.watched.clear();
        let resized = self.viewport != scene.logical_size();
        self.viewport = scene.logical_size();
        self.appearance = scene.appearance();
        let mut changes = vec![];
        let mut extras = vec![];
        for mut d in desired {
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
            let variant = (t.select)(
                style_group(scene.logical_size(), model.switches, theme),
                parent,
                (flags & t.mask) | d.classes,
            );
            if !t.local_colors[variant]
                && !d
                    .inline
                    .iter()
                    .any(|v| matches!(v, Inline::Paint("color", ..)))
                && let Some(parent) = &d.parent
                && let Some(color) = self.mounted[parent]
                    .inline
                    .iter()
                    .find(|v| matches!(v, Inline::Paint("color", ..)))
            {
                d.inline.push(color.clone());
            }
            if !resized
                && keep.contains(&d.key)
                && let Some(p) = &prev
                && p.variant == variant
                && p.generation == d.generation
                && p.label == d.label
                && p.text == d.text
                && p.inline == d.inline
                && p.disabled == d.disabled
                && p.classes == d.classes
                && t.switch.is_none()
            {
                if t.event.is_some() {
                    self.listeners.insert(p.handle, d.key.clone());
                }
                self.order.push(d.key.clone());
                self.mounted.insert(d.key, prev.unwrap());
                continue;
            }
            let (mut layout, mut visual, extra) = (t.style)(variant, scene.logical_size());
            for binding in &d.inline {
                binding.apply(&mut layout, &mut visual)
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
                let restyle = resized
                    || prev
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
                        && let Some(to) = solid(&visual)
                        && let Ok((old, _)) = scene.properties(h)
                        && let Some(from) = solid(old)
                        && from != to
                    {
                        let target = visual.clone();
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
                                        match target.clone() {
                                            Visual::Panel(_, radius) => {
                                                Visual::Panel(ui::Ink::Rgb(color), radius)
                                            }
                                            Visual::Text(s, size, w, _) => {
                                                Visual::Text(s, size, w, ui::Ink::Rgb(color))
                                            }
                                            _ => unreachable!(),
                                        },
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
                    .map_err(|e| format!("Cannot open dialog: {e:?}"))?
            } else {
                scene
                    .append(
                        self.mounted[d.parent.as_ref().unwrap()].handle,
                        layout,
                        visual,
                    )
                    .unwrap()
            };
            let fx = (t.effects)(variant);
            let old = prev
                .as_ref()
                .filter(|m| m.handle == h)
                .map(|m| (t.effects)(m.variant));
            if old.map_or(0, |o| o.z) != fx.z {
                scene
                    .set_z_index(h, fx.z)
                    .map_err(|e| format!("Stacking: {e:?}"))?;
            }
            if old.and_then(|o| o.gradient) != fx.gradient {
                scene
                    .set_gradient(h, fx.gradient)
                    .map_err(|e| format!("Gradient: {e:?}"))?;
            }
            for (index, changed, ms, target) in [
                (
                    0,
                    old.map_or(1., |o| o.opacity) != fx.opacity,
                    fx.opacity_ms,
                    ui::Transition::Opacity(fx.opacity),
                ),
                (
                    1,
                    old.map_or_else(ui::Affine::default, |o| o.transform) != fx.transform,
                    fx.transform_ms,
                    ui::Transition::Transform(fx.transform),
                ),
            ] {
                if !changed {
                    continue;
                }
                if let Some(id) = self.motion.remove(&(h, index)) {
                    scene.stop(id);
                }
                if old.is_some() && ms > 0 {
                    let id = scene
                        .transition(h, target, std::time::Duration::from_millis(ms.into()))
                        .map_err(|e| format!("Transition: {e:?}"))?;
                    self.motion.insert((h, index), id);
                } else if index == 0 {
                    scene.set_opacity(h, fx.opacity).unwrap();
                } else {
                    scene.set_transform(h, fx.transform).unwrap();
                }
            }
            extras.push((h, extra, d.disabled));
            if t.editor.is_some() {
                let value = d.text.as_deref().unwrap();
                if scene.editor(h).is_none_or(|e| e.text() != value)
                    || prev.as_ref().is_some_and(|p| p.label != d.label)
                {
                    scene
                        .text_field(h, d.label.as_deref().unwrap(), value)
                        .unwrap();
                }
            } else if let Some((index, label)) = t.switch {
                scene
                    .control(
                        h,
                        d.label.as_deref().unwrap_or(label),
                        Role::Switch(model.switches & (1 << index) != 0),
                    )
                    .unwrap();
            } else if let Some(event) = t.event {
                scene
                    .control(
                        h,
                        d.label
                            .clone()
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
                    classes: d.classes,
                    generation: d.generation,
                    label: d.label,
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
