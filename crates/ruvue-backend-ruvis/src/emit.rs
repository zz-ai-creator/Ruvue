use super::*;
mod live;
pub use live::LibraryPart;
mod revision;
pub use live::{
    Program, WatchFrame, WatchState, compile_development, compile_for_renderer, compile_live,
    compile_program, compile_project, compile_test_program, compile_watch,
};
pub use revision::{WatchRevision, WatchTimings};
use ruvue_compiler::{Content, Property, Role, UiNode};
use std::fmt::Write;
use std::sync::Arc;

// Local to a single lowering pass, with a fixed rule set and switch order.
#[derive(Serialize, PartialEq, Eq, PartialOrd, Ord)]
struct StyleInputs<'a> {
    parent: Option<usize>,
    inherited: Vec<usize>,
    paths: Option<std::collections::BTreeSet<String>>,
    reads: Option<Vec<String>>,
    tag: &'a str,
    source: &'a str,
    root: bool,
    scopes: &'a [usize],
    literals: Vec<(&'a str, &'a str)>,
    switches: Vec<(&'a str, usize)>,
    classes: Vec<&'a str>,
    // Identical siblings can have different descendant selector targets.
    // Revision reuse already compares the selected rule list separately.
    #[serde(skip)]
    unreachable: Vec<usize>,
}
type Lookup = BTreeMap<(usize, usize, usize), usize>;

#[derive(Clone, Debug, Serialize)]
pub enum StaticProperty {
    Pixels(f32),
    Resource(usize),
}

#[derive(Clone, Debug, Serialize)]
pub struct StaticNode {
    pub id: usize,
    pub parent: Option<usize>,
    #[serde(skip)]
    source_tag: String,
    #[serde(skip)]
    component_sites: Vec<usize>,
    #[serde(skip)]
    source_module: Option<usize>,
    pub primitive: String,
    styles: Arc<[crate::style::Style]>,
    #[serde(skip)]
    live_styles: Arc<[crate::style::Style]>,
    #[serde(skip)]
    lookup: Arc<Lookup>,
    #[serde(skip)]
    style_owner: usize,
    #[serde(skip)]
    themed: bool,
    #[serde(skip)]
    motion_sensitive: bool,
    viewport_sensitive: bool,
    #[serde(skip)]
    inherited_ids: Vec<usize>,
    #[serde(skip)]
    state_mask: usize,
    #[serde(skip)]
    relations: Vec<[usize; 4]>,
    class_fields: Vec<String>,
    query_classes: Vec<(String, usize, usize)>,
    pub properties: BTreeMap<String, StaticProperty>,
    pub byte: usize,
}

fn appearance_query(rule: &ruvue_css::StyleRule) -> bool {
    rule.prefers_dark.is_some()
        || rule
            .values
            .iter()
            .flat_map(|d| d.keyframes.iter().flatten())
            .any(|set| set.prefers_dark.is_some())
}
fn viewport_sensitive_rule(rule: &ruvue_css::StyleRule) -> bool {
    rule.media.is_some()
        || rule.media_upper.is_some()
        || rule.landscape.is_some()
        || !rule.viewport_ranges.empty()
        || viewport_sensitive_keyframes(rule)
}

fn viewport_sensitive_keyframes(rule: &ruvue_css::StyleRule) -> bool {
    rule.values
        .iter()
        .flat_map(|d| d.keyframes.iter().flatten())
        .any(|f| {
            f.media.is_some()
                || f.media_upper.is_some()
                || f.landscape.is_some()
                || !f.viewport_ranges.empty()
        })
}

fn motion_sensitive_rule(rule: &ruvue_css::StyleRule) -> bool {
    rule.reduced_motion.is_some()
        || rule
            .values
            .iter()
            .flat_map(|d| d.keyframes.iter().flatten())
            .any(|f| f.reduced_motion.is_some())
}

#[derive(Debug, Serialize)]
pub struct StaticUi {
    #[serde(skip)]
    pub features: RendererFeatures,
    motion_media: bool,
    orientation_media: bool,
    breakpoints: Vec<f32>,
    extra_axes: [Vec<f32>; 3],
    nodes: Vec<StaticNode>,
    resources: Vec<String>,
    switches: Vec<String>,
    controls: BTreeMap<usize, usize>,
}

// Keep the emitter's supported surface narrower than the general checker.
fn profile() -> Capabilities {
    let mut primitives = BTreeMap::new();
    for (name, lengths, string) in [
        ("$document", &["width", "height"][..], Some("title")),
        ("div", &[][..], None),
        ("text", &[][..], Some("text")),
        ("surface", &[][..], None),
        ("img", &["width", "height"][..], None),
    ] {
        let mut contract = Contract {
            slot: !matches!(name, "text" | "img" | "surface"),
            ..Default::default()
        };
        for (key, ty) in lengths
            .iter()
            .map(|&k| (k, ValueType::Length))
            .chain(string.map(|k| (k, ValueType::String)))
        {
            contract.properties.insert(
                key.into(),
                Property {
                    access: Access::Input,
                    required: key == "text",
                    ty,
                },
            );
        }
        if name == "$document" {
            contract.properties.insert(
                "tab-boundary".into(),
                Property {
                    access: Access::Input,
                    required: false,
                    ty: ValueType::String,
                },
            );
        }
        primitives.insert(
            name.into(),
            Primitive {
                contract,
                default_model: None,
                content: (name == "text").then(|| "text".into()),
            },
        );
    }
    Capabilities {
        version: CAPABILITY_VERSION,
        roots: ["$document".into()].into(),
        primitives,
    }
}

/// Compile a standalone, script-free template. Fail closed on unsupported behavior.
pub fn compile_static(path: &Path) -> Result<StaticUi, Diagnostic> {
    compile_with_switches(path, &[])
}

/// Bind switch models to native boolean switches in a script-free host.
pub fn compile_with_switches(path: &Path, switches: &[&str]) -> Result<StaticUi, Diagnostic> {
    let (src, mut component) = live::read(path)?;
    crate::style::prepare(&mut component.styles);
    if component.setup_byte != 0 {
        return Err(Diagnostic::new(
            path,
            &src,
            component.setup_byte,
            "Static emission requires a script-free template".into(),
        ));
    }
    document_boxes(&mut component);
    lower(&component, switches, |at, m| {
        Diagnostic::new(path, &src, at, m)
    })
}

// Keep native window metadata on the viewport. The implicit body owns the fragment.
mod generated;
fn document_boxes(c: &mut Component) {
    generated::expand(c);
    if c.root.tag != "$document" {
        return;
    }
    let root = &mut c.root;
    let mut viewport = UiNode {
        imported: false,
        source_tag: "$viewport".into(),
        tag: "$document".into(),
        component_sites: vec![],
        scopes: root.scopes.clone(),
        flow: ruvue_compiler::Flow::Always,
        byte: root.byte,
        root: true,
        attributes: vec![],
        children: vec![],
        inline_children: vec![],
        content: None,
        conditional: false,
        raw_text: None,
        origin: root.origin.clone(),
    };
    let mut html = viewport.clone();
    html.tag = "div".into();
    html.root = false;
    html.source_tag = "html".into();
    (viewport.attributes, root.attributes) = std::mem::take(&mut root.attributes)
        .into_iter()
        // The native root receives keyboard input when focus is empty.
        // Keep window handlers there even when CSS inserts document boxes.
        .partition(|a| {
            matches!(a.name.as_str(), "width" | "height" | "title")
                || matches!(
                    a.name.split('.').next(),
                    Some(
                        "keydown"
                            | "keyup"
                            | "selectionchange"
                            | "resize"
                            | "fullscreenchange"
                            | "fullscreenerror"
                    )
                )
        });
    root.tag = "div".into();
    root.root = false;
    root.source_tag = "body".into();
    let body = std::mem::replace(root, viewport);
    html.children.push(body);
    root.children.push(html);
}

mod relations;
fn lower(
    component: &Component,
    switches: &[&str],
    error: impl Fn(usize, String) -> Diagnostic,
) -> Result<StaticUi, Diagnostic> {
    lower_with_features(
        component,
        switches,
        error,
        RendererFeatures::default(),
        None,
    )
}

fn lower_with_features(
    component: &Component,
    switches: &[&str],
    error: impl Fn(usize, String) -> Diagnostic,
    features: RendererFeatures,
    revision: Option<&mut revision::Pass<'_>>,
) -> Result<StaticUi, Diagnostic> {
    lower_styles(
        component,
        &component.styles,
        switches,
        error,
        features,
        revision,
    )
}

