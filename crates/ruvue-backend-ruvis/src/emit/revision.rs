//! One accepted watch revision. Store pre-line-layout tables only, never DOM or VM state.
use super::*;
use ruvue_css::StyleRule;
use std::collections::BTreeSet;

#[derive(Default)]
pub struct WatchRevision {
    rules: Vec<StyleRule>,
    environment: Option<Environment>,
    rows: BTreeMap<usize, Row>,
    pub timings: WatchTimings,
    pub(super) structure: Arc<live::delta::Structure>,
}

#[derive(Default, Debug, Serialize)]
pub struct WatchTimings {
    pub frontend_us: u128,
    pub styles_us: u128,
    pub finish_us: u128,
    pub reused: usize,
    pub reused_paints: usize,
    pub computed: usize,
    pub misses: BTreeMap<&'static str, usize>,
    pub converged: usize,
    pub budget_exceeded: bool,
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
        && *byte == b.byte
        && *class == b.class
        && values.len() == b.values.len()
        && values.iter().zip(&b.values).all(|(x, y)| {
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
            byte.checked_sub(*declaration_base)
                .is_some_and(|offset| Some(offset) == y.byte.checked_sub(b.declaration_base))
                && *registration == y.registration
                && *keyframes == y.keyframes
                && *important == y.important
                && *name == y.name
                && *domain == y.domain
                && *value == y.value
                && *source == y.source
        })
}

// Inline runs have independent selector trees. Include skipped compiler fields
// explicitly and delimit subtrees by arity. Never use this key for sibling sharing.
pub(super) fn inline_key(node: &UiNode, out: &mut Vec<u8>) {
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
            content,
            conditional,
            root,
            raw_text,
            origin.as_ref().map(|p| p.as_os_str().as_encoded_bytes()),
            children.len(),
            inline_children.len(),
        ),
    )
    .expect("inline inputs");
    for child in inline_children.iter().chain(children) {
        inline_key(child, out);
    }
}

#[derive(Clone)]
pub(super) struct Tables {
    pub styles: Arc<[crate::style::Style]>,
    pub live: Arc<[crate::style::Style]>,
    pub lookup: Arc<Lookup>,
    pub inherited: Vec<usize>,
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

    pub(super) fn take_encoded(&mut self, node: &StaticNode) -> Option<Arc<[Arc<str>]>> {
        let row = self.rows.get_mut(&node.id)?;
        let encoded = row.encoded.take();
        // The post-pass can detach live_styles to resolve an inline line.
        if !Arc::ptr_eq(&row.tables.live, &node.live_styles) {
            return None;
        }
        encoded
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
    pub previous: &'a WatchRevision,
    pub next: WatchRevision,
    same: Vec<bool>,
    shifted: BTreeSet<usize>,
    layout_only: BTreeSet<usize>,
    stable: BTreeSet<usize>,
    pub(super) remaining: usize,
}

impl<'a> Pass<'a> {
    pub fn new(previous: &'a WatchRevision) -> Self {
        Self {
            previous,
            next: WatchRevision {
                structure: previous.structure.clone(),
                ..Default::default()
            },
            same: vec![],
            shifted: BTreeSet::new(),
            layout_only: BTreeSet::new(),
            stable: BTreeSet::new(),
            remaining: 8 * 1024 * 1024,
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
    }

    // Bound retained per-owner metadata even for thousands of universal
    // selectors. Never publish an incomplete dependency list.
    pub fn enabled(&self) -> bool {
        !self.next.timings.budget_exceeded
    }
    fn disable(&mut self) {
        self.next.timings.budget_exceeded = true;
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
        ignores_geometry: bool,
        inputs: &[u8],
        rules: &[usize],
    ) -> Option<Tables> {
        let miss = match self.previous.rows.get(&id) {
            _ if !self.enabled() => "budget",
            _ if inputs.is_empty() => "uncached",
            None => "new",
            _ if self.previous.environment != self.next.environment => "environment",
            Some(row) if row.inputs != inputs => "inputs",
            Some(row) if row.rules != rules => "selectors",
            _ if !rules.iter().all(|&i| self.same.get(i) == Some(&true)) => "rules",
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
                !(self.stable.contains(&p) || ignores_geometry && self.layout_only.contains(&p))
            }) =>
            {
                "parent"
            }
            Some(row) => return Some(row.tables.clone()),
        };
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
        if inputs.is_empty() || !self.enabled() {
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
        self.next.rows.insert(
            id,
            Row {
                inputs,
                rules,
                tables,
                encoded: if hit {
                    self.previous.rows.get(&id).and_then(|r| r.encoded.clone())
                } else {
                    None
                },
            },
        );
    }
    pub fn finish(&mut self, rules: Vec<StyleRule>) {
        if !self.enabled() || ruvue_compiler::css_diagnostics::has_warnings() {
            self.next.rows.clear();
            self.next.environment = None;
        } else {
            self.next.rules = rules;
        }
    }
}
