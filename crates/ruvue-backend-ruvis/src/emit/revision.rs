//! One accepted watch revision. Store pre-line-layout tables only, never DOM or VM state.
use super::*;
use ruvue_css::StyleRule;
use std::collections::BTreeSet;

#[derive(Default)]
pub struct WatchRevision {
    pub(super) frontend: Option<Arc<live::Frontend>>,
    analysis_key: Arc<Vec<u8>>,
    // Slices of one preorder key, in StaticUi::push order (no copied subtrees).
    subtrees: Arc<Vec<std::ops::Range<usize>>>,
    analysis: BTreeMap<usize, Analysis>,
    rules: Vec<StyleRule>,
    environment: Option<Environment>,
    rows: BTreeMap<usize, Row>,
    pub timings: WatchTimings,
    pub(super) structure: Arc<live::delta::Structure>,
}

#[derive(Default, Debug, Serialize)]
pub struct WatchTimings {
    pub reused_frontend: bool,
    pub reused_tree_index: bool,
    pub shared_leaves: usize,
    pub frontend_us: u128,
    pub styles_us: u128,
    pub finish_us: u128,
    pub reused: usize,
    pub reused_matches: usize,
    pub moved_matches: usize,
    pub moved_tables: usize,
    pub shared_inline: usize,
    pub reused_projections: usize,
    pub reused_paints: usize,
    pub computed: usize,
    pub variant_us: u128,
    pub cascades: usize,
    pub memo_hits: usize,
    pub patched_variants: usize,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    declaration_trace: Vec<serde_json::Value>,
    pub misses: BTreeMap<&'static str, usize>,
    pub converged: usize,
    pub budget_exceeded: bool,
    pub css_warnings: bool,
}

#[derive(PartialEq)]
struct Environment {
    features: RendererFeatures,
    widths: Vec<f32>,
    axes: [Vec<f32>; 3],
    switches: Vec<String>,
    orientation: bool,
    motion: bool,
    system: bool,
}

// The serialized CSS contract omits source, rank and diagnostic fields.
// Compare the effective rules after expansion and relation binding instead.
fn same_rule(a: &StyleRule, b: &StyleRule) -> bool {
    compare_rule(a, b, false, None)
}

// Selector analysis can survive a value-only edit. Computed style and paint
// still use the strict comparison, including declaration source positions.
fn compare_rule(a: &StyleRule, b: &StyleRule, analysis: bool, replacement: Option<usize>) -> bool {
    let StyleRule {
        font_face,
        starting,
        css_scope,
        scope_boundary,
        local_prefix,
        layer,
        layer_rank,
        default_rule,
        css_warnings,
        declaration_base,
        component_source,
        scope,
        origin,
        media,
        media_upper,
        reduced_motion,
        prefers_dark,
        landscape,
        viewport_ranges,
        byte,
        class,
        values,
    } = a;
    *font_face == b.font_face
        && *starting == b.starting
        && *css_scope == b.css_scope
        && *scope_boundary == b.scope_boundary
        && *local_prefix == b.local_prefix
        && *layer == b.layer
        && *layer_rank == b.layer_rank
        && *default_rule == b.default_rule
        && css_warnings.is_some() == b.css_warnings.is_some()
        && *component_source == b.component_source
        && *scope == b.scope
        && *origin == b.origin
        && *media == b.media
        && *media_upper == b.media_upper
        && *reduced_motion == b.reduced_motion
        && *prefers_dark == b.prefers_dark
        && *landscape == b.landscape
        && *viewport_ranges == b.viewport_ranges
        && (analysis || *byte == b.byte)
        && *class == b.class
        && values.len() == b.values.len()
        && values
            .iter()
            .zip(&b.values)
            .enumerate()
            .all(|(index, (x, y))| {
                let ruvue_css::Declaration {
                    registration,
                    keyframes,
                    important,
                    name,
                    domain,
                    value,
                    byte,
                    source,
                } = x;
                (analysis
                    || byte.checked_sub(*declaration_base).is_some_and(|offset| {
                        Some(offset) == y.byte.checked_sub(b.declaration_base)
                    }))
                    && *registration == y.registration
                    && *keyframes == y.keyframes
                    && *important == y.important
                    && *name == y.name
                    && *domain == y.domain
                    && (replacement == Some(index)
                        || (*value == y.value && *source == y.source)
                        || (analysis && *source != y.source && value_only(name, source, &y.source)))
            })
}