fn lower_styles(
    component: &Component,
    styles: &[ruvue_css::StyleRule],
    switches: &[&str],
    error: impl Fn(usize, String) -> Diagnostic,
    features: RendererFeatures,
    mut revision: Option<&mut revision::Pass<'_>>,
) -> Result<StaticUi, Diagnostic> {
    let _diagnostics = ruvue_compiler::css_diagnostics::batch();
    validate_switches(switches).map_err(|message| error(0, message))?;
    let catalog = profile();
    validate::check(component, &catalog, &BTreeMap::new(), true).map_err(|(at, m)| error(at, m))?;
    let mut breakpoints = styles
        .iter()
        .flat_map(|r| {
            r.media
                .into_iter()
                .chain(r.media_upper.map(|x| (false, x)))
                .chain(r.values.iter().flat_map(|d| {
                    d.keyframes.iter().flatten().flat_map(|set| {
                        set.media
                            .into_iter()
                            .chain(set.media_upper.map(|x| (false, x)))
                    })
                }))
                .map(|m| m.1)
        })
        .collect::<Vec<_>>();
    breakpoints.sort_by(f32::total_cmp);
    breakpoints.dedup();
    if breakpoints.len() > 32 {
        return Err(error(0, "At most 32 distinct width breakpoints".into()));
    }
    let mut extra_axes: [Vec<f32>; 3] = Default::default();
    for rule in styles {
        for bounds in std::iter::once(rule.viewport_ranges).chain(
            rule.values
                .iter()
                .flat_map(|d| d.keyframes.iter().flatten().map(|f| f.viewport_ranges)),
        ) {
            for (axis, pair) in extra_axes.iter_mut().zip(bounds.0) {
                axis.extend(pair.into_iter().flatten());
            }
        }
    }
    let mut total = breakpoints.len() * 2 + 1;
    for axis in &mut extra_axes {
        axis.sort_by(f32::total_cmp);
        axis.dedup();
        total *= axis.len() * 2 + 1;
        if axis.len() > 32 || total > 512 {
            return Err(error(
                0,
                "Viewport media queries exceed 32 breakpoints per axis or 512 combined bands"
                    .into(),
            ));
        }
    }
    let mut ui = StaticUi {
        features,
        extra_axes,
        motion_media: styles.iter().any(motion_sensitive_rule),
        orientation_media: styles.iter().any(|r| {
            r.landscape.is_some()
                || r.values
                    .iter()
                    .flat_map(|d| d.keyframes.iter().flatten())
                    .any(|f| f.landscape.is_some())
        }),
        breakpoints,
        nodes: Vec::new(),
        resources: Vec::new(),
        switches: switches.iter().map(|s| s.to_string()).collect(),
        controls: BTreeMap::new(),
    };
    let (rules, relations) =
        relations::bind(&component.root, styles).map_err(|(at, m)| error(at, m))?;
    let system = rules.iter().any(|r| {
        appearance_query(r)
            || r.values.iter().any(|d| {
                d.source.contains("light-dark(")
                    || d.keyframes
                        .iter()
                        .flatten()
                        .flat_map(|s| &s.frames)
                        .any(|f| f.source.contains("light-dark("))
            })
    });
    let possible = template_classes(&component.root);
    if let Some(session) = revision.as_deref_mut() {
        session.begin(&ui, &rules, system);
        session.index_tree(&component.root, &relations, &rules, &possible);
    }
    // A single simple class is a necessary local condition. Keep all
    // complex selectors on the existing matching path, including escaped names.
    let simple: Vec<_> = rules
        .iter()
        .map(|r| {
            let (name, _) = crate::style::selector(&r.class);
            (!name.is_empty()
                && !r.class.contains(char::is_whitespace)
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')))
            .then_some(name)
        })
        .collect();
    ui.push(
        &component.root,
        None,
        &mut BTreeMap::new(),
        &rules,
        &mut BTreeMap::new(),
        &relations,
        &possible,
        &simple,
        system,
        &mut revision,
    )
    .map_err(|(at, m)| error(at, m))?;
    for (index, name) in switches.iter().enumerate() {
        if !ui.controls.contains_key(&index) {
            return Err(error(
                component.root.byte,
                format!("Missing switch model {name}"),
            ));
        }
    }
    for n in &ui.nodes {
        for field in n.class_fields.iter().flat_map(|field| field.split('|')) {
            if field != "$popover-open"
                && !field.starts_with('.')
                && !component
                    .setup
                    .interface
                    .properties
                    .get(field)
                    .is_some_and(|p| p.ty == ValueType::Bool)
            {
                return Err(error(
                    n.byte,
                    format!("Expected boolean class field {field}"),
                ));
            }
        }
    }
    if let Some(session) = revision {
        session.finish(rules);
    }
    ui.inline_lines(features.inline_direction)
        .map_err(|(at, msg)| error(at, msg.into()))?;
    let root = &ui.nodes[0];
    if root.px("width", 480.) * root.px("height", 240.) > 32_000_000. {
        return Err(error(
            root.byte,
            "Window exceeds the Ruvis surface limit of 32 million pixels".into(),
        ));
    }
    Ok(ui)
}

fn validate_switches(switches: &[&str]) -> Result<(), String> {
    if switches.len() > 4
        || switches.iter().collect::<BTreeSet<_>>().len() != switches.len()
        || switches.iter().any(|name| {
            name.is_empty()
                || name.starts_with(|c: char| c.is_ascii_digit())
                || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
    {
        return Err("Expected up to four distinct host switch identifiers".into());
    }
    Ok(())
}

fn template_classes(root: &UiNode) -> std::collections::BTreeSet<&str> {
    fn collect<'a>(node: &'a UiNode, names: &mut std::collections::BTreeSet<&'a str>) {
        for attr in &node.attributes {
            if attr.role == Role::Literal && attr.name == "class" {
                names.extend(attr.value.split_whitespace());
            } else if attr.role == Role::Class {
                names.extend(
                    attr.value
                        .trim()
                        .trim_matches(['{', '}'])
                        .split(',')
                        .filter_map(|pair| pair.split_once(':').map(|(name, _)| name.trim())),
                );
            }
        }
        for child in node.children.iter().chain(&node.inline_children) {
            collect(child, names);
        }
    }
    let mut names = std::collections::BTreeSet::new();
    collect(root, &mut names);
    names
}

// Keep independent fields first so DOM class queries and relation masks
// retain their bit positions. Each equality group uses 0 for no match and
// 1..=N for its alternatives. A bit is the disjunction of its input fields.
// Host field identifiers cannot contain the OR separator.
fn pack_choices(local: &[(&str, String)], ordinary: usize) -> (Vec<String>, Vec<usize>) {
    let mut fields: Vec<_> = local[..ordinary]
        .iter()
        .map(|(_, key)| key.clone())
        .collect();
    let mut codes = vec![0; local.len()];
    let mut groups = BTreeMap::<&str, Vec<usize>>::new();
    for (i, (name, _)) in local.iter().enumerate() {
        if i < ordinary {
            codes[i] = 1 << i;
        } else {
            groups
                .entry(name.split_once('=').unwrap().0)
                .or_default()
                .push(i);
        }
    }
    for group in groups.values() {
        let base = fields.len();
        for (ordinal, &i) in group.iter().enumerate() {
            codes[i] = (ordinal + 1) << base;
        }
        for bit in 0..group.len().ilog2() + 1 {
            fields.push(
                group
                    .iter()
                    .filter(|&&i| codes[i] & (1 << (base + bit as usize)) != 0)
                    .map(|&i| local[i].1.as_str())
                    .collect::<Vec<_>>()
                    .join("|"),
            );
        }
    }
    (fields, codes)
}

// A data attribute can equal at most one literal. Keep the all-off
// alternative for missing and unknown values, and retain the wire bit order.
fn local_variants(local: &[(&str, String)], mask: usize) -> Result<Vec<usize>, String> {
    let mut groups = std::collections::BTreeMap::<&str, usize>::new();
    let mut independent = 0;
    let mut variants = vec![0usize];
    for (index, (name, _)) in local.iter().enumerate() {
        if index >= usize::BITS as usize {
            return Err("Too many local selector alternatives".into());
        }
        let bit = 1usize << index;
        if mask & (bit << 13) != 0 {
            return Err("Local attribute choices overlap the node's relation bits".into());
        }
        let alternatives =
            if let Some((key, _)) = name.strip_prefix("@[").and_then(|n| n.split_once('=')) {
                let set = groups.entry(key).or_default();
                *set |= bit;
                *set
            } else {
                independent += 1;
                if independent > 8 {
                    return Err("At most eight local class conditions per node".into());
                }
                0
            };
        for i in 0..variants.len() {
            if variants[i] & alternatives == 0 {
                variants.push(variants[i] | bit);
                if variants.len() > 8192 {
                    return Err("Too many inherited style combinations".into());
                }
            }
        }
    }
    Ok(variants)
}

impl StaticUi {
    fn inline_lines(&mut self, native_direction: bool) -> Result<(), (usize, &'static str)> {
        let mut bidi = vec![false; self.nodes.len()];
        let mut needs_line_metrics = vec![false; self.nodes.len()];
        let mut groups = vec![(false, true); self.nodes.len()];
        for child in &self.nodes {
            let Some(parent) = child.parent else { continue };
            for s in child.live_styles.iter().chain(child.styles.iter()) {
                if s.layout
                    .get("display")
                    .is_some_and(|d| d == "Display::None")
                    || s.layout.get("position").is_some_and(|v| {
                        matches!(v.as_str(), "Position::Absolute" | "Position::Fixed")
                    })
                {
                    continue;
                }
                // A flex item's first baseline can leave room below the box
                // even when it is the only item in a left-to-right line.
                needs_line_metrics[parent] |= s.atomic_inline
                    && (matches!(child.source_tag.as_str(), "svg" | "button")
                        || s.inline_middle
                        || s.layout
                            .get("display")
                            .is_some_and(|d| d == "Display::Flex"));
                needs_line_metrics[parent] |= s.inline_text || s.implicit_inline_text;
                groups[parent].0 |= s.atomic_inline || s.inline_text;
                groups[parent].1 &= s.atomic_inline || s.inline_text || s.implicit_inline_text;
            }
        }
        // The style cache key deliberately excludes children. Partition
        // owners before changing layout to avoid leaking the line format.
        let lines = self
            .nodes
            .iter()
            .zip(groups)
            .map(|(n, (any, all))| {
                any && all
                    && n.live_styles
                        .iter()
                        .any(crate::style::Style::block_container)
            })
            .collect::<Vec<_>>();
        for child in &self.nodes {
            if !native_direction
                && child.parent.is_some_and(|i| lines[i])
                && child
                    .live_styles
                    .iter()
                    .chain(child.styles.iter())
                    .any(|s| s.inline_text)
            {
                return Err((
                    child.byte,
                    "Inline text boxes require inline direction and context",
                ));
            }
            if child
                .live_styles
                .iter()
                .chain(child.styles.iter())
                .any(|s| s.inline_bidi != 0)
            {
                let Some(parent) = child.parent.filter(|&i| lines[i]) else {
                    return Err((
                        child.byte,
                        "unicode-bidi requires atomic inline children of a block container",
                    ));
                };
                bidi[parent] = true;
            }
        }
        let mut owners = BTreeMap::new();
        for (n, &line) in self.nodes.iter_mut().zip(&lines) {
            let item = n.parent.is_some_and(|id| lines[id]);
            n.style_owner = *owners
                .entry((
                    n.style_owner,
                    line,
                    item,
                    bidi[n.id],
                    needs_line_metrics[n.id],
                ))
                .or_insert(n.id);
            if line || item {
                for s in Arc::make_mut(&mut n.styles)
                    .iter_mut()
                    .chain(Arc::make_mut(&mut n.live_styles))
                {
                    if item {
                        s.inline_text |= s.implicit_inline_text;
                        s.inline_item();
                    }
                    if line {
                        let rtl = s
                            .layout
                            .get("direction")
                            .is_some_and(|v| v.ends_with("::Rtl"));
                        if native_direction
                            && s.block_container()
                            && (rtl || bidi[n.id] || needs_line_metrics[n.id])
                        {
                            s.inline_direction = Some(rtl);
                        }
                        s.inline_line();
                    }
                }
            }
        }
        Ok(())
    }

    fn tab_boundary(&self) -> &'static str {
        match self
            .nodes
            .first()
            .and_then(|root| root.resource("tab-boundary"))
            .map(|i| self.resources[i].as_str())
        {
            Some("cycle") => "Cycle",
            Some("stop") => "Stop",
            _ => "Exit",
        }
    }

    pub fn nodes(&self) -> &[StaticNode] {
        &self.nodes
    }
    pub fn resources(&self) -> &[String] {
        &self.resources
    }

    #[allow(clippy::too_many_arguments)]
    fn push<'a>(
        &mut self,
        node: &'a UiNode,
        parents: Option<(usize, usize)>,
        pool: &mut BTreeMap<String, usize>,
        rules: &[ruvue_css::StyleRule],
        cache: &mut BTreeMap<StyleInputs<'a>, usize>,
        relations: &[relations::Query],
        possible: &std::collections::BTreeSet<&str>,
        simple: &[Option<&str>],
        system: bool,
        revision: &mut Option<&mut revision::Pass<'_>>,
    ) -> Result<(), (usize, String)> {
        let parent = parents.map(|(_, style)| style);
        let id = self.nodes.len();
        // Only within this pass. Literal empty siblings under the same
        // source/style parents share the already lowered layout tables.
        if let Some(pass) = revision.as_deref_mut()
            && pass.next.timings.reused_frontend
            && relations.is_empty()
            && let Some((source, style)) = parents
            && node.source_tag == "div"
            && node.tag == "div"
            && !node.root
            && !node.conditional
            && !node.imported
            && matches!(node.flow, ruvue_compiler::Flow::Always)
            && node.component_sites.is_empty()
            && node.scopes.len() <= 1
            && node.children.is_empty()
            && node.inline_children.is_empty()
            && node.content.is_none()
            && node.raw_text.is_none()
            && let [attr] = node.attributes.as_slice()
            && attr.role == Role::Literal
            && attr.name == "class"
        {
            let group = pass
                .leaves
                .entry((source, style, node.scopes.first().copied()))
                .or_default();
            if let Some(&first) = group.get(&attr.value) {
                let mut leaf = self.nodes[first].clone();
                leaf.id = id;
                leaf.byte = node.byte;
                self.nodes.push(leaf);
                pass.next.timings.shared_leaves += 1;
                return Ok(());
            }
            group.insert(attr.value.clone(), id);
        }
        let mut properties = BTreeMap::new();
        let mut intern = |s: &str| {
            StaticProperty::Resource(*pool.entry(s.to_owned()).or_insert_with(|| {
                self.resources.push(s.to_owned());
                self.resources.len() - 1
            }))
        };
        // (class name, global switch mask, local state mask). Zero masks
        // denote a literal. Attribute predicates share local slots but are not classes.
        let mut query_classes: Vec<_> = node
            .attributes
            .iter()
            .filter(|a| a.role == Role::Literal && a.name == "class")
            .flat_map(|a| a.value.split_ascii_whitespace())
            .map(|name| (name.to_owned(), 0, 0))
            .collect();
        let mut bindings = vec![];
        let mut local = vec![];
        let mut choices = Vec::new();
        for attr in &node.attributes {
            if attr.role == Role::Reference {
                let i = self
                    .switches
                    .iter()
                    .position(|s| s == &attr.value)
                    .ok_or_else(|| (attr.byte, format!("Unbound switch model {}", attr.value)))?;
                if node.root || self.controls.insert(i, id).is_some() {
                    return Err((attr.byte, "Expected a unique non-root switch model".into()));
                }
                continue;
            }
            if attr.role == Role::Class {
                let bad = || {
                    (
                        attr.byte,
                        "Expected :class object with boolean host switches".to_string(),
                    )
                };
                let body = attr
                    .value
                    .trim()
                    .strip_prefix('{')
                    .and_then(|v| v.strip_suffix('}'))
                    .ok_or_else(bad)?;
                for pair in body.split(',') {
                    let (key, flag) = pair.split_once(':').ok_or_else(bad)?;
                    let class = key.trim();
                    if attr.spelling == ":dir" && matches!(class, "@[dir=rtl]" | "@[dir=ltr]") {
                        choices.push((class, flag.trim().to_owned()));
                        continue;
                    }
                    if attr.spelling == "$classTokens"
                        && !crate::style::class_candidate(node, rules, class)
                    {
                        continue;
                    }
                    if !rules.iter().any(|r| {
                        r.class
                            .split_whitespace()
                            .any(|s| crate::style::references(crate::style::selector(s).0, class))
                    }) {
                        return Err((attr.byte, format!("Unknown CSS class {class}")));
                    }
                    if class.starts_with("@[data-") {
                        choices.push((class, flag.trim().to_owned()));
                    } else if let Some(i) = self.switches.iter().position(|s| s == flag.trim()) {
                        bindings.push((class, 1usize << i));
                        query_classes.push((class.to_owned(), 1usize << i, 0));
                    } else {
                        if local.len() >= 19 {
                            return Err((
                                attr.byte,
                                "At most nineteen local selector fields per node".into(),
                            ));
                        }
                        query_classes.push((class.to_owned(), 0, 1 << (local.len() + 13)));
                        local.push((class, flag.trim().to_owned()));
                    }
                }
                continue;
            }
            let key = attr.name.as_str();
            if attr.role == Role::SelectorBool {
                continue;
            }
            if attr.role == Role::Selector {
                continue;
            }
            // Only the emitted scene root owns the native title. Validation also
            // sees the independent source roots of imported components.
            if attr.role == Role::Literal
                && !(node.root && key == "title")
                && crate::elements::source_attribute(node, attr)
            {
                continue;
            }
            if attr.role != Role::Literal {
                return Err((
                    attr.byte,
                    format!("Unsupported static attribute {}", attr.spelling),
                ));
            }
            if key == "tab-boundary" && !matches!(attr.value.as_str(), "exit" | "cycle" | "stop") {
                return Err((
                    attr.byte,
                    "Expected tab-boundary exit, cycle or stop".into(),
                ));
            }
            let prop = if matches!(key, "title" | "text" | "tab-boundary") {
                intern(&attr.value)
            } else {
                let v = attr.value.trim();
                let px = v
                    .strip_suffix("px")
                    .unwrap_or(v)
                    .parse::<f32>()
                    .ok()
                    .filter(|n| n.is_finite() && *n >= 0.)
                    .ok_or_else(|| {
                        (attr.byte, format!("Expected non-negative pixels for {key}"))
                    })?;
                if node.root && (px.fract() != 0. || !(1.0..=16384.0).contains(&px)) {
                    return Err((
                        attr.byte,
                        format!("Expected integer {key} from 1 to 16384 pixels"),
                    ));
                }
                StaticProperty::Pixels(px)
            };
            properties.insert(key.into(), prop);
        }
        for child in &node.children {
            match &child.content {
                Some(Content::Literal(text)) if !text.trim().is_empty() => {
                    properties.insert("text".into(), intern(text.trim()));
                }
                Some(Content::Interpolation(_)) => {
                    return Err((child.byte, "Interpolation requires a runtime".into()));
                }
                _ => {}
            }
        }

        let mut styles = vec![];
        let mut live_styles = Vec::new();
        let mut buckets: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
        let mut lookup = BTreeMap::new();
        // Filter once per node, before enumerating state combinations.
        let classes = node
            .attributes
            .iter()
            .filter(|a| a.role == Role::Literal && a.name == "class")
            .flat_map(|a| a.value.split_whitespace())
            .chain(bindings.iter().map(|(name, _)| *name))
            .chain(local.iter().chain(&choices).map(|(name, _)| *name))
            .collect::<std::collections::BTreeSet<_>>();
        // Built-in form styles also react to a bound disabled attribute.
        let mut state_mask = if matches!(
            node.source_tag.as_str(),
            "button" | "input" | "textarea" | "select"
        ) {
            8
        } else {
            0
        };
        // run_paints only lowers a child style for an actual span. Plain
        // text and line breaks use the enclosing style directly.
        let nested_styles = node.inline_children.iter().any(|child| child.tag == "span");
        let mut selected_rules = Vec::new();
        let mut unreachable = Vec::new();
        let mut predicates = std::collections::BTreeSet::new();
        let dynamic_predicates = node.attributes.iter().any(|a| a.role == Role::SelectorBool);
        if dynamic_predicates {
            relations::collect_predicates(node, relations, &mut predicates);
        }
        let track = !dynamic_predicates && node.source_tag != "$viewport";
        let prior_analysis = revision
            .as_deref_mut()
            .filter(|_| track)
            .and_then(|r| r.analysis(id));
        let mut applicable: Vec<_> = if let Some(old) = prior_analysis {
            selected_rules.clone_from(&old.selected);
            unreachable.clone_from(&old.unreachable);
            state_mask = old.mask;
            selected_rules.iter().map(|&i| &rules[i]).collect()
        } else {
            rules
                .iter()
                .enumerate()
                .filter(|(index, rule)| {
                    if node.inline_children.is_empty()
                        && simple[*index].is_some_and(|name| !classes.contains(name))
                    {
                        return false;
                    }
                    if matches!(
                        node.source_tag.as_str(),
                        "$before"
                            | "$after"
                            | "$details-content"
                            | "$progress-track"
                            | "$progress-value"
                    ) && !rule.class.ends_with(&format!("@{}", node.source_tag))
                    {
                        return false;
                    }
                    // A universal descendant cannot activate a state if a required
                    // class anywhere in its selector is absent from the entire template.
                    // Keep the unfiltered rules for class binding validation.
                    if rule
                        .class
                        .split_whitespace()
                        .chain(
                            rule.css_scope
                                .iter()
                                .flat_map(|bounds| bounds.root.split_whitespace()),
                        )
                        .any(|part| {
                            crate::style::selector(part).0.split('.').any(|atom| {
                                !atom.is_empty()
                                    && !atom.starts_with('@')
                                    && !crate::style::matches_atom(node, atom, |name| {
                                        possible.contains(name)
                                    })
                            })
                        })
                    {
                        return false;
                    }
                    let mut matched = false;
                    let local_scope = rule.scope.is_none_or(|id| node.scopes.contains(&id));
                    for (part_index, part) in rule.class.split_whitespace().enumerate() {
                        if !local_scope && rule.local_prefix.is_none_or(|count| part_index < count)
                        {
                            continue;
                        }
                        let (name, flag) = crate::style::selector(part);
                        if name.split('.').all(|atom| {
                            crate::style::matches_atom(node, atom, |v| classes.contains(v))
                        }) {
                            // A prefix in a different branch must not introduce state
                            // or media variants here. Include dynamic and inline targets
                            // and leave scoped boundaries and logical paths intact.
                            if !matched
                                && !nested_styles
                                && rule.css_scope.is_none()
                                && rule.scope_boundary.is_none()
                                && !rule.class.contains("@via(")
                                && let Some((_, last)) = rule.class.rsplit_once(' ')
                                && !crate::style::can_continue(node, last, None)
                            {
                                unreachable.push(*index);
                                return false;
                            }
                            // Collect comparisons only on a matching compound in
                            // the correct scope. Another component can bind the
                            // same ARIA attribute with a different value type.
                            relations::collect_tests(node, name, &mut predicates);
                            state_mask |= flag
                                | name
                                    .split('.')
                                    .map(crate::style::predicate_mask)
                                    .fold(0, |a, b| a | b);
                            matched = true;
                        }
                    }
                    matched || nested_styles
                })
                .map(|(index, rule)| {
                    if let Some(r) = revision.as_deref_mut()
                        && node.source_tag != "$viewport"
                    {
                        r.select(&mut selected_rules, index);
                    }
                    rule
                })
                .collect()
        };
        // Leaving native button appearance exposes an active UA border
        // even when the author supplies no :active rule.
        if node.source_tag == "button"
            && applicable.iter().any(|rule| {
                rule.values.iter().any(|d| {
                    d.name == "appearance"
                        || d.name.starts_with("background")
                        || d.name.ends_with("-radius")
                })
            })
        {
            state_mask |= 2;
        }
        // On a strict ancestor only selector paths are observable. An
        // unconditional copy already records the same paths. The descendant
        // still evaluates both rules, in order, in its own media environment.
        if !nested_styles
            && applicable.iter().any(|r| {
                r.class.contains(' ')
                    && (r.reduced_motion.is_some()
                        || r.prefers_dark.is_some()
                        || viewport_sensitive_rule(r))
            })
        {
            let unconditional = |r: &ruvue_css::StyleRule| {
                !r.starting
                    && r.scope_boundary.is_none()
                    && r.css_scope.is_none()
                    && r.reduced_motion.is_none()
                    && r.prefers_dark.is_none()
                    && !viewport_sensitive_rule(r)
            };
            let prefixes: std::collections::BTreeSet<_> = applicable
                .iter()
                .filter(|r| unconditional(r) && r.class.contains(' '))
                .map(|r| (r.scope, r.local_prefix, r.class.as_str()))
                .collect();
            applicable.retain(|r| {
                unconditional(r)
                    || r.starting
                    || r.scope_boundary.is_some()
                    || r.css_scope.is_some()
                    || !prefixes.contains(&(r.scope, r.local_prefix, r.class.as_str()))
                    || r.class.split_whitespace().next_back().is_none_or(|last| {
                        crate::style::selector(last).0.split('.').all(|atom| {
                            crate::style::matches_atom(node, atom, |name| classes.contains(name))
                        })
                    })
            });
        }
        for attr in &node.attributes {
            if attr.role == Role::SelectorBool && predicates.contains(attr.spelling.as_str()) {
                if local.len() >= 19 {
                    return Err((
                        attr.byte,
                        "At most nineteen local selector fields per node".into(),
                    ));
                }
                local.push((attr.spelling.as_str(), attr.value.clone()));
            }
        }
        let ordinary = local.len();
        local.extend(choices);
        let local_bits = local_variants(&local, 0).map_err(|e| (node.byte, e))?;
        let (class_fields, codes) = pack_choices(&local, ordinary);
        if class_fields.len() > 19 || (((1usize << class_fields.len()) - 1) << 13) & state_mask != 0
        {
            return Err((
                node.byte,
                "Local selector bits exceed available style slots".into(),
            ));
        }
        let sources = relations::sources(node, relations, &local);
        if local.len() > 8
            && sources
                .iter()
                .any(|r| r[3] != 0 && matches!(r[1],0..=4|15..=17))
        {
            return Err((
                node.byte,
                "Relational source selectors support eight local conditions".into(),
            ));
        }
        // Projected body children remain siblings in the source tree. Their
        // token reads and selector paths must survive this intermediate box.
        let disclosure = matches!(
            node.source_tag.as_str(),
            "$details-content" | "$progress-track"
        );
        let reads = if let Some(old) = prior_analysis {
            old.reads.clone()
        } else if disclosure {
            None
        } else {
            if let Some(session) = revision.as_deref_mut() {
                session.reads(node, rules)
            } else {
                crate::style::subtree_tokens(node, rules)
            }
        };
        let parent_owner = parent.map(|i| self.nodes[i].style_owner);
        let projected =
            prior_analysis.and_then(|old| revision.as_deref_mut()?.project(old, parent_owner));
        let projection = if let Some(saved) = projected {
            saved
        } else if let Some(i) = parent {
            if disclosure {
                crate::style::ParentInputs {
                    ids: (0..self.nodes[i].live_styles.len()).collect(),
                    ..Default::default()
                }
            } else {
                crate::style::project_parents(
                    node,
                    rules,
                    &self.nodes[i].live_styles,
                    reads.as_deref(),
                    &applicable,
                )
            }
        } else {
            crate::style::ParentInputs {
                ids: vec![0],
                ..Default::default()
            }
        };
        if let Some(r) = revision.as_deref_mut().filter(|_| track) {
            r.retain_analysis(
                id,
                revision::Analysis {
                    selected: selected_rules.clone(),
                    unreachable: unreachable.clone(),
                    mask: state_mask,
                    reads: reads.clone(),
                    parent: parent_owner,
                    projection: projection.clone(),
                },
            );
        }
        let crate::style::ParentInputs {
            ignores_geometry,
            ignores_minimum,
            ids: mut inherited_ids,
            paths,
            values,
            passive,
        } = projection;
        // Keep class bit order but exclude the instance-specific script paths.
        // Inline runs carry their own selector trees and cannot use this key.
        let mut inputs = Vec::new();
        let owner = if node.inline_children.is_empty() {
            let key = StyleInputs {
                parent: parent.map(|i| self.nodes[i].style_owner),
                inherited: inherited_ids.clone(),
                paths: paths.clone(),
                reads: reads.clone(),
                tag: &node.tag,
                source: &node.source_tag,
                root: node.root,
                scopes: &node.scopes,
                literals: node
                    .attributes
                    .iter()
                    .filter(|a| matches!(a.role, Role::Literal | Role::Selector))
                    .map(|a| (a.name.as_str(), a.value.as_str()))
                    .collect(),
                switches: bindings.clone(),
                classes: local.iter().map(|x| x.0).collect(),
                unreachable,
            };
            let entry = cache.entry(key);
            // The viewport consults its child directly. Inline runs have
            // their own selector trees. Recompute both conservatively.
            if revision.as_ref().is_some_and(|r| r.enabled())
                && node.source_tag != "$viewport"
                && matches!(&entry, std::collections::btree_map::Entry::Vacant(_))
            {
                inputs = serde_json::to_vec(&(
                    entry.key(),
                    // Offsets locate diagnostics, not style inputs. Revisions with
                    // warnings never publish reusable rows.
                    node.attributes
                        .iter()
                        .map(|a| (&a.name, &a.role, &a.value, &a.spelling))
                        .collect::<Vec<_>>(),
                    &node.raw_text,
                    node.children.is_empty(),
                    state_mask,
                ))
                .expect("style inputs");
            }
            *entry.or_insert(id)
        } else {
            id
        };
        if !node.inline_children.is_empty()
            && node.source_tag != "$viewport"
            && revision.as_ref().is_some_and(|r| r.enabled())
        {
            inputs = serde_json::to_vec(&(
                "inline",
                parent.map(|i| self.nodes[i].style_owner),
                &inherited_ids,
                &paths,
                &reads,
                &bindings,
                local.iter().map(|x| x.0).collect::<Vec<_>>(),
                state_mask,
            ))
            .expect("inline key");
            revision::inline_key(node, &mut inputs);
        }
        let widths = self.breakpoints.len() * 2 + 1;
        let heights = self.extra_axes[0].len() * 2 + 1;
        let dimensions = widths * heights * (self.extra_axes[1].len() * 2 + 1);
        let sizes = dimensions * (self.extra_axes[2].len() * 2 + 1);
        let bands = sizes << usize::from(self.orientation_media);
        let motion_stride = (bands << self.switches.len()) * 2;
        let prior = revision.as_mut().filter(|_| owner == id).and_then(|r| {
            r.find(
                id,
                parent.map(|p| self.nodes[p].style_owner),
                (
                    ignores_geometry,
                    ignores_minimum,
                    !node.inline_children.is_empty(),
                ),
                &inputs,
                &selected_rules,
                (!node.root
                    && node.inline_children.is_empty()
                    && matches!(node.source_tag.as_str(), "button" | "div" | "span")
                    && !node.attributes.iter().any(|a| a.name == "style"))
                .then_some(&applicable),
            )
        });
        let hit = matches!(prior, Some((_, true)));
        let (styles, live_styles, lookup) = if let Some((t, _)) = prior {
            inherited_ids = t.inherited;
            (t.styles, t.live, t.lookup)
        } else if owner != id {
            let old = &self.nodes[owner];
            inherited_ids.clone_from(&old.inherited_ids);
            (
                old.styles.clone(),
                old.live_styles.clone(),
                old.lookup.clone(),
            )
        } else {
            let parent_ids = |group: usize| {
                let Some(i) = parent else {
                    return std::collections::BTreeSet::from([0]);
                };
                let ancestor = &self.nodes[i];
                let group = if ancestor.motion_sensitive {
                    group
                } else {
                    group % motion_stride
                };
                let group = if ancestor.viewport_sensitive {
                    group
                } else {
                    group / motion_stride * motion_stride + group % (2 << self.switches.len())
                };
                let g = if ancestor.themed { group } else { group & !1 };
                ancestor
                    .lookup
                    .range((g, 0, 0)..=(g, usize::MAX, usize::MAX))
                    .map(|(_, id)| inherited_ids[*id])
                    .collect::<std::collections::BTreeSet<_>>()
            };
            // A resolved parent ID already carries inherited values. Only
            // split the lookup when the preference can change a local rule
            // or the set of reachable parent IDs.
            let motion_sensitive = self.motion_media
                // The applicable set already checks scope per compound, including
                // descendants beyond the local prefix of a :deep() selector.
                && (applicable.iter().any(|rule| motion_sensitive_rule(rule)) || parent.is_some_and(|i| self.nodes[i].motion_sensitive)
                    && (0..motion_stride).any(|g| parent_ids(g) != parent_ids(g + motion_stride)));
            // A breakpoint in an unrelated subtree must not multiply the
            // local selector table. Keep full bands for media-dependent
            // rules, including keyframes, and changing inherited inputs.
            let stride = 2 << self.switches.len();
            let variants = bands << usize::from(motion_sensitive);
            // With more than one viewport axis, the same inherited input
            // recurs across the Cartesian product of unrelated breakpoints.
            // A local rule without a viewport condition is a function of the
            // resolved parent style, not the band which produced that style.
            // Keep each reachable ID within its switch/theme/motion slot.
            let multi_axis = [
                widths,
                heights,
                self.extra_axes[1].len() * 2 + 1,
                self.extra_axes[2].len() * 2 + 1,
                1 + usize::from(self.orientation_media),
            ]
            .into_iter()
            .filter(|n| *n > 1)
            .count()
                > 1;
            let compact = bands > 1
                && !nested_styles
                && !applicable.iter().any(|r| viewport_sensitive_rule(r))
                && (multi_axis
                    || parent.is_none_or(|i| !self.nodes[i].viewport_sensitive)
                    || (0..=usize::from(motion_sensitive)).all(|m| {
                        (0..stride).all(|slot| {
                            let start = m * motion_stride + slot;
                            let first = parent_ids(start);
                            (1..bands).all(|b| parent_ids(b * stride + start) == first)
                        })
                    }));
            let groups = variants << self.switches.len();
            // Only count distinct cascades against the work limit. The generated
            // host and RVUI still need exact (group, parent, state) keys, so bound
            // the expanded table separately even when all bands are equivalent.
            const COMBINATIONS: usize = 8192;
            const ROWS: usize = COMBINATIONS * 4;
            // Keep all runtime lookup IDs. Only share the work of cascading
            // the same rule set when the full variant space is expensive.
            let base = parent
                .filter(|_| {
                    !disclosure
                        && !nested_styles
                        && reads.is_some()
                        && local_bits.len() * (1 << state_mask.count_ones()) * inherited_ids.len()
                            > COMBINATIONS
                })
                .and_then(|i| {
                    // Keep the dormant-state key when available. Otherwise
                    // project away variables read exclusively by descendants.
                    [None, Some(node)].into_iter().find_map(|direct| {
                        let (keys, conditional) =
                            crate::style::CascadeMemo::base_reads(&applicable, direct)?;
                        let ids = crate::style::project_parents(
                            node,
                            rules,
                            &self.nodes[i].live_styles,
                            Some(&keys),
                            &applicable,
                        )
                        .ids;
                        (ids != inherited_ids).then_some((ids, conditional))
                    })
                });
            // Local keyframes may prevent memoizing individual declarations,
            // yet whole groups remain identical if no frame selects by viewport.
            // Theme and reduced motion are already separate media keys.
            let share_media = !compact
                && bands > 1
                && crate::style::CascadeMemo::simple_context(node, &applicable)
                && !applicable.iter().any(|r| viewport_sensitive_keyframes(r));
            let started = revision.is_some().then(std::time::Instant::now);
            let mut memo_hits = 0;
            let mut work = 0;
            let mut slots = Vec::new();
            // If both appearances reach the same resolved parent styles and
            // no local declaration resets the scheme, the parent ID alone
            // selects the theme. Keep both rows for inline selector trees.
            let separate = system
                && (parent.is_none()
                    || node.source_tag == "html"
                    || !node.inline_children.is_empty()
                    || applicable.iter().any(|r| {
                        appearance_query(r) || r.values.iter().any(|d| d.name == "color-scheme")
                    })
                    || parent.is_some_and(|i| self.nodes[i].themed)
                        && (0..groups).any(|g| parent_ids(g * 2) != parent_ids(g * 2 + 1)));
            // An inherited ID can be redirected only if all of its reachable
            // slots agree. With one band and disjoint appearances we see every
            // slot for a parent together, including descendant selector paths.
            let fold = groups == 1
                && local_bits.len() * (1 << state_mask.count_ones()) * inherited_ids.len() > ROWS
                && (!separate || parent_ids(0).is_disjoint(&parent_ids(1)));
            let mut redirects = BTreeMap::new();
            for state in 0..(1usize << self.switches.len()) {
                let active = bindings
                    .iter()
                    .filter_map(|&(class, mask)| (state & mask != 0).then_some(class))
                    .collect::<Vec<_>>();
                for theme in 0..=usize::from(separate) {
                    let mut memo = if state_mask.count_ones() > 1
                        || (!compact && bands > 1)
                        || local_bits.len() > 1
                            && inherited_ids.len() * local_bits.len()
                                > COMBINATIONS / groups / (1 + usize::from(separate))
                    {
                        crate::style::CascadeMemo::for_node(node, &applicable)
                    } else {
                        None
                    };
                    if let (Some(m), Some((_, conditional))) = (&mut memo, &base) {
                        m.conditional_reads.clone_from(conditional);
                    }
                    let mut media = BTreeMap::new();
                    let mut representatives = BTreeMap::new();
                    for index in (0..variants).step_by(if compact { bands } else { 1 }) {
                        let landscape = index % bands >= sizes;
                        let sample = |points: &[f32], band: usize| {
                            if band == 0 {
                                return -1.;
                            }
                            let edge = points[(band - 1) / 2];
                            if band.is_multiple_of(2) {
                                edge.next_up()
                            } else {
                                edge
                            }
                        };
                        let viewport = crate::style::Viewport {
                            features: self.features,
                            width: sample(&self.breakpoints, index % widths),
                            extra: [
                                sample(&self.extra_axes[0], index / widths % heights),
                                sample(
                                    &self.extra_axes[1],
                                    index % dimensions / (widths * heights),
                                ),
                                sample(&self.extra_axes[2], index % sizes / dimensions),
                            ],
                        };
                        let group = (index * (1 << self.switches.len()) + state) * 2 + theme;
                        let environment = (theme << 13)
                            | ((index / bands) << 14)
                            | (usize::from(landscape) << 15);
                        // Adjacent breakpoints often leave this node's rules unchanged.
                        // Preserve every lookup row, but reuse the already interned ID
                        // when the parent, local flags and active media rules all agree.
                        let representative = if share_media && media.len() < 64 {
                            let enabled: Vec<_> = applicable
                                .iter()
                                .enumerate()
                                .filter(|(_, r)| viewport.applies(r, environment))
                                .map(|(i, _)| i)
                                .collect();
                            *media.entry((index / bands, enabled)).or_insert(group)
                        } else {
                            group
                        };
                        let mut parents = parent_ids(group);
                        if compact
                            && multi_axis
                            && parent.is_some_and(|i| self.nodes[i].viewport_sensitive)
                        {
                            for band in 1..bands {
                                parents.extend(parent_ids(group + band * stride));
                            }
                        }
                        let mut blocks = BTreeMap::new();
                        let mut parents = Vec::from_iter(parents);
                        if let Some((base, _)) = &base {
                            parents.sort_by_key(|&id| base[id]);
                        } else if groups == 1 && memo.is_some() && !values.is_empty() {
                            parents.sort_by_key(|&id| values[id]);
                        }
                        for pid in parents {
                            // Parent IDs may first appear in a later band. Reuse only a
                            // complete block with this same resolved parent and enabled
                            // rule set. The media map is local to this switch and theme.
                            if !media.is_empty()
                                && parent.is_none_or(|i| {
                                    !self.nodes[i].live_styles[pid].has_animation_input()
                                })
                            {
                                let first = *representatives
                                    .entry((representative, pid))
                                    .or_insert(group);
                                if first != group {
                                    slots.clear();
                                    slots.extend(
                                        lookup
                                            .range((first, pid, 0)..=(first, pid, usize::MAX))
                                            .map(|(&(_, _, slot), &id)| (slot, id)),
                                    );
                                    if slots.len() > ROWS - lookup.len() {
                                        return Err((
                                            node.byte,
                                            format!(
                                                "Too many inherited style lookup rows (limit {ROWS})"
                                            ),
                                        ));
                                    }
                                    for &(slot, id) in &slots {
                                        lookup.insert((group, pid, slot), id);
                                    }
                                    continue;
                                }
                            }
                            let inherited = parent.map(|i| {
                                let mut style = self.nodes[i].live_styles[pid].clone();
                                style.retain_tokens(reads.as_deref());
                                if let Some(paths) = &paths {
                                    style.retain_paths(paths);
                                }
                                style
                            });
                            if groups == 1
                                && let Some(m) = &mut memo
                            {
                                m.passive = passive;
                                m.resolved_parent = values.get(pid).copied();
                            }
                            slots.clear();
                            if let Some(memo) = &mut memo {
                                memo.base_parent = base.as_ref().map(|(ids, _)| ids[pid]);
                            }
                            for &bits in &local_bits {
                                let packed = codes
                                    .iter()
                                    .enumerate()
                                    .filter(|(i, _)| bits & (1 << i) != 0)
                                    .fold(0, |acc, (_, code)| acc | code);
                                let mut selected = active.clone();
                                selected.extend(local.iter().enumerate().filter_map(
                                    |(i, (class, _))| (bits & (1 << i) != 0).then_some(*class),
                                ));
                                // Enumerate only subsets of the pseudo-class mask.
                                for flags in std::iter::successors(Some(0usize), |&f| {
                                    (f != state_mask)
                                        .then(|| f.wrapping_sub(state_mask) & state_mask)
                                })
                                .filter(|f| f & 8 == 0 || f & 3 == 0)
                                {
                                    let slot = flags | (packed << 13);
                                    let source_slot = if node.source_tag == "$viewport" {
                                        (flags & crate::style::DOCUMENT_ENVIRONMENT)
                                            | (packed << 13)
                                    } else {
                                        slot
                                    };
                                    if source_slot != slot
                                        && !fold
                                        && lookup.len() < COMBINATIONS
                                        && !inherited
                                            .as_ref()
                                            .is_some_and(crate::style::Style::has_animation_input)
                                        && let Some(&id) = lookup.get(&(group, pid, source_slot))
                                    {
                                        lookup.insert((group, pid, slot), id);
                                        work += 1;
                                        continue;
                                    }
                                    let mut style = crate::style::Style::lower_variant(
                                        node,
                                        &applicable,
                                        inherited.as_ref(),
                                        &selected,
                                        flags | environment,
                                        viewport,
                                        memo.as_mut().map(|m| (m, pid, bits)),
                                    )?;
                                    // Count only an actual cascade cache hit. Different
                                    // descendant paths still require their own lookup rows.
                                    work += 1;
                                    if let Some(m) = &mut memo {
                                        memo_hits += m.hits;
                                        work -= std::mem::take(&mut m.hits);
                                    }
                                    // The viewport needs the authored scheme even when the
                                    // system is dark. Ruvis tracks appearance changes itself.
                                    if system && node.source_tag != "$viewport" {
                                        style.resolve_scheme(theme == 1);
                                    }
                                    let ids = buckets.entry(style.bucket()).or_default();
                                    let id = ids
                                        .iter()
                                        .copied()
                                        .find(|&i| live_styles[i] == style)
                                        .unwrap_or_else(|| {
                                            let id = live_styles.len();
                                            live_styles.push(style);
                                            ids.push(id);
                                            id
                                        });
                                    if fold {
                                        slots.push((slot, id));
                                    } else {
                                        lookup.insert((group, pid, slot), id);
                                    }
                                    if lookup.len() > ROWS || slots.len() > ROWS {
                                        return Err((
                                            node.byte,
                                            format!(
                                                "Too many inherited style lookup rows (limit {ROWS})"
                                            ),
                                        ));
                                    }
                                    if work > COMBINATIONS {
                                        return Err((
                                            node.byte,
                                            format!(
                                                "Too many inherited style combinations on {}.{} (limit {COMBINATIONS}, {} local variants, state mask {state_mask:#x}, {} groups, {} inherited styles)",
                                                node.source_tag,
                                                node.attribute("class").unwrap_or_default(),
                                                local_bits.len(),
                                                groups * (1 + usize::from(separate)),
                                                parent_ids(group).len()
                                            ),
                                        ));
                                    }
                                }
                            }
                            if fold {
                                if let Some(&first) = blocks.get(&slots) {
                                    redirects.insert(pid, first);
                                } else {
                                    if slots.len() > ROWS - lookup.len() {
                                        return Err((
                                            node.byte,
                                            format!(
                                                "Too many inherited style lookup rows (limit {ROWS})"
                                            ),
                                        ));
                                    }
                                    for &(slot, id) in &slots {
                                        lookup.insert((group, pid, slot), id);
                                    }
                                    blocks.insert(std::mem::take(&mut slots), pid);
                                }
                            }
                        }
                    }
                }
                styles.push(crate::style::Style::lower(
                    node,
                    &applicable,
                    parent.and_then(|i| self.nodes[i].styles.get(state)),
                    &active,
                    0,
                    crate::style::Viewport {
                        features: self.features,
                        ..0f32.into()
                    },
                )?);
            }
            if let (Some(r), Some(started)) = (revision.as_mut(), started) {
                r.next.timings.variant_us += started.elapsed().as_micros();
                r.next.timings.cascades += work;
                r.next.timings.memo_hits += memo_hits;
            }
            for id in &mut inherited_ids {
                if let Some(&first) = redirects.get(id) {
                    *id = first;
                }
            }
            (Arc::from(styles), Arc::from(live_styles), Arc::new(lookup))
        };
        if owner == id
            && let Some(session) = revision
        {
            session.record(
                id,
                inputs,
                selected_rules,
                revision::Tables {
                    styles: styles.clone(),
                    live: live_styles.clone(),
                    lookup: lookup.clone(),
                    inherited: inherited_ids.clone(),
                },
                hit,
            );
        }
        let contents = live_styles.iter().any(|style| style.contents);
        let viewport_fixed = live_styles.iter().any(|s| {
            s.layout
                .get("position")
                .is_some_and(|p| p == "Position::Fixed")
        });
        if viewport_fixed && !self.features.navigation_order {
            return Err((node.byte, "Fixed layout requires navigation-order=1".into()));
        }
        if viewport_fixed
            && (contents
                || parents.is_none()
                || live_styles.iter().any(|s| {
                    s.layout
                        .get("position")
                        .is_none_or(|p| p != "Position::Fixed")
                        || !s.invisible_zero_box()
                            && [["inset.left", "inset.right"], ["inset.top", "inset.bottom"]]
                                .iter()
                                .any(|axis| {
                                    !axis.iter().any(|&edge| {
                                        s.layout.get(edge).is_some_and(|v| v != "auto()")
                                    })
                                })
                }))
        {
            return Err((node.byte,"Fixed layout requires a non-root box with fixed positioning and explicit offsets on both axes in every state".into()));
        }
        if contents && live_styles.iter().any(|style| !style.contents) {
            return Err((
                node.byte,
                "Changing display:contents requires dynamic layout reparenting".into(),
            ));
        }
        self.nodes.push(StaticNode {
            style_owner: owner,
            viewport_sensitive: lookup
                .last_key_value()
                .is_some_and(|(&(g, _, _), _)| g % motion_stride >= (2 << self.switches.len())),
            motion_sensitive: lookup
                .last_key_value()
                .is_some_and(|(&(g, _, _), _)| g >= motion_stride),
            themed: lookup.keys().any(|(g, _, _)| g % 2 == 1),
            inherited_ids,
            styles,
            live_styles,
            lookup,
            state_mask,
            relations: sources,
            query_classes,
            class_fields,
            id,
            parent: parents.map(|(source, _)| source),
            component_sites: node.component_sites.clone(),
            source_module: node.scopes.first().copied(),
            source_tag: node.source_tag.clone(),
            primitive: match node.source_tag.as_str() {
                _ if contents => "contents".into(),
                "p" | "hr" | "a" | "span" | "br" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                    node.source_tag.clone()
                }
                "button" | "input" | "select" | "option" | "progress" | "textarea" | "form" => {
                    node.source_tag.clone()
                }
                _ => node.tag.clone(),
            },
            properties,
            byte: node.byte,
        });
        let mut body = id;
        for child in node.children.iter().filter(|n| n.content.is_none()) {
            let index = self.nodes.len();
            let style_parent =
                if matches!(child.source_tag.as_str(), "$before" | "$after" | "summary") {
                    id
                } else {
                    body
                };
            self.push(
                child,
                Some((id, style_parent)),
                pool,
                rules,
                cache,
                relations,
                possible,
                simple,
                system,
                revision,
            )?;
            if child.source_tag == "$details-content" {
                body = index;
            }
        }
        Ok(())
    }

    // Group identical outputs. A switch only updates properties whose compiled
    // value changes, even when several classes inherit the same token.
    fn runtime(&self) -> String {
        if self.controls.is_empty() {
            return "fn activate(_: &mut Scene, _: &[ui::Handle], _: &mut usize, _: ui::Handle) {}"
                .into();
        }
        let mut out = String::from(
            "fn activate(scene:&mut Scene,nodes:&[ui::Handle],state:&mut usize,h:ui::Handle){\nlet (bit,label)=match h {\n",
        );
        for (&i, &id) in &self.controls {
            writeln!(
                out,
                "h if h==nodes[{id}] => ({}usize, {:?}),",
                1usize << i,
                self.switches[i]
            )
            .unwrap();
        }
        out.push_str(
            "_=>return,};\nlet next=*state ^ bit;\nlet mut changes:Vec<Change>=Vec::new();\n",
        );
        for node in &self.nodes {
            let mut layout = BTreeMap::new();
            let mut visual = BTreeMap::new();
            for state in 0..node.styles.len() {
                let (l, v) = node.values(state);
                *layout.entry(l).or_insert(0u32) |= 1 << state;
                *visual.entry(v).or_insert(0u32) |= 1 << state;
            }
            let id = node.id;
            for (layout, groups) in [(true, layout), (false, visual)] {
                if groups.len() == 1 {
                    continue;
                }
                for (value, mask) in groups {
                    let change = if layout {
                        format!("Change::Layout(nodes[{id}],Box::new({value}))")
                    } else {
                        format!("Change::Visual(nodes[{id}],{value})")
                    };
                    writeln!(out,"if ({mask}u32 >> next)&1 !=0 && ({mask}u32 >> *state)&1 == 0 {{ changes.push({change}); }}").unwrap();
                }
            }
        }
        out.push_str("if !changes.is_empty(){scene.apply(changes).unwrap();}\nscene.control(h,label,ui::Role::Switch(next&bit!=0)).unwrap();\n*state=next;\n}");
        out
    }

    /// Generate a standalone Rust entry point against Ruvis's desktop API.
    pub fn rust(&self) -> String {
        if self.motion_media
            || self.orientation_media
            || self.extra_axes.iter().any(|a| !a.is_empty())
            || !self.breakpoints.is_empty()
            || self.nodes.iter().any(|n| {
                !n.relations.is_empty()
                    || n.state_mask != 0
                    || n.lookup.keys().any(|(g, _, _)| g % 2 == 1)
                    || n.live_styles.iter().any(|s| {
                        s.needs_scene_style()
                            || (matches!(n.primitive.as_str(), "text" | "span" | "br")
                                && s.text_background().is_some())
                            || s.visible_overflow != n.styles[0].visible_overflow
                    })
            })
        {
            return live::standalone(self);
        }
        let root = &self.nodes[0];
        let title = root
            .resource("title")
            .map_or_else(|| "\"Ruvue\"".into(), |i| format!("STRINGS[{i}]"));
        let boundary = self.tab_boundary();
        let width = root.px("width", 480.) as u32;
        let height = root.px("height", 240.) as u32;
        let (root_layout, root_visual) = root.values(0);
        let dark_page =
            root.source_tag == "$viewport" && root.styles[0].scheme.as_deref() == Some("dark");
        let mut out = format!(
            r#"use ruvis::{{desktop, ui::{{self, Change, Scene, taffy::prelude::*}}}};
#[allow(dead_code)]
const STRINGS: &[&str] = &{:?};
{PAGE_BACKGROUND}
fn build() -> (Scene, Vec<ui::Handle>) {{
    let mut scene = Scene::new({width}, {height}, 1.0).unwrap();
    set_page_background(&mut scene, {dark_page});
    scene.set_tab_boundary(ui::TabBoundary::{boundary});
    let _n0 = scene.root();
    scene.apply(vec![Change::Layout(_n0, Box::new({root_layout})), Change::Visual(_n0,{root_visual})]).unwrap();
"#,
            self.resources
        );
        for n in &self.nodes[1..] {
            let id = n.id;
            let mut parent = n.parent.unwrap();
            while self.nodes[parent].primitive == "contents" {
                parent = self.nodes[parent].parent.unwrap();
            }
            let (layout, visual) = n.values(0);
            writeln!(
                out,
                "    let _n{id} = scene.append(_n{parent}, {layout}, {visual}).unwrap();"
            )
            .unwrap();
            let [x, y] = n.styles[0].visible_overflow;
            if x || y {
                writeln!(
                    out,
                    "    scene.set_overflow_visible(_n{id}, {x}, {y}).unwrap();"
                )
                .unwrap();
            }
        }
        let handles = (0..self.nodes.len())
            .map(|id| format!("_n{id}"))
            .collect::<Vec<_>>()
            .join(",");
        for (&index, &id) in &self.controls {
            let label = &self.switches[index];
            writeln!(
                out,
                "    scene.control(_n{id}, {label:?}, ui::Role::Switch(false)).unwrap();"
            )
            .unwrap();
        }
        let runtime = self.runtime();
        writeln!(out,r#"    (scene, vec![{handles}])
}}
{runtime}
fn main() {{
    let (scene, nodes) = build();
    let mut state=0usize;
    let smoke = std::env::args_os().any(|arg| arg == "--smoke");
    desktop::run_interactive({title}, scene, move |s,h| activate(s,&nodes,&mut state,h), move |scene, stats, wake| {{
        if smoke {{
            println!("Presented {{}} draws, {{}} painted", scene.display_list().len(), stats.painted);
            wake.close();
        }}
    }}).unwrap();
}}"#).unwrap();
        out
    }
}

