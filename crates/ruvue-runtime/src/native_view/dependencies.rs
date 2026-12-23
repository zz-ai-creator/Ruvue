//! Derived from the loaded view only. No dependency on a template in generated Rust.
use super::*;

#[derive(Default)]
pub(super) struct Reads {
    fields: BTreeSet<(usize, usize)>,
    mounts: BTreeSet<usize>,
    locals: BTreeSet<usize>,
}
impl Reads {
    fn expr(&mut self, site: usize, expression: &Expr) {
        expression.visit_inputs(
            &mut |index| {
                self.fields.insert((site, index));
            },
            &mut |index| {
                self.locals.insert(index);
            },
        );
    }
    pub(super) fn same_inputs(&self, a: &[Scalar], b: &[Scalar]) -> bool {
        self.locals
            .iter()
            .all(|&i| a.get(i).is_some_and(|v| Some(v) == b.get(i)))
    }
    fn slot(&mut self, plan: &Plan, slot: &Slot) {
        if let Some(child) = slot.mount {
            let binding = &plan.sites[child];
            self.mounts.insert(child);
            self.fields
                .extend(binding.context.iter().filter_map(|source| match *source {
                    ruvue_view::ContextSource::SlotProp {
                        site: host,
                        field: index,
                        ..
                    }
                    | ruvue_view::ContextSource::Provider(host, index) => Some((host, index)),
                    ruvue_view::ContextSource::Absent(_) => None,
                }));
            for input in &binding.props {
                self.expr(binding.parent, input);
            }
        } else {
            self.expr(slot.site, &slot.expr);
        }
    }
    // Multiple rows may instantiate the same site. Only the row containing
    // the dirty instance (or one of its lexical ancestors) must reevaluate.
    pub(super) fn in_row(&self, dirty: &Changes, plan: &Plan, row: &Row) -> bool {
        let local = |site: usize| {
            let spec = &plan.sites[site];
            row.key(spec.depth).map_or(true, |key| {
                dirty
                    .instances
                    .contains(&(spec.identity.clone(), key.to_owned()))
            })
        };
        self.fields
            .iter()
            .any(|&(s, f)| dirty.changed(s, f) && local(s))
            || self
                .mounts
                .iter()
                .any(|&s| dirty.sites.contains(&s) && local(s))
    }
    pub(super) fn affected(&self, dirty: &Changes) -> bool {
        self.fields.iter().any(|&(s, f)| dirty.changed(s, f))
            || self.mounts.iter().any(|s| dirty.sites.contains(s))
    }
}

#[derive(Default)]
pub(super) struct Dependency {
    pub source: Reads,
    pub columns: Reads,
}
pub(super) fn dependencies(plan: &Plan) -> Vec<Dependency> {
    plan.slots
        .iter()
        .map(|slot| {
            let mut deps = Dependency::default();
            if let Some(each) = &slot.each {
                match &each.source {
                    ListSource::Field(i) => {
                        deps.source.fields.insert((slot.site, *i));
                    }
                    ListSource::Range(expr) => deps.source.expr(slot.site, expr),
                    // The parent projection covers its entire local scope, including outer columns.
                    ListSource::Column { .. } => {}
                }
                for column in &each.columns {
                    deps.columns.slot(plan, column);
                }
            } else {
                deps.source.slot(plan, slot);
            }
            deps
        })
        .collect()
}

#[derive(Default)]
pub(super) struct Changes {
    pub sites: BTreeSet<usize>,
    pub instances: BTreeSet<Key>,
    pub all_fields: BTreeSet<usize>,
    pub fields: BTreeSet<(usize, usize)>,
    pub lists: BTreeSet<usize>,
}
impl Changes {
    fn changed(&self, site: usize, field: usize) -> bool {
        self.all_fields.contains(&site) || self.fields.contains(&(site, field))
    }
    pub fn mark(&mut self, site: usize, key: Key, field: Option<usize>) {
        self.sites.insert(site);
        self.instances.insert(key);
        if let Some(i) = field {
            self.fields.insert((site, i));
        } else {
            self.all_fields.insert(site);
        }
    }
}
