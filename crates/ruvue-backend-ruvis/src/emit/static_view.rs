//! Emit Rust constructors for the worker's typed binding plan.
use ruvue_view::*;
use std::collections::BTreeMap;

trait Emit {
    fn emit(&self) -> String;
}
impl Emit for String {
    fn emit(&self) -> String {
        format!("{self:?}.to_owned()")
    }
}
macro_rules! literal {
 ($($t:ty),*) => {$(impl Emit for $t {fn emit(&self)->String{format!("{self:?}")}})*};
}
literal!(usize, i32, f32, f64, bool);
impl<T: Emit> Emit for Option<T> {
    fn emit(&self) -> String {
        self.as_ref()
            .map_or_else(|| "None".into(), |v| format!("Some({})", v.emit()))
    }
}
impl<T: Emit> Emit for Box<T> {
    fn emit(&self) -> String {
        format!("Box::new({})", self.as_ref().emit())
    }
}
impl<T: Emit> Emit for Vec<T> {
    fn emit(&self) -> String {
        format!(
            "vec![{}]",
            self.iter().map(Emit::emit).collect::<Vec<_>>().join(",")
        )
    }
}
impl<K: Emit, V: Emit> Emit for BTreeMap<K, V> {
    fn emit(&self) -> String {
        format!(
            "std::collections::BTreeMap::from([{}])",
            self.iter()
                .map(|(k, v)| format!("({},{})", k.emit(), v.emit()))
                .collect::<Vec<_>>()
                .join(",")
        )
    }
}
impl<A: Emit, B: Emit> Emit for (A, B) {
    fn emit(&self) -> String {
        format!("({},{})", self.0.emit(), self.1.emit())
    }
}
impl Emit for (String, String, bool) {
    fn emit(&self) -> String {
        format!("({},{},{})", self.0.emit(), self.1.emit(), self.2)
    }
}
macro_rules! record {
 ($name:ident,$($field:ident),+) => {
 impl Emit for $name{fn emit(&self)->String{
 format!("{} {{ {} }}",stringify!($name),[$(format!("{}: {}",stringify!($field),self.$field.emit())),+].join(","))
 }}};
}
record!(
    Site,
    module,
    identity,
    keyed,
    parent,
    props,
    context,
    script_context,
    script_payloads,
    script_parent,
    reference,
    listeners,
    models,
    local_models,
    model_events,
    depth
);
record!(Slot, site, guard, ty, expr, write, mount, each);
record!(Each, source, key, offset, parent, parent_guard, columns);
record!(Event, site, list, name, args, assign, next);
impl Emit for ContextSource {
    fn emit(&self) -> String {
        match self {
            Self::SlotProp { port, site, field } => {
                format!("ContextSource::SlotProp{{port:{port},site:{site},field:{field}}}")
            }
            Self::Provider(site, field) => format!("ContextSource::Provider({site},{field})"),
            Self::Absent(ty) => format!("ContextSource::Absent({})", ty.emit()),
        }
    }
}
impl Emit for Type {
    fn emit(&self) -> String {
        match self {
            Type::F32 => "Type::F32".into(),
            Type::F64 => "Type::F64".into(),
            Type::Bool => "Type::Bool".into(),
            Type::Int => "Type::Int".into(),
            Type::String => "Type::String".into(),
            Type::Rows => "Type::Rows".into(),
            Type::Strings => "Type::Strings".into(),
            Type::StringPairs => "Type::StringPairs".into(),
        }
    }
}
impl Emit for Scalar {
    fn emit(&self) -> String {
        match self {
            Scalar::F32(a) => format!("Scalar::F32({})", a.emit()),
            Scalar::F64(a) => format!("Scalar::F64({})", a.emit()),
            Scalar::Absent(a) => format!("Scalar::Absent({})", a.emit()),
            Scalar::Bool(a) => format!("Scalar::Bool({})", a.emit()),
            Scalar::Int(a) => format!("Scalar::Int({})", a.emit()),
            Scalar::String(a) => format!("Scalar::String({})", a.emit()),
            Scalar::Rows(_) | Scalar::Strings(_) | Scalar::StringPairs(_) => {
                unreachable!("rows are worker state")
            }
        }
    }
}
impl Emit for Op {
    fn emit(&self) -> String {
        match self {
            Op::Add => "Op::Add".into(),
            Op::Sub => "Op::Sub".into(),
            Op::Mul => "Op::Mul".into(),
            Op::Div => "Op::Div".into(),
            Op::Rem => "Op::Rem".into(),
            Op::Eq => "Op::Eq".into(),
            Op::Ne => "Op::Ne".into(),
            Op::Lt => "Op::Lt".into(),
            Op::Le => "Op::Le".into(),
            Op::Gt => "Op::Gt".into(),
            Op::Ge => "Op::Ge".into(),
            Op::And => "Op::And".into(),
            Op::Or => "Op::Or".into(),
        }
    }
}
impl Emit for Selection {
    fn emit(&self) -> String {
        match self {
            Selection::Label(a) => format!("Selection::Label({})", a.emit()),
            Selection::Entry(a) => format!("Selection::Entry({})", a.emit()),
            Selection::Validity(a) => format!("Selection::Validity({})", a.emit()),
            Selection::Proposal => "Selection::Proposal".into(),
            Selection::ControlledProposal(a) => {
                format!("Selection::ControlledProposal({})", a.emit())
            }
            Selection::Open => "Selection::Open".into(),
            Selection::Selected(a) => format!("Selection::Selected({})", a.emit()),
        }
    }
}
impl Emit for SelectAction {
    fn emit(&self) -> String {
        match self {
            SelectAction::Toggle => "SelectAction::Toggle".into(),
            SelectAction::Close => "SelectAction::Close".into(),
            SelectAction::PageUp => "SelectAction::PageUp".into(),
            SelectAction::PageDown => "SelectAction::PageDown".into(),
            SelectAction::Previous => "SelectAction::Previous".into(),
            SelectAction::Next => "SelectAction::Next".into(),
            SelectAction::First => "SelectAction::First".into(),
            SelectAction::Last => "SelectAction::Last".into(),
            SelectAction::Restore => "SelectAction::Restore".to_owned(),
            SelectAction::Apply(v) => format!("SelectAction::Apply({v})"),
            SelectAction::Reset(a) => format!("SelectAction::Reset({a:?})"),
            SelectAction::Pick(a) => format!("SelectAction::Pick({})", a.emit()),
        }
    }
}
impl Emit for Expr {
    fn emit(&self) -> String {
        match self {
            Expr::Select {
                field,
                slot,
                read,
                initial,
            } => format!(
                "Expr::Select{{field: {},slot: {},read: {},initial:{}}}",
                field.emit(),
                slot.emit(),
                read.emit(),
                initial.emit()
            ),
            Expr::Disclosure(slot, initial) => format!("Expr::Disclosure({slot},{initial})"),
            Expr::Read(a) => format!("Expr::Read({})", a.emit()),
            Expr::Local(a, b) => format!("Expr::Local({},{})", a.emit(), b.emit()),
            Expr::Length(a) => format!("Expr::Length({})", a.emit()),
            Expr::Index(a, b, c, d) => format!(
                "Expr::Index({},{},{},{})",
                a.emit(),
                b.emit(),
                c.emit(),
                d.emit()
            ),
            Expr::Const(a) => format!("Expr::Const({})", a.emit()),
            Expr::Text(a) => format!("Expr::Text({})", a.emit()),
            Expr::HasClass(a, b) => format!("Expr::HasClass({},{})", a.emit(), b.emit()),
            Expr::Not(a) => format!("Expr::Not({})", a.emit()),
            Expr::Binary(a, b, c) => {
                format!("Expr::Binary({},{},{})", a.emit(), b.emit(), c.emit())
            }
            Expr::Choose(a, b, c) => {
                format!("Expr::Choose({},{},{})", a.emit(), b.emit(), c.emit())
            }
        }
    }
}
impl Emit for Target {
    fn emit(&self) -> String {
        match self {
            Target::ToggleDisclosure(slot) => format!("Target::ToggleDisclosure({slot})"),
            Target::Select(a, b) => format!("Target::Select({},{})", a.emit(), b.emit()),
            Target::Field(a) => format!("Target::Field({})", a.emit()),
            Target::Column { list, column } => format!(
                "Target::Column{{list: {},column: {}}}",
                list.emit(),
                column.emit()
            ),
        }
    }
}
impl Emit for ListSource {
    fn emit(&self) -> String {
        match self {
            ListSource::Field(a) => format!("ListSource::Field({})", a.emit()),
            ListSource::Column { list, column } => format!(
                "ListSource::Column{{list: {},column: {}}}",
                list.emit(),
                column.emit()
            ),
            ListSource::Range(a) => format!("ListSource::Range({})", a.emit()),
        }
    }
}