// Clear behind all CSS painting, including propagated translucent backgrounds.
const PAGE_BACKGROUND: &str = r#"
fn set_page_background(scene: &mut Scene, dark_root: bool) {
    let dark = 0x121212;
    scene.set_viewport_background(if dark_root { dark } else { 0xffffff }, dark);
}
"#;

impl StaticNode {
    fn values(&self, state: usize) -> (String, String) {
        self.styled(&self.styles[state])
    }
    fn styled(&self, style: &crate::style::Style) -> (String, String) {
        (style.layout(&self.layout_base(style)), self.visual(style))
    }
    fn layout_base(&self, style: &crate::style::Style) -> String {
        let n = self;
        let base = if n.id == 0 && !style.explicit_flex() {
            "s.flex_direction=FlexDirection::Column;".into()
        } else {
            String::new()
        };
        let mut base = base;
        if n.primitive == "img" {
            for key in ["width", "height"] {
                if let Some(StaticProperty::Pixels(v)) = n.properties.get(key) {
                    write!(base, "s.size.{key}=ui::taffy::prelude::length({v:?});").unwrap();
                }
            }
        }
        base
    }
    fn visual(&self, style: &crate::style::Style) -> String {
        let n = self;
        if matches!(n.primitive.as_str(), "text" | "span" | "br") {
            style.text(n.resource("text").unwrap())
        } else {
            style.panel()
        }
    }
    fn px(&self, key: &str, default: f32) -> f32 {
        match self.properties.get(key) {
            Some(StaticProperty::Pixels(n)) => *n,
            _ => default,
        }
    }
    fn resource(&self, key: &str) -> Option<usize> {
        match self.properties.get(key) {
            Some(StaticProperty::Resource(i)) => Some(*i),
            _ => None,
        }
    }
}

