//! Typed view expressions. Only data crosses the compiler/host boundary.
pub mod binary;
pub mod event_binding;
pub mod pool;
pub mod svg;
pub mod web;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Type {
    F32,
    F64,
    Bool,
    Int,
    String,
    Rows,
    Strings,
    StringPairs,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum Scalar {
    F32(f32),
    F64(f64),
    /// An omitted optional input. Only valid at component boundaries.
    Absent(Type),
    Bool(bool),
    Int(i32),
    String(String),
    // Component values stay in the worker, including empty typed collections.
    #[serde(skip)]
    Strings(Vec<String>),
    #[serde(skip)]
    StringPairs(Vec<(String, String)>),
    // Row data lives in the worker. Repeated .length and indexed reads
    // share the cached projection instead of cloning the entire vector.
    #[serde(skip)]
    Rows(std::sync::Arc<[Vec<Scalar>]>),
}
impl Scalar {
    pub fn finite(&self) -> bool {
        match self {
            Self::F32(x) => x.is_finite(),
            Self::F64(x) => x.is_finite(),
            Self::Rows(rows) => rows.iter().flatten().all(Self::finite),
            _ => true,
        }
    }
    pub fn ty(&self) -> Type {
        match self {
            Self::Bool(_) => Type::Bool,
            Self::Absent(ty) => *ty,
            Self::Int(_) => Type::Int,
            Self::F32(_) => Type::F32,
            Self::F64(_) => Type::F64,
            Self::String(_) => Type::String,
            Self::Rows(_) => Type::Rows,
            Self::Strings(_) => Type::Strings,
            Self::StringPairs(_) => Type::StringPairs,
        }
    }
    pub fn text(self) -> String {
        match self {
            Self::Bool(b) => b.to_string(),
            Self::Absent(_) => String::new(),
            Self::Int(i) => i.to_string(),
            Self::F32(x) => x.to_string(),
            Self::F64(x) => x.to_string(),
            Self::String(s) => s,
            Self::Rows(_) | Self::Strings(_) | Self::StringPairs(_) => {
                unreachable!("list is not scalar text")
            }
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
}
fn float_op<T>(op: Op, a: T, b: T, wrap: fn(T) -> Scalar) -> Result<Scalar>
where
    T: PartialOrd
        + std::ops::Add<Output = T>
        + std::ops::Sub<Output = T>
        + std::ops::Mul<Output = T>
        + std::ops::Div<Output = T>
        + std::ops::Rem<Output = T>,
{
    use Op::*;
    let result = match op {
        Lt => Scalar::Bool(a < b),
        Le => Scalar::Bool(a <= b),
        Gt => Scalar::Bool(a > b),
        Ge => Scalar::Bool(a >= b),
        Add => wrap(a + b),
        Sub => wrap(a - b),
        Mul => wrap(a * b),
        Div => wrap(a / b),
        Rem => wrap(a % b),
        _ => return Err("Unexpected floating-point operation"),
    };
    if result.finite() {
        Ok(result)
    } else {
        Err("Non-finite view expression")
    }
}
impl Op {
    pub fn result(self, a: Type, b: Type) -> Option<Type> {
        use Op::*;
        if [a, b]
            .iter()
            .any(|ty| matches!(ty, Type::Rows | Type::Strings | Type::StringPairs))
        {
            return None;
        }
        if matches!(self, Add) && (a == Type::String || b == Type::String) {
            return Some(Type::String);
        }
        if a != b {
            return None;
        }
        match self {
            Eq | Ne => Some(Type::Bool),
            Lt | Le | Gt | Ge if matches!(a, Type::Int | Type::F32 | Type::F64) => Some(Type::Bool),
            And | Or if a == Type::Bool => Some(Type::Bool),
            Add | Sub | Mul | Div | Rem if matches!(a, Type::Int | Type::F32 | Type::F64) => {
                Some(a)
            }
            _ => None,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Selection {
    Label(Vec<(String, String, bool)>),
    Open,
    Selected(String),
    Proposal,
    Validity(Vec<String>),
    Entry(Vec<String>),
    ControlledProposal(Vec<String>),
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum SelectAction {
    Toggle,
    Close,
    Previous,
    Next,
    First,
    Last,
    Pick(usize),
    Reset(Option<usize>),
    Apply(bool),
    Restore,
    PageUp,
    PageDown,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Expr {
    Disclosure(usize, bool),
    Select {
        field: usize,
        slot: usize,
        read: Selection,
        initial: Option<String>,
    },
    Read(usize),
    Local(usize, Type),
    Length(Box<Expr>),
    Index(Box<Expr>, Box<Expr>, usize, Type),
    Const(Scalar),
    Text(Vec<Expr>),
    HasClass(Box<Expr>, String),
    Not(Box<Expr>),
    Binary(Op, Box<Expr>, Box<Expr>),
    Choose(Box<Expr>, Box<Expr>, Box<Expr>),
}

pub type Result<T> = std::result::Result<T, &'static str>;
/// A v-if condition precedes everything in its branch, including nested guards.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Projection {
    pub guard: Option<usize>,
    pub expr: Expr,
}
impl Expr {
    /// Visit every possible component read, including short-circuited arms.
    /// Row locals are supplied separately by the keyed iteration.
    pub fn visit_reads(&self, visit: &mut impl FnMut(usize)) {
        self.visit_inputs(visit, &mut |_| {});
    }

    /// Visit component fields and lexical row operands separately, including conditional arms.
    pub fn visit_inputs(&self, visit: &mut impl FnMut(usize), local: &mut impl FnMut(usize)) {
        match self {
            Self::Select { field, .. } => visit(*field),
            Self::Read(i) => visit(*i),
            Self::Disclosure(slot, _) => visit(DISCLOSURE.saturating_add(*slot)),
            Self::Const(_) => {}
            Self::Local(i, _) => local(*i),
            Self::Length(x) | Self::Not(x) | Self::HasClass(x, _) => x.visit_inputs(visit, local),
            Self::Text(parts) => parts.iter().for_each(|x| x.visit_inputs(visit, local)),
            Self::Index(a, b, ..) | Self::Binary(_, a, b) => {
                a.visit_inputs(visit, local);
                b.visit_inputs(visit, local);
            }
            Self::Choose(c, a, b) => {
                c.visit_inputs(visit, local);
                a.visit_inputs(visit, local);
                b.visit_inputs(visit, local);
            }
        }
    }

    pub fn ty(&self, fields: &[Type]) -> Result<Type> {
        use Type::*;
        match self {
            Self::Disclosure(slot, _) if *slot < LOCAL => Ok(Bool),
            Self::Select { field, read, .. } => {
                if fields.get(*field) != Some(&Type::String) {
                    return Err("Expected select string");
                }
                Ok(
                    if matches!(
                        read,
                        Selection::Label(_)
                            | Selection::Proposal
                            | Selection::ControlledProposal(_)
                            | Selection::Validity(_)
                            | Selection::Entry(_)
                    ) {
                        Type::String
                    } else {
                        Type::Bool
                    },
                )
            }
            Self::Local(_, ty) => Ok(*ty),
            Self::Length(source)
                if matches!(source.ty(fields)?, Rows | String | Strings | StringPairs) =>
            {
                Ok(Int)
            }
            Self::Index(source, key, _, ty)
                if source.ty(fields)? == Rows && key.ty(fields)? == Int =>
            {
                Ok(*ty)
            }
            Self::Read(i) => fields.get(*i).copied().ok_or("Invalid view field"),
            Self::Const(v) if !v.finite() => Err("Expected a finite numeric literal"),
            Self::Const(v) => Ok(v.ty()),
            Self::Text(parts) => {
                for x in parts {
                    if matches!(x.ty(fields)?, Rows | Strings | StringPairs) {
                        return Err("Select an item or .length before interpolation");
                    }
                }
                Ok(String)
            }
            Self::HasClass(x, _) if x.ty(fields)? == String => Ok(Bool),
            Self::Not(x) if x.ty(fields)? == Bool => Ok(Bool),
            Self::Binary(op, a, b) => op
                .result(a.ty(fields)?, b.ty(fields)?)
                .ok_or("Invalid operand types"),
            Self::Choose(k, a, b) if k.ty(fields)? == Bool => {
                let ty = a.ty(fields)?;
                if ty == b.ty(fields)? {
                    Ok(ty)
                } else {
                    Err("Expected matching branch types")
                }
            }
            _ => Err("Expected boolean condition and matching branch types"),
        }
    }
    pub fn evaluate(&self, read: &mut impl FnMut(usize) -> Result<Scalar>) -> Result<Scalar> {
        use Op::*;
        use Scalar::*;
        match self {
            Self::Disclosure(slot, initial) => match read(
                DISCLOSURE
                    .checked_add(*slot)
                    .ok_or("Invalid disclosure slot")?,
            )? {
                Absent(Type::Bool) => Ok(Bool(*initial)),
                Bool(value) => Ok(Bool(value)),
                _ => Err("Expected disclosure state"),
            },
            Self::Select {
                field,
                slot,
                read: projection,
                initial,
            } => {
                let pending = || SELECT.checked_add(*slot).ok_or("Invalid select slot");
                let mut current = || match read(*field)? {
                    String(v) => Ok(Some(v)),
                    Absent(Type::String) => Ok(initial.clone()),
                    _ => Err("Expected select string"),
                };
                match projection {
                    Selection::Label(options) => {
                        let Some(current) = current()? else {
                            return Ok(String(Default::default()));
                        };
                        Ok(String(
                            options
                                .iter()
                                .find(|(v, _, _)| *v == current)
                                .map(|(_, label, _)| label.clone())
                                .unwrap_or_default(),
                        ))
                    }
                    Selection::Entry(values) => {
                        let Some(current) = current()? else {
                            return Ok(String(Default::default()));
                        };
                        Ok(String(if values.contains(&current) {
                            format!("+{current}")
                        } else {
                            Default::default()
                        }))
                    }
                    Selection::Validity(values) => {
                        let Some(current) = current()? else {
                            return Ok(String(Default::default()));
                        };
                        Ok(String(if values.contains(&current) {
                            "1".into()
                        } else {
                            Default::default()
                        }))
                    }
                    Selection::ControlledProposal(values) => {
                        let bound = current()?
                            .filter(|v| values.contains(v))
                            .unwrap_or_default();
                        match read(PROPOSAL.checked_add(*slot).ok_or("Invalid select slot")?)? {
                            String(s) if s.is_empty() => Ok(String(format!("~{bound}"))),
                            state => Ok(state),
                        }
                    }
                    Selection::Proposal => {
                        read(PROPOSAL.checked_add(*slot).ok_or("Invalid select slot")?)
                    }
                    Selection::Open => Ok(Bool(matches!(read(pending()?)?, String(_)))),
                    Selection::Selected(value) => {
                        Ok(Bool(matches!(read(pending()?)?,String(s) if s==*value)))
                    }
                }
            }
            Self::Read(i) => read(*i),
            Self::Local(i, _) => read(LOCAL + *i),
            Self::Length(source) => match source.evaluate(read)? {
                String(s) => Ok(Int(
                    i32::try_from(s.encode_utf16().count()).map_err(|_| "String too long")?
                )),
                Strings(values) => Ok(Int(
                    i32::try_from(values.len()).map_err(|_| "Too many strings")?
                )),
                StringPairs(values) => Ok(Int(
                    i32::try_from(values.len()).map_err(|_| "Too many pairs")?
                )),
                Rows(rows) => Ok(Int(i32::try_from(rows.len()).map_err(|_| "Too many rows")?)),
                _ => Err("Expected a list"),
            },
            Self::Index(source, key, col, _) => match (source.evaluate(read)?, key.evaluate(read)?)
            {
                (Rows(rows), Int(n)) => rows
                    .get(n as usize)
                    .and_then(|row| row.get(*col))
                    .cloned()
                    .ok_or("Index outside Rust list"),
                _ => Err("Expected list and integer index"),
            },
            Self::Const(v) => Ok(v.clone()),
            Self::Text(parts) => {
                let mut text = std::string::String::new();
                for x in parts {
                    text.push_str(&x.evaluate(read)?.text())
                }
                Ok(String(text))
            }
            Self::HasClass(x, atom) => match x.evaluate(read)? {
                String(s) => Ok(Bool(s.split_whitespace().any(|name| name == atom))),
                _ => Err("Expected class string"),
            },
            Self::Not(x) => match x.evaluate(read)? {
                Bool(b) => Ok(Bool(!b)),
                _ => Err("Expected bool"),
            },
            Self::Choose(k, a, b) => match k.evaluate(read)? {
                Bool(true) => a.evaluate(read),
                Bool(false) => b.evaluate(read),
                _ => Err("Expected bool"),
            },
            Self::Binary(op, a, b) => {
                let left = a.evaluate(read)?;
                if matches!((op, &left), (And, Bool(false)) | (Or, Bool(true))) {
                    return Ok(left);
                }
                let right = b.evaluate(read)?;
                match (op, left, right) {
                    (Eq, a, b) => Ok(Bool(a == b)),
                    (Ne, a, b) => Ok(Bool(a != b)),
                    (And | Or, Bool(_), Bool(b)) => Ok(Bool(b)),
                    (Add, String(mut a), b) => {
                        a.push_str(&b.text());
                        Ok(String(a))
                    }
                    (Add, a, String(b)) => Ok(String(a.text() + &b)),
                    (op, F32(a), F32(b)) => float_op(*op, a, b, F32),
                    (op, F64(a), F64(b)) => float_op(*op, a, b, F64),
                    (op, Int(a), Int(b)) => match op {
                        Lt => return Ok(Bool(a < b)),
                        Le => return Ok(Bool(a <= b)),
                        Gt => return Ok(Bool(a > b)),
                        Ge => return Ok(Bool(a >= b)),
                        Add => a.checked_add(b),
                        Sub => a.checked_sub(b),
                        Mul => a.checked_mul(b),
                        Div => a.checked_div(b),
                        Rem => a.checked_rem(b),
                        _ => return Err("Unexpected integer operation"),
                    }
                    .map(Int)
                    .ok_or("Integer overflow or zero divisor in view expression"),
                    _ => Err("Incompatible operands in view expression"),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn float_widths_and_nonfinite_results_are_checked() {
        use Expr::{Binary, Const};
        assert!(Const(Scalar::F32(f32::NAN)).ty(&[]).is_err());
        assert!(Const(Scalar::F64(f64::INFINITY)).ty(&[]).is_err());
        assert_eq!(Op::Add.result(Type::F32, Type::F64), None);
        for (op, left, right) in [
            (Op::Div, Scalar::F64(1.), Scalar::F64(0.)),
            (Op::Mul, Scalar::F32(f32::MAX), Scalar::F32(2.)),
        ] {
            let expr = Binary(op, Box::new(Const(left)), Box::new(Const(right)));
            assert_eq!(
                expr.evaluate(&mut |_| unreachable!()),
                Err("Non-finite view expression")
            );
        }
    }
    #[test]
    fn type_checks_both_branches_and_only_reads_the_selected_one() {
        use Expr::*;
        let expr = Choose(Box::new(Read(0)), Box::new(Read(1)), Box::new(Read(2)));
        assert_eq!(expr.ty(&[Type::Bool, Type::Int, Type::Int]), Ok(Type::Int));
        assert!(expr.ty(&[Type::Bool, Type::Int, Type::Bool]).is_err());
        let mut calls = vec![];
        assert_eq!(
            expr.evaluate(&mut |i| {
                calls.push(i);
                Ok(if i == 0 {
                    Scalar::Bool(false)
                } else {
                    Scalar::Int(42)
                })
            }),
            Ok(Scalar::Int(42))
        );
        assert_eq!(calls, [0, 2]);
        let overflow = Binary(
            Op::Add,
            Box::new(Const(Scalar::Int(i32::MAX))),
            Box::new(Const(Scalar::Int(1))),
        );
        assert!(overflow.evaluate(&mut |_| unreachable!()).is_err());
    }
}

/// Local operands follow the component field address space.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Target {
    ToggleDisclosure(usize),
    Select(usize, SelectAction),
    Field(usize),
    Column { list: usize, column: usize },
}
pub const LOCAL: usize = 1 << 24;
/// Disjoint operand namespace for transient picker state.
pub const SELECT: usize = 1 << 25;
/// Per-instance native disclosure state, independent of pending selections.
pub const DISCLOSURE: usize = 1 << 26;
/// Pending value delivered before select's model change listener.
pub const PROPOSAL: usize = 1 << 27;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ScriptFactory {
    pub source: String,
    pub revision: String,
    pub types: Vec<Type>,
    pub events: Vec<(String, Option<Vec<Type>>)>,
    pub exposed: Vec<usize>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Plan {
    /// Development-only setup expressions, indexed by module (native entries are absent).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub script_factories: Vec<Option<ScriptFactory>>,
    pub slots: Vec<Slot>,
    pub events: std::collections::BTreeMap<String, Event>,
    pub sites: Vec<Site>,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum ContextSource {
    /// A scoped slot supplies a declared prop from a different lexical owner.
    SlotProp {
        port: usize,
        site: usize,
        field: usize,
    },
    Provider(usize, usize),
    Absent(Type),
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Site {
    pub module: usize,
    pub identity: String,
    #[serde(default)]
    pub keyed: bool,
    pub parent: usize,
    pub props: Vec<Expr>,
    /// Render ancestor site and registered getter for each injected input.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub context: Vec<ContextSource>,
    /// Keys for the native inputs inserted between two script contexts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub script_context: Vec<String>,
    /// Per-listener scalar contracts for array-form script event declarations.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub script_payloads: std::collections::BTreeMap<String, Vec<Type>>,
    /// Nearest script render ancestor, including slot outlets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub script_parent: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    pub listeners: std::collections::BTreeMap<String, String>,
    pub models: std::collections::BTreeMap<usize, Target>,
    /// Local model field to incoming prop index. Only changed seeds replace local edits.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub local_models: std::collections::BTreeMap<usize, usize>,
    /// A direct binding may also have a post-assignment observer.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub model_events: std::collections::BTreeMap<String, usize>,
    pub depth: usize,
}
impl Site {
    /// Component listeners use the existing string-keyed site table. Consumption
    /// belongs to the mounted instance, never the shared view plan.
    pub fn event_listeners(&self, name: &str) -> (Option<&str>, Option<&str>) {
        let regular = self.listeners.get(name).map(String::as_str);
        let once = if self.listeners.len() > usize::from(regular.is_some()) {
            self.listeners
                .get(&format!("{name}.once"))
                .map(String::as_str)
        } else {
            None
        };
        (regular, once)
    }
    pub fn observes(&self, name: &str) -> bool {
        !matches!(self.event_listeners(name), (None, None))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Slot {
    pub site: usize,
    pub guard: Option<usize>,
    pub ty: Type,
    pub expr: Expr,
    pub write: Option<Target>,
    pub mount: Option<usize>,
    pub each: Option<Each>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum ListSource {
    Field(usize),
    /// Data owner may differ from the immediately enclosing rendering loop.
    Column {
        list: usize,
        column: usize,
    },
    Range(Expr),
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Each {
    pub source: ListSource,
    /// Column within a row, excluding the enclosing row bindings.
    pub key: usize,
    pub offset: usize,
    /// Rendering parent and optional local condition under that parent.
    pub parent: Option<usize>,
    pub parent_guard: Option<usize>,
    pub columns: Vec<Slot>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Event {
    pub prevent_default: bool,
    pub stop_propagation: bool,
    pub site: usize,
    pub list: Option<usize>,
    pub name: String,
    pub args: Vec<Expr>,
    pub assign: Option<Target>,
    pub next: Option<String>,
}

impl Plan {
    pub fn validate(&self, fields: &[&[Type]], count: usize) -> Result<()> {
        if self.slots.len() != count || self.sites.first().is_none_or(|s| s.module != 0) {
            return Err("Invalid native view layout");
        }
        let field = |i: usize| {
            self.sites
                .get(i)
                .and_then(|s| fields.get(s.module))
                .copied()
                .ok_or("Unknown component site")
        };
        for (i, s) in self.sites.iter().enumerate() {
            if i > 0 && s.parent >= i {
                return Err("Invalid component parent");
            }
            if s.reference.is_some() && (i == 0 || s.depth != self.sites[s.parent].depth) {
                return Err("Invalid component reference");
            }
            if s.script_parent
                .is_some_and(|host| host >= i || self.sites[host].depth > s.depth)
            {
                return Err("Invalid script context parent");
            }
            if !s.script_context.is_empty() && s.script_context.len() != s.context.len() {
                return Err("Invalid script context keys");
            }
            for (event, args) in &s.script_payloads {
                if !s.observes(event) || args.is_empty() || args.contains(&Type::Rows) {
                    return Err("Invalid script listener payload");
                }
            }
            for &source in &s.context {
                if let ContextSource::SlotProp {
                    port,
                    site,
                    field: index,
                } = source
                {
                    if site >= i
                        || self.sites[site].depth > s.depth
                        || !s.script_context.is_empty()
                        || !matches!(s.props.get(port),Some(Expr::Const(Scalar::Absent(ty))) if field(site)?.get(index)==Some(ty))
                    {
                        return Err("Invalid scoped slot prop");
                    }
                    continue;
                }
                let ContextSource::Provider(host, index) = source else {
                    if matches!(source, ContextSource::Absent(Type::Rows))
                        || !s.script_context.is_empty()
                    {
                        return Err("Invalid absent injection");
                    }
                    continue;
                };
                if host >= i || self.sites[host].depth > s.depth || index >= field(host)?.len() {
                    return Err("Invalid native context source");
                }
            }
            for expr in &s.props {
                expr.ty(field(s.parent)?)?;
            }
            let types = field(i)?;
            for (id, port) in &s.local_models {
                if i == 0
                    || !s.model_events.values().any(|field| field == id)
                    || s.models.contains_key(id)
                    || *id >= types.len()
                    || s.props
                        .get(*port)
                        .ok_or("Invalid local model port")?
                        .ty(field(s.parent)?)?
                        != types[*id]
                {
                    return Err("Invalid local model port");
                }
            }
            for (name, id) in &s.model_events {
                let direct = s.models.contains_key(id);
                let (normal, once) = s.event_listeners(name);
                let observer = normal.is_some() || once.is_some();
                if i == 0
                    || *id >= types.len()
                    || (!direct && !observer && !s.local_models.contains_key(id))
                    || (observer
                        && s.local_models.get(id).is_some_and(|port| {
                            !matches!(s.props.get(*port), Some(Expr::Const(Scalar::Absent(_))))
                        }))
                    || normal
                        .into_iter()
                        .chain(once)
                        .any(|event| self.events.get(event).is_none_or(|e| e.site != s.parent))
                {
                    return Err("Invalid native model binding");
                }
            }
        }
        for event in self.events.values() {
            if event.assign.is_none() {
                let mut current = event;
                let mut remaining = 15;
                while let Some(key) = &current.next {
                    let Some(next) = self.events.get(key) else {
                        return Err("Unknown listener continuation");
                    };
                    if remaining == 0
                        || next.site != event.site
                        || next.list != event.list
                        || next.assign.is_some()
                    {
                        return Err("Invalid listener continuation");
                    }
                    remaining -= 1;
                    current = next;
                }
            }
            if let Some(Target::ToggleDisclosure(id)) = event.assign
                && (!matches!(self.slots.get(id),Some(Slot {site,expr:Expr::Disclosure(slot,_),..}) if *slot==id && *site==event.site)
                    || event.list.is_some()
                    || !event.args.is_empty()
                    || event.next.is_some())
            {
                return Err("Invalid disclosure event");
            }
            if let Some(Target::Select(id, action)) = event.assign {
                let Some(Slot {
                    site,
                    expr:
                        Expr::Select {
                            slot,
                            read: Selection::Label(options),
                            ..
                        },
                    ..
                }) = self.slots.get(id)
                else {
                    return Err("Invalid selection table");
                };
                if *slot != id
                    || *site != event.site
                    || matches!(action,SelectAction::Pick(i)|SelectAction::Reset(Some(i)) if i>=options.len())
                    || matches!(action, SelectAction::Reset(_) | SelectAction::Apply(_) | SelectAction::Restore)
                        && event.next.is_some()
                    || event.list.is_some()
                    || !event.args.is_empty()
                    || event.next.as_ref().is_some_and(|key| {
                        self.events.get(key).is_none_or(|e| e.site != event.site || !matches!(e.assign,Some(Target::Select(other,SelectAction::Apply(true)|SelectAction::Restore)) if other==id))
                    })
                {
                    return Err("Invalid selection event");
                }
            }
            for arg in &event.args {
                arg.ty(field(event.site)?)?;
            }
        }
        for group in std::iter::once(&self.slots).chain(
            self.slots
                .iter()
                .filter_map(|s| s.each.as_ref().map(|e| &e.columns)),
        ) {
            for (i, slot) in group.iter().enumerate() {
                if let Expr::Select {
                    field,
                    slot: id,
                    read,
                    initial,
                } = &slot.expr
                {
                    let Some(Slot {
                        site,
                        expr:
                            Expr::Select {
                                slot: base,
                                field: source,
                                initial: default,
                                read: Selection::Label(options),
                            },
                        ..
                    }) = self.slots.get(*id)
                    else {
                        return Err("Invalid selection source");
                    };
                    if *site != slot.site
                        || initial != default
                        || source != field
                        || id != base
                        || *id > i
                        || options.is_empty()
                        || matches!(read,Selection::Label(_) if *id!=i)
                    {
                        return Err("Invalid selection projection");
                    }
                }
                if slot
                    .guard
                    .is_some_and(|g| g >= i || group[g].ty != Type::Bool)
                {
                    return Err("Invalid projection guard");
                }
                if slot.expr.ty(field(slot.site)?)? != slot.ty {
                    return Err("View expression type mismatch");
                }
                if let Some(each) = &slot.each {
                    let earlier = |id: usize| self.slots.get(..i)?.get(id)?.each.as_ref();
                    if let Some(id) = each.parent {
                        let parent = earlier(id).ok_or("Invalid loop parent")?;
                        if each.offset <= parent.offset
                            || each.parent_guard.is_some_and(|g| {
                                parent.columns.get(g).is_none_or(|c| c.ty != Type::Bool)
                            })
                        {
                            return Err("Invalid loop scope");
                        }
                    } else if each.offset != 0 || each.parent_guard.is_some() {
                        return Err("Unexpected loop scope");
                    }
                    match &each.source {
                        ListSource::Column { list, column } => {
                            let owner = earlier(*list).ok_or("Invalid list owner")?;
                            let mut cursor = each.parent;
                            while let Some(id) = cursor {
                                if id == *list {
                                    break;
                                }
                                cursor = earlier(id).ok_or("Invalid loop parent")?.parent;
                            }
                            if cursor.is_none()
                                || owner
                                    .offset
                                    .checked_add(*column)
                                    .is_none_or(|i| i >= each.offset)
                            {
                                return Err("Invalid list column");
                            }
                        }
                        ListSource::Field(id)
                            if field(slot.site)?.get(*id) == Some(&Type::Rows) => {}
                        ListSource::Range(expr) if expr.ty(field(slot.site)?)? == Type::Int => {}
                        _ => return Err("Invalid list source"),
                    }
                }
            }
        }
        Ok(())
    }
}