// Inline runs have independent selector trees. Include skipped compiler fields
// explicitly and delimit subtrees by arity. Sharing also requires the complete
// parent, rule and variant inputs checked in Pass::find.
pub(super) fn inline_key(node: &UiNode, out: &mut Vec<u8>) {
    node_key(node, out, false).expect("inline inputs");
    inline_children_key(node, out);
}

fn node_key(
    node: &UiNode,
    out: &mut impl std::io::Write,
    matching: bool,
) -> serde_json::Result<()> {
    let UiNode {
        scopes,
        component_sites,
        source_tag,
        imported,
        inline_children,
        flow,
        tag,
        byte: _,
        attributes,
        children,
        content,
        conditional,
        root,
        raw_text,
        origin,
    } = node;
    serde_json::to_writer(
        &mut *out,
        &(
            scopes,
            component_sites,
            source_tag,
            imported,
            flow,
            tag,
            attributes
                .iter()
                .map(|a| (&a.name, &a.role, &a.value, &a.spelling))
                .collect::<Vec<_>>(),
            // Selectors observe text presence, not its spelling. The cascade
            // and inline keys still carry the original text.
            content.as_ref().map(|c| match c {
                Content::Literal(v) if matching => {
                    (None, Some((v.is_empty(), v.trim().is_empty())))
                }
                _ => (Some(c), None),
            }),
            conditional,
            root,
            raw_text.as_deref().map(|v| {
                if matching && !matches!(source_tag.as_str(), "$before" | "$after") {
                    if v.is_empty() { "" } else { "*" }
                } else {
                    v
                }
            }),
            origin.as_ref().map(|p| p.as_os_str().as_encoded_bytes()),
            children.len(),
            inline_children.len(),
        ),
    )
}
fn inline_children_key(node: &UiNode, out: &mut Vec<u8>) {
    for child in node.inline_children.iter().chain(&node.children) {
        // Like run_paints, only span children have a cascade of their own.
        // Literal and interpolation content is rebuilt by the binding pass.
        if child.tag == "span" {
            inline_key(child, out);
        } else {
            serde_json::to_writer(
                &mut *out,
                &(
                    &child.tag,
                    &child.source_tag,
                    &child.scopes,
                    child
                        .attributes
                        .iter()
                        .map(|a| (&a.name, &a.role, &a.value, &a.spelling))
                        .collect::<Vec<_>>(),
                ),
            )
            .expect("inline leaf");
        }
    }
}

#[derive(Clone, PartialEq)]
pub(super) struct Tables {
    pub styles: Arc<[crate::style::Style]>,
    pub live: Arc<[crate::style::Style]>,
    pub lookup: Arc<Lookup>,
    pub inherited: Vec<usize>,
}

