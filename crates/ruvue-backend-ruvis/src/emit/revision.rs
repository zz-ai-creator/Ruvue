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
        && *declaration_base == b.declaration_base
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
        && *values == b.values
}

#[derive(Clone, PartialEq)]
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
        &self,
        id: usize,
        parent: Option<usize>,
        inputs: &[u8],
        rules: &[usize],
    ) -> Option<Tables> {
        if !self.enabled() {
            return None;
        }
        let row = self.previous.rows.get(&id)?;
        (self.previous.environment == self.next.environment
            && parent.is_none_or(|p| self.stable.contains(&p))
            && !inputs.is_empty()
            && row.inputs == inputs
            && row.rules == rules
            && rules.iter().all(|&i| self.same.get(i) == Some(&true)))
        .then(|| row.tables.clone())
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
        if hit
            || (viewport
                && self
                    .previous
                    .rows
                    .get(&id)
                    .is_some_and(|row| row.tables == tables))
        {
            self.stable.insert(id);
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
