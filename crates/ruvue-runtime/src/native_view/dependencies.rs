//! Derived from the loaded view only. No dependency on a template in generated Rust.
use super::*;

// Most bindings read one field, often through a text or boolean expression.
// Record the visitor's first distinct field inline without changing which
// expressions are traversed or how reads from multiple columns are merged.
#[derive(Default)]
enum Fields {
    #[default]
    Empty,
    One(usize, usize),
    Many(BTreeSet<(usize, usize)>),
}
impl Fields {
    fn insert(&mut self, site: usize, field: usize) {
        match *self {
            Self::Empty => *self = Self::One(site, field),
            Self::One(s, f) if (s, f) != (site, field) => {
                *self = Self::Many(BTreeSet::from([(s, f), (site, field)]));
            }
            Self::One(..) => {}
            Self::Many(ref mut values) => {
                values.insert((site, field));
            }
        }
    }

    fn any(&self, mut test: impl FnMut(usize, usize) -> bool) -> bool {
        match self {
            Self::Empty => false,
            Self::One(s, f) => test(*s, *f),
            Self::Many(values) => values.iter().any(|&(s, f)| test(s, f)),
        }
    }
}

#[derive(Default)]
struct ContextReads {
    mounts: BTreeSet<usize>,
    locals: BTreeSet<usize>,
}

#[derive(Default)]
pub(super) struct Reads {
    fields: Fields,
    context: Option<Box<ContextReads>>,
}
impl Reads {
    fn expr(&mut self, site: usize, expression: &Expr) {
        expression.visit_inputs(&mut |index| self.fields.insert(site, index), &mut |index| {
            self.context.get_or_insert_default().locals.insert(index);
        });
    }
    pub(super) fn same_inputs(&self, a: &[Scalar], b: &[Scalar]) -> bool {
        self.context.as_ref().is_none_or(|c| {
            c.locals
                .iter()
                .all(|&i| a.get(i).is_some_and(|v| Some(v) == b.get(i)))
        })
    }
    fn slot(&mut self, plan: &Plan, slot: &Slot) {
        if let Some(child) = slot.mount {
            let binding = &plan.sites[child];
            self.context.get_or_insert_default().mounts.insert(child);
            for source in &binding.context {
                match *source {
                    ruvue_view::ContextSource::SlotProp {
                        site: host,
                        field: index,
                        ..
                    }
                    | ruvue_view::ContextSource::Provider(host, index) => {
                        self.fields.insert(host, index);
                    }
                    ruvue_view::ContextSource::Absent(_) => {}
                }
            }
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
        self.fields.any(|s, f| dirty.changed(s, f) && local(s))
            || self.context.as_ref().is_some_and(|c| {
                c.mounts
                    .iter()
                    .any(|&s| dirty.sites.contains(&s) && local(s))
            })
    }
    pub(super) fn affected(&self, dirty: &Changes) -> bool {
        self.fields.any(|s, f| dirty.changed(s, f))
            || self
                .context
                .as_ref()
                .is_some_and(|c| c.mounts.iter().any(|s| dirty.sites.contains(s)))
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
                        deps.source.fields.insert(slot.site, *i);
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

#[test]
fn repeated_and_multi_site_reads_retain_all_dependencies() {
    let mut reads = Reads::default();
    let mut changes = Changes::default();
    changes.fields.insert((4, 2));
    assert!(!reads.affected(&changes));
    reads.expr(4, &Expr::Text(vec![Expr::Read(2), Expr::Read(2)]));
    assert!(matches!(reads.fields, Fields::One(4, 2)));
    assert!(reads.context.is_none());
    assert!(reads.affected(&changes));
    reads.expr(5, &Expr::Read(2));
    reads.expr(5, &Expr::Read(7));
    assert!(reads.affected(&changes));
    changes.fields.clear();
    changes.fields.insert((4, 7));
    assert!(!reads.affected(&changes));
    changes.fields.insert((5, 2));
    assert!(reads.affected(&changes));
    changes.fields.clear();
    changes.all_fields.insert(5);
    assert!(reads.affected(&changes));
}

#[test]
fn locals_coexist_with_an_inline_field() {
    let mut reads = Reads::default();
    reads.expr(
        3,
        &Expr::Text(vec![Expr::Read(1), Expr::Local(0, Type::Bool)]),
    );
    assert!(matches!(reads.fields, Fields::One(3, 1)));
    let a = [Scalar::Bool(false)];
    assert!(reads.same_inputs(&a, &a));
    assert!(!reads.same_inputs(&a, &[Scalar::Bool(true)]));
    assert!(!reads.same_inputs(&[], &[]));
}