// A watch-only substitution is valid when a single literal changes, cascade
// ordering is identical, and the old computed token identifies its winner.
// Do not let two previously distinct states coalesce or split.
fn literal_minimum(
    row: &Row,
    previous: &[StyleRule],
    rules: &[usize],
    current: &[&StyleRule],
    same: &[bool],
) -> Option<Tables> {
    if rules.len() != current.len() {
        return None;
    }
    let mut edits = rules
        .iter()
        .zip(current)
        .filter(|(i, _)| same.get(**i) != Some(&true));
    let (&index, &rule) = edits.next()?;
    if edits.next().is_some() {
        return None;
    }
    let old = previous.get(index)?;
    let pos = rule
        .values
        .iter()
        .zip(&old.values)
        .position(|(a, b)| a.source != b.source)?;
    let a = &old.values[pos];
    let b = &rule.values[pos];
    if !matches!(a.name.as_str(), "min-width" | "min-height") || a.name != b.name {
        return None;
    }
    if !compare_rule(rule, old, false, Some(pos)) {
        return None;
    }
    let pixels = |raw: &str| {
        let n = raw.strip_suffix("px")?.parse::<u16>().ok()?;
        (n <= 4096 && raw == format!("{n}px")).then_some(n)
    };
    let before = pixels(&a.source)?;
    let after = pixels(&b.source)?;
    for r in current {
        if r.starting || r.css_scope.is_some() {
            return None;
        }
        for d in &r.values {
            if d.keyframes.is_some()
                || d.name.starts_with("animation")
                || matches!(
                    d.name.as_str(),
                    "min-block-size" | "min-inline-size" | "all"
                )
            {
                return None;
            }
            if d.name == a.name && !std::ptr::eq(d, b) {
                let value = pixels(&d.source)?;
                if value == before || value == after {
                    return None;
                }
            }
        }
    }
    let mut tables = row.tables.clone();
    for list in [&mut tables.live, &mut tables.styles] {
        for style in Arc::make_mut(list) {
            style.update_minimum(&a.name, &a.source, &b.source)?;
        }
    }
    Some(tables)
}