impl Program {
    // Keep this private to the instrumented binary. No field names, raw keys,
    // property values, file paths or expression literals cross the boundary.
    pub(crate) fn inspector_schema(&self, entry: &std::path::Path) -> serde_json::Value {
        use serde_json::json;
        let mut files = provider_sources::Files::new();
        let mut paths = Vec::new();
        let mut modules = Vec::new();
        let mut sites = Vec::new();
        if let Some(root) = &self.behavior {
            for (id, m) in root.declarations().enumerate() {
                paths.push(if id == 0 { entry } else { m.path.as_path() });
                let fields = m
                    .reads
                    .iter()
                    .enumerate()
                    .filter(|(_, (k, _))| !m.getters.contains(*k) && !m.inject.contains_key(*k))
                    .map(|(i, (k, (ty, _)))| {
                        (
                            format!("field{i}"),
                            json!(format!("{ty:?}")),
                            m.props.contains_key(k),
                        )
                    });
                let mut props = serde_json::Map::new();
                let mut state = serde_json::Map::new();
                for (k, v, prop) in fields {
                    if prop {
                        props.insert(k, v);
                    } else {
                        state.insert(k, v);
                    }
                }
                modules.push(json!({"name":format!("Module{id}"),"props":props,"state":state}));
            }
            for (i, site) in root.plan.sites.iter().enumerate() {
                let mut data = modules[site.module].clone();
                data["dependencies"] = provider_sources::dependencies(
                    &root.plan.slots,
                    i,
                    root.declarations().nth(site.module).unwrap().reads.len(),
                );
                data["site"] = json!(i);
                data["parentSite"] = json!(site.parent);
                sites.push(data);
            }
        }
        let nodes = self
            .ui
            .nodes
            .iter()
            .map(|n| {
                let styles = n
                    .live_styles
                    .iter()
                    .map(|s| s.layout.keys().collect::<Vec<_>>())
                    .collect::<Vec<_>>();
                let mut meta =
                    json!({"tag":n.source_tag,"roots":n.component_sites,"styles":styles});
                if let Some(path) = n.source_module.and_then(|id| paths.get(id))
                    && let Some(file) = files.load(path)
                    && let Some(src) = file.position(n.byte, &n.source_tag, true)
                {
                    meta["source"] = src.clone();
                    for &id in &n.component_sites {
                        if self
                            .behavior
                            .as_ref()
                            .and_then(|b| b.plan.sites.get(id))
                            .map(|s| s.module)
                            == n.source_module
                        {
                            sites[id]["source"] = src.clone();
                        }
                    }
                    if n.source_module == Some(0)
                        && !sites.is_empty()
                        && sites[0].get("source").is_none()
                    {
                        sites[0]["source"] = src;
                    }
                    let rules=n.live_styles.iter().map(|s|{
                        s.origins.iter().flat_map(|v|v.iter()).filter_map(|(name,byte)|{
                            let loc=file.position(*byte,name,false)?;
                            Some(json!({"origin":"matched-declaration","property":name,"source":loc}))
                        }).collect::<Vec<_>>()
                    }).collect::<Vec<_>>();
                    meta["rules"]=json!(rules);
                }
                meta
            })
            .collect::<Vec<_>>();
        json!({"nodes":nodes,"sites":sites})
    }
}