// Share the constructor, never the evaluating instance or the listener
// destination. All other indices (guard, list, next, write, etc.) are part
// of the exact key. Rust literals stay escaped by Emit.
fn constructors(
    kind: &str,
    items: impl Iterator<Item = (usize, String)>,
    defs: &mut String,
) -> Vec<String> {
    use std::fmt::Write;
    let rows: Vec<_> = items.collect();
    let mut counts = BTreeMap::new();
    for (_, body) in &rows {
        *counts.entry(body).or_insert(0usize) += 1;
    }
    let mut ids = BTreeMap::new();
    rows.iter()
        .map(|(site, body)| {
            if counts[body] == 1 {
                return format!("{kind}{{site:{site},{body}}}");
            }
            let id = ids.entry(body).or_insert_with(|| {
                let id = defs.len();
                writeln!(
                    defs,
                    "#[inline(never)] fn bind_{id}(site:usize)->{kind}{{{kind}{{site,{body}}}}}"
                )
                .unwrap();
                id
            });
            format!("bind_{id}({site})")
        })
        .collect()
}

pub(super) fn bindings(plan: &Plan) -> String {
    let slots: Vec<_> = (0..plan.slots.len())
        .map(|i| format!("rvView{i}"))
        .collect();
    let arrays: Vec<_> = plan
        .slots
        .iter()
        .zip(&slots)
        .filter_map(|(s, n)| s.each.as_ref().map(|_| n))
        .collect();
    let kinds = plan
        .slots
        .iter()
        .map(|s| match s.ty {
            Type::Int => "Kind::Int",
            Type::Bool => "Kind::Bool",
            Type::String | Type::Rows | Type::Strings | Type::StringPairs => "Kind::String",
            Type::F32 | Type::F64 => "Kind::Float",
        })
        .collect::<Vec<_>>()
        .join(",");
    let handlers = plan
        .events
        .keys()
        .map(|k| format!("{k:?}=>{k:?},"))
        .collect::<String>();
    let mut defs = String::new();
    let slot_rows = constructors(
        "Slot",
        plan.slots.iter().map(|s| {
            (
                s.site,
                format!(
                    "guard: {},ty: {},expr: {},write: {},mount: {},each: {}",
                    s.guard.emit(),
                    s.ty.emit(),
                    s.expr.emit(),
                    s.write.emit(),
                    s.mount.emit(),
                    s.each.emit()
                ),
            )
        }),
        &mut defs,
    )
    .join(",");
    let event_rows = constructors(
        "Event",
        plan.events.values().map(|e| {
            (
                e.site,
                format!(
                    "list: {},name: {},args: {},assign: {},next: {},prevent_default: {},stop_propagation: {}",
                    e.list.emit(),
                    e.name.emit(),
                    e.args.emit(),
                    e.assign.emit(),
                    e.next.emit(),e.prevent_default,e.stop_propagation
                ),
            )
        }),
        &mut defs,
    );
    let event_rows = plan
        .events
        .keys()
        .zip(event_rows)
        .map(|(name, body)| format!("({},{body})", name.emit()))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        r#"
const KINDS:&[Kind]=&[{kinds}];
const SLOTS:&[&str]=&{slots:?};
const ARRAYS:&[&str]=&{arrays:?};
const FLAGS:&[usize]=&[];
fn handler(name:&str)->&'static str{{match name{{{handlers}_=>unreachable!()}}}}
fn binding_plan()->&'static ruvue_runtime::view::Plan {{
 use ruvue_runtime::view::*;
 {defs}
 static PLAN:std::sync::OnceLock<Plan>=std::sync::OnceLock::new();
 PLAN.get_or_init(||Plan{{slots:vec![{slot_rows}],events:std::collections::BTreeMap::from([{event_rows}]),sites:{},script_factories:Vec::new()}})
}}
"#,
        plan.sites.emit()
    )
}