// A successful literal_minimum patch changes only a fixed layout value
// and its non-serialized computed length. Preserve canonical wire ordering.
fn patch_paints(
    rows: &[Arc<str>],
    old: &[crate::style::Style],
    new: &[crate::style::Style],
) -> Option<Arc<[Arc<str>]>> {
    if rows.len() != new.len() || old.len() != new.len() {
        return None;
    }
    let mut result = Vec::with_capacity(rows.len());
    for ((a, b), row) in old.iter().zip(new).zip(rows) {
        let mut updated = None;
        for k in ["min_size.width", "min_size.height"] {
            if a.layout.get(k) == b.layout.get(k) {
                continue;
            }
            let before = a.layout.get(k)?;
            let after = b.layout.get(k)?;
            let from = format!(r#""{k}":"{before}""#);
            let to = format!(r#""{k}":"{after}""#);
            let (left, right) = row.split_once(&from)?;
            if right.contains(&from) || updated.is_some() {
                return None;
            }
            updated = Some(Arc::<str>::from(format!("{left}{to}{right}")));
        }
        result.push(updated.unwrap_or_else(|| row.clone()));
    }
    Some(result.into())
}

struct Row {
    inputs: Vec<u8>,
    rules: Vec<usize>,
    tables: Tables,
    encoded: Option<Arc<[Arc<str>]>>,
}

impl WatchRevision {
    #[cfg(test)]
    pub(super) fn assert_canonical_paints(&self, paints: &[Arc<str>]) {
        for row in self.rows.values().filter_map(|r| r.encoded.as_deref()) {
            for bytes in row {
                assert!(
                    paints.iter().any(|current| Arc::ptr_eq(current, bytes)),
                    "stale duplicate paint"
                );
            }
        }
    }

    pub(super) fn encoded(&self, id: usize) -> Option<Arc<[Arc<str>]>> {
        self.rows.get(&id)?.encoded.clone()
    }
    pub(super) fn take_encoded(&mut self, node: &StaticNode) -> Option<Arc<[Arc<str>]>> {
        let row = self.rows.get_mut(&node.id)?;
        let encoded = row.encoded.take();
        // The post-pass can detach live_styles to resolve an inline line.
        if !Arc::ptr_eq(&row.tables.live, &node.live_styles) {
            return None;
        }
        encoded
    }
    pub(super) fn finish_frame(&mut self) {
        if self.timings.css_warnings {
            self.rows.clear();
        }
    }

    pub(super) fn remember(
        &mut self,
        node: &StaticNode,
        old: Option<Arc<[Arc<str>]>>,
        slots: &[usize],
        paints: &[Arc<str>],
    ) {
        if let Some(row) = self.rows.get_mut(&node.id)
            && Arc::ptr_eq(&row.tables.live, &node.live_styles)
        {
            // Every retained reference must point into this revision's
            // canonical dictionary, even when two owners converged.
            row.encoded = old
                .filter(|rows| {
                    rows.len() == slots.len()
                        && rows
                            .iter()
                            .zip(slots)
                            .all(|(a, &i)| Arc::ptr_eq(a, &paints[i]))
                })
                .or_else(|| Some(slots.iter().map(|&i| paints[i].clone()).collect()));
        }
    }
}

pub(super) struct Pass<'a> {
    pub(super) leaves: BTreeMap<(usize, usize, Option<usize>), BTreeMap<String, usize>>,
    pub previous: &'a WatchRevision,
    pub next: WatchRevision,
    analysis_bytes: usize,
    identical_tree: bool,
    moved: Option<BTreeMap<&'a [u8], usize>>,
    inline: BTreeMap<u64, usize>,
    tokens: Option<crate::style::TokenPlan>,
    reuse_analysis: bool,
    same: Vec<bool>,
    shifted: BTreeSet<usize>,
    minimum_rules: BTreeSet<usize>,
    patched: BTreeSet<usize>,
    layout_only: BTreeSet<usize>,
    stable: BTreeSet<usize>,
    pub(super) remaining: usize,
}

impl<'a> Pass<'a> {
    pub fn new(previous: &'a WatchRevision) -> Self {
        Self {
            leaves: Default::default(),
            previous,
            next: WatchRevision {
                structure: previous.structure.clone(),
                ..Default::default()
            },
            analysis_bytes: 0,
            identical_tree: false,
            moved: None,
            inline: BTreeMap::new(),
            tokens: None,
            reuse_analysis: false,
            same: vec![],
            shifted: BTreeSet::new(),
            minimum_rules: BTreeSet::new(),
            patched: BTreeSet::new(),
            layout_only: BTreeSet::new(),
            stable: BTreeSet::new(),
            remaining: 8 * 1024 * 1024,
        }
    }
    // Diagnostic only. Rule and declaration indices belong to this revision.
    fn trace_rules(&mut self, rules: &[StyleRule]) {
        for (index, rule) in rules.iter().enumerate() {
            if self.same.get(index) == Some(&true) {
                continue;
            }
            let old = self.previous.rules.get(index);
            for (slot, d) in rule.values.iter().enumerate() {
                let mut reads = Vec::new();
                let known = crate::style::token_reads(&d.source, &mut reads);
                let write = d.name.starts_with("--");
                let spec = ruvue_css::properties::inline_property(&d.name);
                let scalar = spec.and_then(|p| p.scalar(&d.source));
                let reason = if old.is_none() {
                    "new-rule"
                } else if write {
                    "variable-write"
                } else if !known || !reads.is_empty() {
                    "dependency"
                } else if old.is_some_and(|r| same_dependencies(rule, r)) {
                    "value-only"
                } else {
                    "rule-change"
                };
                self.next.timings.declaration_trace.push(serde_json::json!({
                    "rule":index,"slot":slot,"selector":rule.class,"scope":rule.css_scope,
                    "name":d.name,"reads":known.then_some(reads),"write":write.then_some(&d.name),
                    "unit":scalar.map(|_|if d.source.ends_with("px"){"px"}else if d.source.ends_with('%'){"%"}else{"number"}),
                    "impact":spec.map(|p|format!("{:?}",p.impact)), "reason":reason
                }));
            }
        }
    }
    pub fn begin(&mut self, ui: &StaticUi, rules: &[StyleRule], system: bool) {
        self.next.environment = Some(Environment {
            features: ui.features,
            widths: ui.breakpoints.clone(),
            axes: ui.extra_axes.clone(),
            switches: ui.switches.clone(),
            orientation: ui.orientation_media,
            motion: ui.motion_media,
            system,
        });
        if self.previous.environment == self.next.environment {
            self.shifted = rules
                .iter()
                .zip(&self.previous.rules)
                .enumerate()
                .filter_map(|(i, (a, b))| (a.declaration_base != b.declaration_base).then_some(i))
                .collect();
            self.same = rules
                .iter()
                .zip(&self.previous.rules)
                .map(|(a, b)| same_rule(a, b))
                .collect();
        }
        if std::env::var_os("RUVUE_TRACE_DECLARATIONS").is_some() {
            self.trace_rules(rules);
        }
    }

    // Bound retained per-owner metadata even for thousands of universal
    // selectors. Never publish an incomplete dependency list.
    pub fn enabled(&self) -> bool {
        !self.next.timings.budget_exceeded
    }
    fn disable(&mut self) {
        self.next.timings.budget_exceeded = true;
        self.next.analysis.clear();
        self.next.analysis_key = Default::default();
        self.next.subtrees = Default::default();
        self.next.rows.clear();
        self.stable.clear();
        self.layout_only.clear();
    }
    pub fn select(&mut self, ids: &mut Vec<usize>, i: usize) {
        if self.enabled() {
            if ids.len() >= self.remaining / size_of::<usize>() {
                self.disable();
            } else {
                ids.push(i);
            }
        }
    }
    pub fn find(
        &mut self,
        id: usize,
        parent: Option<usize>,
        (ignores_geometry, ignores_minimum, inline): (bool, bool, bool),
        inputs: &[u8],
        rules: &[usize],
        literal_rules: Option<&[&StyleRule]>,
    ) -> Option<(Tables, bool)> {
        // Equal cascade inputs can share immutable tables, never runtime identity.
        // Check the full bytes after hashing. Record as a candidate, not a hit:
        // stability and encoded paints are positional and still need proof.
        if self.enabled() && !inputs.is_empty() && inline {
            use std::hash::Hasher;
            let mut hash = std::hash::DefaultHasher::new();
            hash.write(inputs);
            let source = *self.inline.entry(hash.finish()).or_insert(id);
            if let Some(row) = self.next.rows.get(&source)
                && row.inputs == inputs
                && row.rules == rules
            {
                self.next.timings.shared_inline += 1;
                return Some((row.tables.clone(), false));
            }
        }
        let miss = match self.previous.rows.get(&id) {
            _ if !self.enabled() => "budget",
            _ if inputs.is_empty() => "uncached",
            None => "new",
            _ if self.previous.environment != self.next.environment => "environment",
            Some(row) if row.inputs != inputs => "inputs",
            Some(row) if row.rules != rules => "selectors",
            // URL resolution and flex diagnostics use absolute source locations.
            Some(row)
                if !self.shifted.is_empty()
                    && rules.iter().any(|i| self.shifted.contains(i))
                    && row
                        .tables
                        .live
                        .iter()
                        .chain(row.tables.styles.iter())
                        .any(|s| {
                            s.relative_background.is_some()
                                || s.background_url_byte != 0
                                || s.flex_declarations().next().is_some()
                        }) =>
            {
                "source"
            }
            _ if parent.is_some_and(|p| {
                !(self.stable.contains(&p)
                    || ignores_geometry && self.layout_only.contains(&p)
                    || ignores_minimum && self.patched.contains(&p))
            }) =>
            {
                "parent"
            }
            Some(row) if !rules.iter().all(|&i| self.same.get(i) == Some(&true)) => {
                if let Some(current) = literal_rules
                    && let Some(tables) =
                        literal_minimum(row, &self.previous.rules, rules, current, &self.same)
                {
                    self.patched.insert(id);
                    self.next.timings.patched_variants += tables.live.len();
                    return Some((tables, false));
                }
                "rules"
            }
            Some(row) => return Some((row.tables.clone(), true)),
        };
        if matches!(miss, "new" | "inputs")
            && !inputs.is_empty()
            && self.enabled()
            && self.reuse_analysis
            && self.shifted.is_empty()
            && parent.is_none_or(|p| self.stable.contains(&p))
            && rules.iter().all(|&i| self.same[i])
            && let Some(source) = self.previous_index(id)
            && let Some(row) = self.previous.rows.get(&source)
            && row.inputs == inputs
            && row.rules == rules
        {
            self.next.timings.moved_tables += 1;
            return Some((row.tables.clone(), false));
        }
        *self.next.timings.misses.entry(miss).or_default() += 1;
        None
    }
    pub fn record(
        &mut self,
        id: usize,
        inputs: Vec<u8>,
        rules: Vec<usize>,
        tables: Tables,
        hit: bool,
    ) {
        if hit {
            self.next.timings.reused += 1;
        } else {
            self.next.timings.computed += 1;
        }
        // The viewport reads body paint. Always recalculate it, then compare
        // its complete output before authorising reuse of any descendant.
        let viewport = id == 0 && inputs.is_empty();
        if (inputs.is_empty() && !viewport) || !self.enabled() {
            return;
        }
        // Include the worst-case array of encoded variant references. The
        // payloads themselves are shared with the size-limited wire pool.
        let cost = inputs.capacity()
            + rules.capacity() * size_of::<usize>()
            + size_of::<Row>()
            + 2 * size_of::<usize>()
            + tables.inherited.len() * size_of::<usize>()
            + tables.live.len() * size_of::<Arc<str>>();
        let Some(left) = self.remaining.checked_sub(cost) else {
            self.disable();
            return;
        };
        self.remaining = left;
        // Cascade rows have priority over optional analysis metadata.
        if self.analysis_bytes > left {
            self.next.analysis.clear();
            self.next.analysis_key = Default::default();
            self.next.subtrees = Default::default();
            self.analysis_bytes = 0;
        }
        // Descendants read both static states and live variants. Group flags
        // are derived from lookup and the (separately checked) environment.
        let converged = !hit
            && self.previous.rows.get(&id).is_some_and(|old| {
                old.tables.lookup == tables.lookup
                    && old.tables.styles == tables.styles
                    && old.tables.live == tables.live
            });
        if converged {
            self.next.timings.converged += 1;
        }
        if hit || converged {
            self.stable.insert(id);
        } else if self.patched.contains(&id) {
            // The substitution writes only layout minima and computed lengths.
            self.layout_only.insert(id);
        } else if let Some(old) = self.previous.rows.get(&id)
            && old.tables.lookup == tables.lookup
            && old.tables.styles.len() == tables.styles.len()
            && old.tables.live.len() == tables.live.len()
            && old
                .tables
                .styles
                .iter()
                .chain(old.tables.live.iter())
                .zip(tables.styles.iter().chain(tables.live.iter()))
                .all(|(a, b)| a.same_except_geometry(b))
        {
            self.layout_only.insert(id);
        }
        let patched_paints = if self.patched.contains(&id) {
            let old = &self.previous.rows[&id];
            old.encoded
                .as_ref()
                .and_then(|rows| patch_paints(rows, &old.tables.live, &tables.live))
        } else {
            None
        };
        self.next.rows.insert(
            id,
            Row {
                inputs,
                rules,
                tables,
                encoded: if hit {
                    self.previous.rows.get(&id).and_then(|r| r.encoded.clone())
                } else {
                    patched_paints
                },
            },
        );
    }
    pub fn finish(&mut self, rules: Vec<StyleRule>) {
        self.next.timings.css_warnings = ruvue_compiler::css_diagnostics::has_warnings();
        if !self.enabled() || self.next.timings.css_warnings {
            self.next.analysis.clear();
            self.next.analysis_key = Default::default();
            self.next.subtrees = Default::default();
            // Keep immutable rows for sharing within this frame only.
            // Invalidate the environment immediately and release at finish_frame.
            if !self.enabled() {
                self.next.rows.clear();
            }
            self.next.environment = None;
        } else {
            self.next.rules = rules;
        }
    }
}

// Matching and token reachability precede the per-owner cascade cache.
// Keep only indices into the current rules, never borrowed declaration data.
pub(super) struct Analysis {
    pub selected: Vec<usize>,
    pub unreachable: Vec<usize>,
    pub mask: usize,
    pub reads: Option<Vec<String>>,
    pub parent: Option<usize>,
    pub projection: crate::style::ParentInputs,
}

// Literal edits cannot introduce inheritance or token reads. Keep the full
// rule comparison for every other field, including selector order and scope.
fn value_only(name: &str, old: &str, new: &str) -> bool {
    if name.starts_with("--") {
        return false;
    }
    // Only the first component changes. The exact remaining token stream
    // preserves shorthand arity, references and fallback precedence.
    if matches!(name, "padding" | "margin" | "gap")
        && let (Some((x, tail)), Some((y, other))) = (old.split_once(' '), new.split_once(' '))
        && tail == other
        && tail.starts_with("var(")
        && tail.ends_with(')')
        && let Some(property) = ruvue_css::properties::inline_property(name)
        && [x, y]
            .iter()
            .all(|n| n.ends_with("px") && property.scalar(n).is_some())
    {
        let mut reads = Vec::new();
        return crate::style::token_reads(tail, &mut reads) && !reads.is_empty();
    }
    let literal = |s: &str| {
        s.strip_suffix("px")
            .is_some_and(|n| n.parse::<u16>().is_ok())
            || s.strip_prefix('#').is_some_and(|v| {
                matches!(v.len(), 3 | 4 | 6 | 8) && v.bytes().all(|c| c.is_ascii_hexdigit())
            })
    };
    if literal(old) && literal(new) {
        return true;
    }
    // Keep selectors reusable only for self-contained scalars of the same unit.
    // Variables, fallback expressions, percentages and relative units stay conservative.
    let Some(prop) = ruvue_css::properties::inline_property(name) else {
        return false;
    };
    let scalar = |s: &str| !s.ends_with('%') && prop.scalar(s).is_some();
    scalar(old) && scalar(new) && old.ends_with("px") == new.ends_with("px")
}

pub(super) fn same_dependencies(a: &StyleRule, b: &StyleRule) -> bool {
    compare_rule(a, b, true, None)
}
impl<'a> Pass<'a> {
    pub fn index_tree(
        &mut self,
        root: &UiNode,
        relations: &[relations::Query],
        rules: &[StyleRule],
        possible: &BTreeSet<&str>,
    ) {
        struct Key(Vec<u8>, usize);
        impl std::io::Write for Key {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                if bytes.len() > self.1 - self.0.len() {
                    return Err(std::io::ErrorKind::WriteZero.into());
                }
                self.0.extend_from_slice(bytes);
                Ok(bytes.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        fn visit(
            n: &UiNode,
            key: &mut Key,
            rows: &mut Vec<std::ops::Range<usize>>,
            mounted: bool,
        ) -> serde_json::Result<()> {
            let id = rows.len();
            if mounted {
                rows.push(key.0.len()..0)
            }
            node_key(n, key, true)?;
            for c in &n.inline_children {
                visit(c, key, rows, false)?;
            }
            for c in &n.children {
                visit(c, key, rows, mounted && c.content.is_none())?;
            }
            if mounted {
                rows[id].end = key.0.len();
            }
            Ok(())
        }
        let (key, rows) = if self.next.timings.reused_frontend && !self.previous.subtrees.is_empty()
        {
            self.next.timings.reused_tree_index = true;
            (
                self.previous.analysis_key.clone(),
                self.previous.subtrees.clone(),
            )
        } else {
            let mut key = Key(Vec::new(), self.remaining);
            let mut rows = Vec::new();
            if serde_json::to_writer(&mut key, &(relations, possible))
                .and_then(|_| visit(root, &mut key, &mut rows, true))
                .is_err()
            {
                return;
            }
            (Arc::new(key.0), Arc::new(rows))
        };
        let cost = key.capacity() + rows.capacity() * size_of::<std::ops::Range<usize>>();
        if cost > self.remaining {
            return;
        };
        self.analysis_bytes = cost;
        // Relation bindings and possible classes are global matching inputs.
        // Compare the local subtree separately, so a sibling edit need not
        // invalidate an otherwise identical row.
        self.reuse_analysis = self
            .previous
            .subtrees
            .first()
            .is_some_and(|r| self.previous.analysis_key[..r.start] == key[..rows[0].start])
            && self.previous.rules.len() == rules.len()
            && self.previous.environment == self.next.environment
            && rules
                .iter()
                .zip(&self.previous.rules)
                .enumerate()
                .all(|(i, (a, b))| self.same[i] || same_dependencies(a, b));
        self.identical_tree = self.reuse_analysis && self.previous.analysis_key == key;
        if self.reuse_analysis {
            for (i, (new, old)) in rules.iter().zip(&self.previous.rules).enumerate() {
                if !self.same[i]
                    && new.values.iter().zip(&old.values).all(|(a, b)| {
                        a.source == b.source
                            || matches!(a.name.as_str(), "min-width" | "min-height")
                                && a.source.ends_with("px")
                                && b.source.ends_with("px")
                    })
                {
                    self.minimum_rules.insert(i);
                }
            }
        }
        self.next.subtrees = rows;
        self.next.analysis_key = key;
    }

    pub fn reads(&mut self, node: &UiNode, rules: &[StyleRule]) -> Option<Vec<String>> {
        self.tokens
            .get_or_insert_with(|| crate::style::TokenPlan::new(rules))
            .reads(node)
    }

    fn previous_index(&mut self, id: usize) -> Option<usize> {
        let new = self.next.subtrees.get(id)?;
        let key = &self.next.analysis_key[new.clone()];
        if self.identical_tree
            || self
                .previous
                .subtrees
                .get(id)
                .is_some_and(|r| self.previous.analysis_key[r.clone()] == *key)
        {
            return Some(id);
        }
        // Borrow slices from the existing revision. Lookup never promotes a
        // DOM identity and never moves a prior row into the new revision.
        let previous = self.previous;
        self.moved
            .get_or_insert_with(|| {
                previous
                    .analysis
                    .keys()
                    .map(|&i| (&previous.analysis_key[previous.subtrees[i].clone()], i))
                    .collect()
            })
            .get(key)
            .copied()
    }

    pub fn analysis(&mut self, id: usize) -> Option<&'a Analysis> {
        if !self.reuse_analysis || !self.enabled() {
            return None;
        }
        let source = self.previous_index(id)?;
        let row = self.previous.analysis.get(&source)?;
        self.next.timings.moved_matches += usize::from(source != id);
        self.next.timings.reused_matches += 1;
        Some(row)
    }

    pub fn project(
        &mut self,
        row: &Analysis,
        parent: Option<usize>,
    ) -> Option<crate::style::ParentInputs> {
        // The projection reads full parent geometry only for explicit layout
        // inheritance. Local literal minima do not affect parent_fields.
        if row.parent != parent
            || parent.is_some_and(|p| {
                !(self.stable.contains(&p)
                    || row.projection.ignores_geometry && self.layout_only.contains(&p)
                    || row.projection.ignores_minimum && self.patched.contains(&p))
            })
            || row
                .selected
                .iter()
                .any(|&i| !self.same[i] && !self.minimum_rules.contains(&i))
        {
            return None;
        }
        self.next.timings.reused_projections += 1;
        Some(row.projection.clone())
    }

    pub fn retain_analysis(&mut self, id: usize, row: Analysis) {
        if !self.enabled() || self.next.analysis_key.is_empty() {
            return;
        }
        let p = &row.projection;
        let cost = size_of::<Analysis>()
            + 128
            + (row.selected.capacity()
                + row.unreachable.capacity()
                + p.ids.capacity()
                + p.values.capacity())
                * size_of::<usize>()
            + row
                .reads
                .iter()
                .flatten()
                .map(|s| size_of::<String>() + s.capacity())
                .sum::<usize>()
            + p.paths
                .iter()
                .flatten()
                .map(|s| 320 + s.capacity())
                .sum::<usize>();
        if cost <= self.remaining.saturating_sub(self.analysis_bytes) {
            self.analysis_bytes += cost;
            self.next.analysis.insert(id, row);
        }
    }
}
