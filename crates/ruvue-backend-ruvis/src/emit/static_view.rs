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
impl Emit for Type {
    fn emit(&self) -> String {
        match self {
            Type::F32 => "Type::F32".into(),
            Type::F64 => "Type::F64".into(),
            Type::Bool => "Type::Bool".into(),
            Type::Int => "Type::Int".into(),
            Type::String => "Type::String".into(),
            Type::Rows => "Type::Rows".into(),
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
            Scalar::Rows(_) => unreachable!("rows are worker state"),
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
            SelectAction::Previous => "SelectAction::Previous".into(),
            SelectAction::Next => "SelectAction::Next".into(),
            SelectAction::First => "SelectAction::First".into(),
            SelectAction::Last => "SelectAction::Last".into(),
            SelectAction::Pick(a) => format!("SelectAction::Pick({})", a.emit()),
        }
    }
}
impl Emit for Expr {
    fn emit(&self) -> String {
        match self {
            Expr::Select { field, slot, read } => format!(
                "Expr::Select{{field: {},slot: {},read: {}}}",
                field.emit(),
                slot.emit(),
                read.emit()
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
            Type::String | Type::Rows => "Kind::String",
            Type::F32 | Type::F64 => "Kind::Float",
        })
        .collect::<Vec<_>>()
        .join(",");
    let handlers = plan
        .events
        .keys()
        .map(|k| format!("{k:?}=>{k:?},"))
        .collect::<String>();
    format!(
        r#"
const KINDS:&[Kind]=&[{kinds}];
const SLOTS:&[&str]=&{slots:?};
const ARRAYS:&[&str]=&{arrays:?};
const FLAGS:&[usize]=&[];
fn handler(name:&str)->&'static str{{match name{{{handlers}_=>unreachable!()}}}}
fn binding_plan()->&'static ruvue_runtime::view::Plan {{
 use ruvue_runtime::view::*;
 static PLAN:std::sync::OnceLock<Plan>=std::sync::OnceLock::new();
 PLAN.get_or_init(||Plan{{slots:{},events:{},sites:{},script_factories:Vec::new()}})
}}
"#,
        plan.slots.emit(),
        plan.events.emit(),
        plan.sites.emit()
    )
}