#[cfg(test)]
mod reuse_tests {
    use super::*;

    #[test]
    fn attribute_choices_include_unknown_but_never_combine_values_of_one_attribute() {
        let mut fields = vec![("checked", String::new())];
        fields.extend(
            [
                "@[data-size=s]",
                "@[data-size=m]",
                "@[data-size=l]",
                "@[data-tone=blue]",
                "@[data-tone=red]",
                "@[data-tone=green]",
                "@[data-tone=white]",
                "@[data-tone=black]",
            ]
            .map(|s| (s, String::new())),
        );
        let bits = local_variants(&fields, 0).unwrap();
        assert_eq!(bits.len(), 2 * 4 * 6);
        assert!(bits.contains(&0));
        assert!(bits.contains(&(1 | 8 | 256)));
        assert!(
            bits.iter()
                .all(|bits| (bits & 14).count_ones() <= 1 && (bits & 496).count_ones() <= 1)
        );
        assert!(local_variants(&fields, 1 << 21).is_err());
        assert!(local_variants(&vec![("flag", String::new()); 9], 0).is_err());
    }

    #[test]
    fn packed_attribute_codes_preserve_independent_classes_and_all_combinations() {
        let names: Vec<_> = (0..3)
            .flat_map(|k| (0..7).map(move |i| format!("@[data-k{k}=v{i}]")))
            .collect();
        let mut fields = vec![("a", "a".to_owned()), ("b", "b".to_owned())];
        fields.extend(
            names
                .iter()
                .enumerate()
                .map(|(i, n)| (n.as_str(), format!("f{i}"))),
        );
        let (paths, codes) = pack_choices(&fields, 2);
        assert_eq!(paths.len(), 11);
        assert_eq!(codes[..2], [1, 2]);
        let mut seen = std::collections::BTreeSet::new();
        for bits in local_variants(&fields, 0).unwrap() {
            let mut packed = 0;
            for (i, path) in paths.iter().enumerate() {
                if path.split('|').any(|p| {
                    fields
                        .iter()
                        .enumerate()
                        .any(|(j, (_, k))| k == p && bits & (1 << j) != 0)
                }) {
                    packed |= 1 << i;
                }
            }
            assert_eq!(
                packed,
                codes
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| bits & (1 << i) != 0)
                    .fold(0, |a, (_, v)| a | v)
            );
            assert!(seen.insert(packed));
        }
        assert_eq!(seen.len(), 4 * 8 * 8 * 8);
    }

    #[test]
    fn viewport_boxes_require_explicit_offsets_and_stable_attachment() {
        let compile = |rules: &str| {
            let src = format!(
                r#"<template><div><div class="note"/></div></template><style>{rules}</style>"#
            );
            let mut c = ruvue_compiler::compile_entry(&src, Path::new(".")).unwrap();
            crate::style::prepare(&mut c.styles);
            lower_with_features(
                &c,
                &[],
                |at, m| Diagnostic::new(Path::new("Fixed.rv"), &src, at, m),
                RendererFeatures {
                    navigation_order: true,
                    ..Default::default()
                },
                None,
            )
        };
        let ui = compile(".note{position:fixed;right:2px;bottom:0}").unwrap();
        assert_eq!(
            ui.nodes[2].live_styles[0].layout["position"],
            "Position::Fixed"
        );
        assert!(!ui.rust().contains("Position::Fixed"));
        assert!(compile(".note{position:fixed;left:0}").is_err());
        assert!(compile(".note{position:fixed;opacity:0;width:0;height:0}").is_ok());
        assert!(compile(".note{position:fixed;opacity:0;width:1px;height:0}").is_err());
        for extra in ["min-width:1px", "padding:2px", "border:1px solid red"] {
            assert!(
                compile(&format!(
                    ".note{{position:fixed;opacity:0;width:0;height:0;{extra}}}"
                ))
                .is_err()
            );
        }
        assert!(
            compile(".note{position:fixed;top:0;left:0}.note:hover{position:absolute}").is_err()
        );
    }

    #[test]
    fn atomic_lines_partition_style_owners_without_changing_selector_parents() {
        let src = r#"<template>
            <div class="wrap"><div class="a"/><div class="b"/></div>
            <div class="wrap"><div/></div>
            <div class="wrap"><div class="a"/></div>
            </template><style>
            .wrap>.a {display:inline-block;color:red;flex:1 1 8px;margin-left:auto;align-self:end} .b {display:inline-grid}
            </style>"#;
        let mut c = ruvue_compiler::compile_entry(src, Path::new(".")).unwrap();
        crate::style::prepare(&mut c.styles);
        let ui = lower(&c, &[], |at, m| {
            Diagnostic::new(Path::new("Lines.rv"), src, at, m)
        })
        .unwrap();
        let parents = ui
            .nodes
            .iter()
            .filter(|n| n.parent == Some(0))
            .collect::<Vec<_>>();
        assert_eq!(parents.len(), 3);
        assert_eq!(
            parents[0].live_styles[0].layout["flex_wrap"],
            "FlexWrap::Wrap"
        );
        for item in [&ui.nodes[2].styles[0], &ui.nodes[2].live_styles[0]] {
            assert_eq!(item.layout["flex_shrink"], "0.0");
            for key in ["flex_grow", "flex_basis", "align_self", "margin.left"] {
                assert!(!item.layout.contains_key(key), "{key}");
            }
        }
        assert_eq!(parents[0].styles[0].layout["display"], "Display::Flex");
        assert!(parents[1].live_styles[0].block_container());
        assert_ne!(parents[0].style_owner, parents[1].style_owner);
        assert_eq!(parents[0].style_owner, parents[2].style_owner);
        assert_eq!(
            ui.nodes[2].live_styles[0].text_ink(),
            "ui::Ink::Rgb(16711680)"
        );
    }

    #[test]
    fn generated_focus_border_preserves_span_control_children() {
        let src = r#"<template>
            <span class="choice"><input type="checkbox"/><div class="indicator"/></span>
            <span class="choice"><input type="radio"/><span>Label</span></span>
            <span class="choice">Caption</span>
        </template>
        <style>.choice {display:flex;position:relative}
            .choice:focus-within:input-modality(keyboard)::after {
                content:""; position:absolute; inset:-2px; pointer-events:none;
            }</style>"#;
        let mut component = ruvue_compiler::compile_entry(src, Path::new(".")).unwrap();
        crate::style::prepare(&mut component.styles);
        document_boxes(&mut component);
        let tags: Vec<Vec<_>> = component.root.children[0].children[0]
            .children
            .iter()
            .filter(|c| c.tag == "span")
            .map(|node| {
                node.children
                    .iter()
                    .map(|c| c.source_tag.as_str())
                    .collect()
            })
            .collect();
        assert_eq!(tags.len(), 3);
        assert_eq!(tags[0], ["input", "div", "$after"]);
        assert_eq!(tags[1], ["input", "span", "$after"]);
        assert_eq!(tags[2], [""]);
    }

    #[test]
    fn generated_boxes_preserve_button_and_link_children() {
        let src = r##"<template>
            <button class="trigger"><span>Open</span> <span>now</span></button>
            <a class="trigger" href="#page"><span>Read</span> <span>more</span></a>
            <input/>
        </template>
            <style>.trigger::before,.trigger:focus:input-modality(keyboard)::after,input::after {
                content:""; position:absolute; pointer-events:none;
            }</style>"##;
        let mut component = ruvue_compiler::compile_entry(src, Path::new(".")).unwrap();
        crate::style::prepare(&mut component.styles);
        document_boxes(&mut component);
        let children: Vec<_> = component.root.children[0].children[0]
            .children
            .iter()
            .filter(|c| c.content.is_none())
            .collect();
        for trigger in &children[..2] {
            assert_eq!(
                trigger
                    .children
                    .iter()
                    .filter(|c| c.content.is_none())
                    .map(|c| c.source_tag.as_str())
                    .collect::<Vec<_>>(),
                ["$before", "span", "span", "$after"]
            );
        }
        assert!(children[2].children.is_empty());
    }

    #[test]
    fn page_background_uses_only_the_document_scheme() {
        for (css, expected) in [
            ("", false),
            ("div {color-scheme:dark}", false),
            (
                "body {color-scheme:dark;background:rgba(10,20,30,0.5)}",
                false,
            ),
            ("html {color-scheme:light dark}", false),
            ("html {color-scheme:dark} body {color-scheme:light}", true),
            (":root {color-scheme:dark}", true),
        ] {
            let src = format!("<template><div/></template><style>{css}</style>");
            let mut component = ruvue_compiler::compile_entry(&src, Path::new(".")).unwrap();
            crate::style::prepare(&mut component.styles);
            document_boxes(&mut component);
            let ui = lower(&component, &[], |at, m| {
                Diagnostic::new(Path::new("Page.rv"), &src, at, m)
            })
            .unwrap();
            let root = &ui.nodes[0];
            assert_eq!(
                root.source_tag == "$viewport" && root.styles[0].scheme.as_deref() == Some("dark"),
                expected,
                "{css}"
            );
            let host = ui.rust();
            assert!(host.contains(PAGE_BACKGROUND.trim()));
            if host.contains("fn build() -> (Scene, Vec<ui::Handle>)") {
                assert!(host.contains(&format!("set_page_background(&mut scene, {expected});")));
            }
        }
    }

    #[test]
    fn document_canvas_retains_both_body_paint_variants() {
        let src = r#"<template width="320px" title="Canvas" class="app"><div/></template>
        <style>body {background:#123456}
        @media (min-width:300px) { :root {background:#abcdef} }
        html > body.app > div {background:#fedcba}</style>"#;
        let mut component = ruvue_compiler::compile_entry(src, Path::new(".")).unwrap();
        crate::style::prepare(&mut component.styles);
        document_boxes(&mut component);
        let ui = lower(&component, &[], |at, m| {
            Diagnostic::new(Path::new("Example.rv"), src, at, m)
        })
        .unwrap();
        let nodes = &ui.nodes;
        assert_eq!(nodes[0].px("width", 0.), 320.);
        assert_eq!(ui.resources[nodes[0].resource("title").unwrap()], "Canvas");
        let panels = |index: usize| {
            nodes[index]
                .live_styles
                .iter()
                .map(|s| s.panel())
                .collect::<std::collections::BTreeSet<_>>()
        };
        assert_eq!(panels(0).len(), 2);
        assert_eq!(panels(1).len(), 1);
        assert_eq!(panels(2).len(), 2);
        assert!(
            panels(3)
                .iter()
                .all(|v| v.contains(&0xfedcba_u32.to_string()))
        );
    }

    #[test]
    fn projected_selector_values_participate_in_style_reuse() {
        let src = r#"<template width="320px" height="200px">
            <div data-tone="light"/><div data-tone="dark"/><div data-tone="light"/>
        </template>
        <style>[data-tone=dark] {background-color:#123456}</style>"#;
        let mut component = ruvue_compiler::compile_entry(src, Path::new(".")).unwrap();
        for node in component
            .root
            .children
            .iter_mut()
            .filter(|node| node.content.is_none())
        {
            node.attributes[0].role = Role::Selector;
        }
        crate::style::prepare(&mut component.styles);
        let ui = lower(&component, &[], |at, m| {
            Diagnostic::new(Path::new("Example.rv"), src, at, m)
        })
        .unwrap();
        let nodes = &ui.nodes;
        assert_ne!(nodes[1].style_owner, nodes[2].style_owner);
        assert_eq!(nodes[1].style_owner, nodes[3].style_owner);
        assert!(
            nodes[2].live_styles[0]
                .panel()
                .contains(&0x123456_u32.to_string())
        );
    }

    #[test]
    fn repeated_styles_keep_instance_bindings_and_parent_context() {
        let src = r#"<template width="320px" height="200px">
            <div class="red"><div :class="{ active: .first }"/></div>
            <div class="red"><div :class="{ active: .second }"/></div>
            <div class="blue"><div :class="{ active: .first }"/></div>
            <div class="red"><div :class="{ other: .first }"/></div>
          </template>
        <style>
        .red {color: red;} .blue {color: blue;}
        .active {font-weight: 600;} .other {font-weight: 700;}
        </style>"#;
        let mut component = ruvue_compiler::compile_entry(src, Path::new(".")).unwrap();
        crate::style::prepare(&mut component.styles);
        let ui = lower(&component, &[], |at, m| {
            Diagnostic::new(Path::new("Example.rv"), src, at, m)
        })
        .unwrap();
        let n = &ui.nodes;
        assert!(Arc::ptr_eq(&n[2].live_styles, &n[4].live_styles));
        assert!(Arc::ptr_eq(&n[2].lookup, &n[4].lookup));
        assert_eq!(n[1].query_classes, [("red".into(), 0, 0)]);
        assert_eq!(n[2].query_classes, [("active".into(), 0, 1 << 13)]);
        assert_eq!(n[8].query_classes, [("other".into(), 0, 1 << 13)]);
        assert_eq!(n[2].class_fields, [".first"]);
        assert_eq!(n[4].class_fields, [".second"]);
        assert_ne!(n[2].live_styles, n[6].live_styles);
        assert_ne!(n[2].live_styles, n[8].live_styles);
    }

    #[test]
    fn descendant_tokens_retain_nested_fallbacks_but_ignore_unrelated_branches() {
        let src = r#"<template>
          <div :class="{ hot: .hot, extra: .extra }">
            <div><div class="leaf"/></div><div class="other"/>
          </div>
        </template>
        <style>
        .hot { --tone: #ff0000; }
        .extra { --other: #00ff00; }
        .leaf { --alias: var(--missing, var(--tone, #0000ff)); color: var(--alias); }
        .other { color: var(--other, black); }
        </style>"#;
        let mut component = ruvue_compiler::compile_entry(src, Path::new(".")).unwrap();
        crate::style::prepare(&mut component.styles);
        let ui = lower(&component, &[], |at, m| {
            Diagnostic::new(Path::new("Example.rv"), src, at, m)
        })
        .unwrap();
        let nodes = &ui.nodes;
        assert_eq!(nodes[1].live_styles.len(), 4);
        assert_eq!(nodes[2].live_styles.len(), 2);
        for bits in 0..4 {
            let parent = nodes[1].lookup[&(0, 0, bits << 13)];
            let next =
                |idx: usize, p: usize| nodes[idx].lookup[&(0, nodes[idx].inherited_ids[p], 0)];
            assert_eq!(
                nodes[3].live_styles[next(3, next(2, parent))].svg_color(),
                if bits & 1 != 0 { "#ff0000" } else { "#0000ff" }
            );
            assert_eq!(
                nodes[4].live_styles[next(4, parent)].svg_color(),
                if bits & 2 != 0 { "#00ff00" } else { "#000000" }
            );
        }
    }

    #[test]
    fn cached_pseudo_states_keep_all_slots_and_charge_only_real_cascades() {
        let src = r#"<template width="320px" height="200px">
          <div :class="{ big: .big, bold: .bold }">
            <div class="x" :class="{ hot: .hot, a: .a, b: .b, c: .c, d: .d, e: .e, f: .f, g: .g }"/>
          </div>
        </template><style>
          .big { font-size: 24px; }
          .bold { font-weight: 700; }
          .a, .b, .c, .d, .e, .f, .g { padding: 1px; }
          .x { color: #123456; }
          .hot:hover { color: #abcdef; }
          .hot:active { opacity: 0.5; }
          .hot:focus-within { margin: 2px; }
          .x:disabled { padding: 3px; }
        </style>"#;
        let mut component = ruvue_compiler::compile_entry(src, Path::new(".")).unwrap();
        crate::style::prepare(&mut component.styles);
        let ui = lower(&component, &[], |at, m| panic!("{at}: {m}")).unwrap();
        let x = &ui.nodes[2];
        assert_eq!(x.lookup.len(), 1024 * 10);
        for parent in 0..4 {
            for bits in 0usize..256 {
                let base = bits << 13;
                let id = |flags: usize| x.lookup[&(0, parent, base | flags)];
                assert_eq!(
                    x.live_styles[id(1)].svg_color(),
                    if bits & 1 == 0 { "#123456" } else { "#abcdef" }
                );
                for flag in [1, 2, 16] {
                    assert_eq!(id(0) == id(flag), bits & 1 == 0);
                }
                assert_ne!(id(0), id(8));
            }
        }
    }

    #[test]
    fn descendant_rules_only_split_branches_with_reachable_targets() {
        let src = r#"<template width="320px" height="200px">
          <div class="panel"><div class="other"/></div>
          <div class="panel"><div><div :class="{ target: .shown }"/></div></div>
          <div class="panel"><div class="unrelated"/></div>
        </template><style>
          @media (min-width: 200px) { .panel:hover .target { color: #123456; } }
        </style>"#;
        let mut component = ruvue_compiler::compile_entry(src, Path::new(".")).unwrap();
        crate::style::prepare(&mut component.styles);
        let ui = lower(&component, &[], |at, m| panic!("{at}: {m}")).unwrap();
        let n = &ui.nodes;
        assert_eq!(n[1].lookup.len(), 1);
        assert!(!n[1].viewport_sensitive);
        assert_ne!(n[1].style_owner, n[3].style_owner);
        assert_eq!(n[1].style_owner, n[6].style_owner);
        let row = |index: usize, band: usize, parent: usize, slot: usize| {
            let node = &n[index];
            let group = if node.viewport_sensitive { band * 2 } else { 0 };
            node.lookup[&(group, node.inherited_ids[parent], slot)]
        };
        for band in 0..3 {
            for hovered in 0..2 {
                let panel = row(3, band, 0, hovered);
                let middle = row(4, band, panel, 0);
                for enabled in 0..2 {
                    let child = row(5, band, middle, enabled << 13);
                    assert_eq!(
                        n[5].live_styles[child].svg_color() == "#123456",
                        band >= 1 && hovered == 1 && enabled == 1
                    );
                }
            }
        }
    }

    #[test]
    fn sibling_branches_keep_distinct_paths_even_with_the_same_mask() {
        for (left, right) in [("a", "b"), ("b", "a")] {
            let src = format!(
                r#"<template width="320px" height="200px">
                  <div class="panel"><div class="{left}"/></div>
                  <div class="panel"><div class="{right}"/></div>
                </template><style>
                  .panel:hover .a {{ color: #123456; }}
                  .panel:active .b {{ color: #abcdef; }}
                  .panel:hover {{ padding: 1px; }}
                  .panel:active {{ padding: 2px; }}
                </style>"#
            );
            let mut component = ruvue_compiler::compile_entry(&src, Path::new(".")).unwrap();
            crate::style::prepare(&mut component.styles);
            let ui = lower(&component, &[], |at, m| panic!("{at}: {m}")).unwrap();
            let n = &ui.nodes;
            assert_eq!(n[1].state_mask, n[3].state_mask);
            for (index, class) in [(1, left), (3, right)] {
                let parent = &n[index];
                let child = &n[index + 1];
                let (mask, ink) = if class == "a" {
                    (1, "#123456")
                } else {
                    (2, "#abcdef")
                };
                for slot in 0..4 {
                    let pid = parent.lookup[&(0, 0, slot)];
                    let id = child.lookup[&(0, child.inherited_ids[pid], 0)];
                    assert_eq!(child.live_styles[id].svg_color() == ink, slot & mask != 0);
                }
            }
        }
    }

    #[test]
    fn descendant_class_paths_share_only_the_local_cascade() {
        let src = r#"<template width="320px" height="200px">
          <div :class="{ big: .big, bold: .bold }">
            <div class="x" :class="{ a: .a, b: .b, c: .c, d: .d, e: .e, f: .f, g: .g, h: .h }">
              <div class="tail"/>
            </div>
          </div>
        </template><style>
          .big { font-size: 24px; }
          .bold { font-weight: 700; }
          .x:hover { opacity: 0.75; }
          .x:active { margin: 2px; }
          .x:focus-within { padding: 1px; }
          .x:disabled { margin: 3px; }
          .a .tail { color: #123456; }
          .b .tail, .c .tail, .d .tail, .e .tail, .f .tail, .g .tail { padding: 1px; }
          .h .tail { color: #abcdef; }
        </style>"#;
        let mut c = ruvue_compiler::compile_entry(src, Path::new(".")).unwrap();
        crate::style::prepare(&mut c.styles);
        let ui = lower(&c, &[], |at, m| panic!("{at}: {m}")).unwrap();
        let x = &ui.nodes[2];
        let tail = &ui.nodes[3];
        assert_eq!(x.lookup.len(), 4 * 256 * 10);
        for parent in 0..4 {
            for bits in 0usize..256 {
                let base = bits << 13;
                let id = x.lookup[&(0, parent, base)];
                assert_ne!(id, x.lookup[&(0, parent, base | 1)]);
                let child = tail.lookup[&(0, tail.inherited_ids[id], 0)];
                let color = tail.live_styles[child].svg_color();
                if bits & 128 != 0 {
                    assert_eq!(color, "#abcdef");
                } else if bits & 1 != 0 {
                    assert_eq!(color, "#123456");
                } else {
                    assert_eq!(color, x.live_styles[id].svg_color());
                }
            }
        }
    }

    #[test]
    fn large_parent_blocks_require_every_slot_to_agree() {
        let src = r#"<template width="320px" height="200px">
          <div :class="{ big: .big, bold: .bold, red: .red, off: .off }">
            <div class="x" :class="{ a: .a, b: .b, c: .c, d: .d, e: .e, f: .f, g: .g, h: .h }"/>
          </div>
        </template><style>
          .big { font-size: 24px; }
          .bold { font-weight: 700; }
          .red { color: #dd0000; }
          .off { pointer-events: none; }
          .x { color: #123456; }
          .x:hover { opacity: 0.75; }
          .x:active { margin: 2px; }
          .x:focus-within { padding: 1px; }
          .x:disabled { margin: 3px; }
          .a.b.c.d.e.f.g.h:disabled { padding: 4px; }
        </style>"#;
        let check = |src: &str| {
            let mut c = ruvue_compiler::compile_entry(src, Path::new(".")).unwrap();
            crate::style::prepare(&mut c.styles);
            lower_with_features(
                &c,
                &[],
                |at, m| Diagnostic::new(Path::new("Blocks.rv"), src, at, m),
                RendererFeatures {
                    pointer_events: true,
                    ..Default::default()
                },
                None,
            )
        };
        let ui = check(src).unwrap();
        let x = &ui.nodes[2];
        assert_eq!(x.lookup.len(), 8 * 256 * 10);
        let pid = |bits| x.inherited_ids[ui.nodes[1].lookup[&(0, 0, bits << 13)]];
        for bits in 0usize..16 {
            assert_eq!(pid(bits), pid(bits ^ 4));
            let last = x.lookup[&(0, pid(bits), (255 << 13) | 8 | 16)];
            assert_eq!(x.live_styles[last].pointer_excluded, bits & 8 != 0);
        }
        let read = src.replace("padding: 4px;", "padding: 4px; color: inherit;");
        assert!(
            check(&read)
                .unwrap_err()
                .to_string()
                .contains("Too many inherited style lookup rows")
        );
    }

    #[test]
    fn equivalent_bands_reuse_cascades_without_losing_exact_lookup_keys() {
        let src = r#"<template width="320px" height="200px">
            <div :class="{ hot: .hot }">
              <div class="x" :class="{ a: .a, b: .b, c: .c, d: .d, e: .e, f: .f, g: .g, h: .h }"/>
            </div>
        </template><style>
          .hot { color: #123456; }
          .x:focus-visible { opacity: 0.75; }
          .a, .b, .c, .d, .e, .f, .g, .h { padding: 1px; }
          @media (max-width: 200px) { .x { color: #abcdef; } }
          @media (max-height: 150px) { .x { padding: 2px; } }
        </style>"#;
        let mut component = ruvue_compiler::compile_entry(src, Path::new(".")).unwrap();
        crate::style::prepare(&mut component.styles);
        let ui = lower(&component, &[], |at, m| panic!("{at}: {m}")).unwrap();
        let n = &ui.nodes;
        let x = &n[2];
        assert_eq!(x.lookup.len(), 9 * 2 * 256 * 2);
        for band in 0..9 {
            for hot in 0..2 {
                let parent = n[1].lookup[&(0, 0, hot << 13)];
                let pid = x.inherited_ids[parent];
                for flags in [0, 4] {
                    for classes in 0..256 {
                        let slot = flags | (classes << 13);
                        let id = x.lookup[&(band * 2, pid, slot)];
                        let equivalent =
                            usize::from(band % 3 == 2) * 2 + usize::from(band / 3 == 2) * 6;
                        assert_eq!(id, x.lookup[&(equivalent * 2, pid, slot)]);
                        if hot == 1 {
                            assert_eq!(
                                x.live_styles[id].svg_color(),
                                if band % 3 == 2 { "#123456" } else { "#abcdef" }
                            );
                        }
                    }
                }
            }
        }
        let error = |more: &str| {
            let source = src.replace("</style>", &format!("{more}</style>"));
            let mut c = ruvue_compiler::compile_entry(&source, Path::new(".")).unwrap();
            crate::style::prepare(&mut c.styles);
            lower(&c, &[], |at, m| {
                Diagnostic::new(Path::new("Bands.rv"), &source, at, m)
            })
            .unwrap_err()
            .to_string()
        };
        // Equality now has a distinct rule set on both axes, so all nine
        // groups require separate work even where the style happens to match.
        assert!(
            error(
                "@media (min-width: 200px) { .x { margin: 0; } }
                 @media (min-height: 150px) { .x { margin: 0; } }"
            )
            .contains("Too many inherited style combinations")
        );
        // Unrelated breakpoints can still exhaust the expanded table budget.
        assert!(
            error(
                "@media (min-width: 400px) { .other { margin: 0; } }
                 @media (min-height: 300px) { .other { margin: 0; } }
                 @media (min-height: 400px) { .other { margin: 0; } }"
            )
            .contains("Too many inherited style lookup rows")
        );
        // An unconditional keyframe set may reuse full groups even though the
        // declaration-level cascade memo is disabled for animation rules.
        let animated = src.replace(
            "</style>",
            "@keyframes pulse { from {opacity:0} to {opacity:1} }
             .x { animation:pulse 1s linear forwards } </style>",
        );
        let mut c = ruvue_compiler::compile_entry(&animated, Path::new(".")).unwrap();
        crate::style::prepare(&mut c.styles);
        let ui = lower(&c, &[], |at, m| panic!("{at}: {m}")).unwrap();
        assert_eq!(ui.nodes[2].lookup.len(), x.lookup.len());
    }

    #[test]
    fn conditional_keyframes_keep_distinct_media_groups() {
        let src = r#"<template width="320px" height="200px">
          <div class="x"/>
        </template><style>
          @media (min-height: 200px) {
            @keyframes pulse { from {opacity:0} to {opacity:1} }
          }
          .x { animation:pulse 1s linear forwards }
        </style>"#;
        let mut c = ruvue_compiler::compile_entry(src, Path::new(".")).unwrap();
        crate::style::prepare(&mut c.styles);
        let ui = lower(&c, &[], |at, m| panic!("{at}: {m}")).unwrap();
        let x = &ui.nodes[1];
        assert_ne!(x.lookup[&(0, 0, 0)], x.lookup[&(2, 0, 0)]);
        assert_eq!(x.lookup[&(2, 0, 0)], x.lookup[&(4, 0, 0)]);
    }

    #[test]
    fn inherited_colors_survive_unrelated_resolution_bands() {
        let src = r#"<template width="320px" height="200px">
          <div class="parent"><div/></div><div class="other"/>
        </template><style>
          .parent { color: #112233; }
          @media (min-width: 200px) { .parent { color: #445566; } }
          @media (resolution > 1dppx) { .other { opacity: 0.6; } }
        </style>"#;
        let mut component = ruvue_compiler::compile_entry(src, Path::new(".")).unwrap();
        crate::style::prepare(&mut component.styles);
        let ui = lower(&component, &[], |at, m| panic!("{at}: {m}")).unwrap();
        let n = &ui.nodes;
        assert!(n[1].viewport_sensitive);
        assert!(!n[2].viewport_sensitive);
        assert_eq!(n[2].lookup.len(), 2);
        for band in 0..9 {
            let root = n[0].lookup[&(0, 0, 0)];
            let parent = n[1].lookup[&(band * 2, n[1].inherited_ids[root], 0)];
            let child = n[2].lookup[&(0, n[2].inherited_ids[parent], 0)];
            assert_eq!(
                n[2].live_styles[child].svg_color(),
                if band % 3 == 0 { "#112233" } else { "#445566" }
            );
        }
    }

    #[test]
    fn descendant_media_reuses_only_unconditional_identical_prefixes() {
        let src = r#"<template width="320px" height="200px">
          <div class="outer"><div class="leaf"/></div>
          <div class="single"><div class="leaf"/></div>
        </template><style>
          .outer:hover .leaf { color: #112233 }
          @media (prefers-reduced-motion: reduce) {
             .outer:hover .leaf { color: #445566 }
             .single:hover .leaf { color: #778899 }
          }
          @media (min-width: 200px) { .outer:hover .leaf { padding: 4px } }
        </style>"#;
        let mut c = ruvue_compiler::compile_entry(src, Path::new(".")).unwrap();
        crate::style::prepare(&mut c.styles);
        let ui = lower(&c, &[], |at, m| panic!("{at}: {m}")).unwrap();
        let n = &ui.nodes;
        assert!(!n[1].motion_sensitive && !n[1].viewport_sensitive);
        assert!(n[2].motion_sensitive && n[2].viewport_sensitive);
        assert!(n[3].motion_sensitive);
        let root = n[0].lookup[&(0, 0, 0)];
        for flags in [0, 1] {
            let parent = n[1].lookup[&(0, n[1].inherited_ids[root], flags)];
            let pid = n[2].inherited_ids[parent];
            for (motion, color) in [(0, "#112233"), (1, "#445566")] {
                let at = |band: usize| n[2].lookup[&((band + 3 * motion) * 2, pid, 0)];
                assert_eq!(at(0) != at(2), flags == 1);
                if flags == 1 {
                    assert_eq!(n[2].live_styles[at(0)].svg_color(), color);
                    assert_eq!(n[2].live_styles[at(2)].svg_color(), color);
                }
            }
        }
    }

    #[test]
    fn motion_media_is_local_and_preserves_inherited_values() {
        let src = r#"<template width="320px" height="200px">
            <div class="static"><div/></div>
            <div class="motion"><div class="child"/></div>
        </template>
        <style>
        .motion { color: #123456; }
        @media (prefers-reduced-motion: reduce) { .motion { color: #abcdef; } }
        @media (min-width: 200px) { .static { width: 120px; } }
        </style>"#;
        let mut component = ruvue_compiler::compile_entry(src, Path::new(".")).unwrap();
        crate::style::prepare(&mut component.styles);
        let ui = lower(&component, &[], |at, m| {
            Diagnostic::new(Path::new("Example.rv"), src, at, m)
        })
        .unwrap();
        let n = &ui.nodes;
        for node in &n[..3] {
            assert!(!node.motion_sensitive);
        }
        // The root is invariant. The width query changes the parent's
        // style ID, so retain all reachable inputs on its child.
        assert_eq!(n[0].lookup.len(), 1);
        assert_eq!(n[1].lookup.len(), 3);
        assert_eq!(n[2].lookup.len(), 3);
        assert!(n[3].motion_sensitive);
        for band in 0..3 {
            for (mode, color) in [(0, "#123456"), (1, "#abcdef")] {
                let group = (band * usize::from(n[3].viewport_sensitive) + 3 * mode) * 2;
                let root = n[0].lookup[&(0, 0, 0)];
                let parent = n[3].lookup[&(group, n[3].inherited_ids[root], 0)];
                let child_group = (band * usize::from(n[4].viewport_sensitive)
                    + 3 * mode * usize::from(n[4].motion_sensitive))
                    * 2;
                let id = n[4].lookup[&(child_group, n[4].inherited_ids[parent], 0)];
                assert_eq!(n[4].live_styles[id].svg_color(), color);
            }
        }
    }

    #[test]
    fn resolved_parent_themes_share_rows_until_a_local_reset() {
        let src = r#"<template width="320px" height="200px">
            <div :class="{ light: .light, dark: .dark }">
              <div class="paint"><div class="reset"/></div>
            </div>
          </template>
        <style>
        .light { color-scheme: light; }
        .dark { color-scheme: dark; }
        .paint { color: light-dark(#123456, #abcdef); }
        .reset { color-scheme: light dark; color: light-dark(#123456, #abcdef); }
        </style>"#;
        let mut component = ruvue_compiler::compile_entry(src, Path::new(".")).unwrap();
        crate::style::prepare(&mut component.styles);
        let ui = lower(&component, &[], |at, m| {
            Diagnostic::new(Path::new("Example.rv"), src, at, m)
        })
        .unwrap();
        let n = &ui.nodes;
        assert!(!n[2].themed);
        assert_eq!(n[2].lookup.len(), 2);
        assert!(n[3].themed);
        let colors = ["#123456", "#abcdef"];
        for theme in 0..2 {
            for (mask, forced) in [(0, theme), (1, 0), (2, 1)] {
                let mut id = 0;
                for (i, node) in n.iter().enumerate() {
                    let group = if node.themed { theme } else { 0 };
                    let flags = if i == 1 { mask << 13 } else { 0 };
                    id = node.lookup[&(group, node.inherited_ids[id], flags)];
                    if i >= 2 {
                        assert_eq!(
                            node.live_styles[id].svg_color(),
                            colors[if i == 2 { forced } else { theme }]
                        );
                    }
                }
            }
        }
    }
}

mod provider_sources;
