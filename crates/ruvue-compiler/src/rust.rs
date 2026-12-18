//! Rust scripts are ordinary modules. The catalog depends only on declarations.
use super::*;
use ruvue_view::{Expr, Projection, Type};
use std::path::PathBuf;
use syn::{FnArg, Item, ReturnType, Signature};

#[derive(Clone, Debug)]
pub struct Module {
    pub source: String,
    pub external: Option<PathBuf>,
    pub offset: usize,
    pub init: bool,
    pub reads: BTreeMap<String, (Type, String)>,
    pub actions: BTreeMap<String, String>,
    pub projections: Vec<(ValueType, Projection)>,
    pub(crate) guard: Option<usize>,
}
fn scalar(t: &syn::Type) -> Option<Type> {
    match t {
        syn::Type::Reference(r) => scalar(&r.elem).filter(|t| *t == Type::String),
        syn::Type::Path(p) => match p.path.segments.last()?.ident.to_string().as_str() {
            "bool" => Some(Type::Bool),
            "i32" => Some(Type::Int),
            "String" | "str" => Some(Type::String),
            _ => None,
        },
        _ => None,
    }
}
fn state(t: &syn::Type) -> bool {
    matches!(t, syn::Type::Path(p) if p.path.is_ident("State"))
}
fn conditional(attrs: &[syn::Attribute]) -> bool {
    attrs
        .iter()
        .any(|a| a.path().is_ident("cfg") || a.path().is_ident("cfg_attr"))
}
impl Module {
    pub fn parse(
        attributes: &str,
        body: &str,
        at: usize,
        dir: &Path,
        resolver: &Resolver,
    ) -> Result<Self> {
        let err = |msg: &str| Error::new(at, msg);
        let header = format!("<script {attributes}/>");
        let doc = roxmltree::Document::parse(&header)
            .map_err(|_| err("Expected <script lang=\"rust\"> with optional src"))?;
        let tag = doc.root_element();
        if tag.attribute("lang") != Some("rust")
            || tag
                .attributes()
                .any(|a| !matches!(a.name(), "src" | "lang"))
        {
            return Err(err("Expected <script lang=\"rust\"> with optional src"));
        }
        let external = tag
            .attribute("src")
            .map(|name| resolver.resolve(dir, ResourceKind::Native, name))
            .transpose()
            .map_err(|e| err(&e))?;
        let source = if let Some(path) = &external {
            if !body.trim().is_empty() {
                return Err(err("Rust src and inline code are mutually exclusive"));
            }
            std::fs::read_to_string(path).map_err(|e| err(&e.to_string()))?
        } else {
            body.to_owned()
        };
        let file = syn::parse_file(&source).map_err(|e| {
            let pos = e.span().start();
            let start = source
                .split_inclusive('\n')
                .take(pos.line.saturating_sub(1))
                .map(str::len)
                .sum::<usize>();
            let byte = start
                + source[start..]
                    .chars()
                    .take(pos.column)
                    .map(char::len_utf8)
                    .sum::<usize>();
            if let Some(path) = &external {
                Error {
                    file: Some(path.clone()),
                    offset: byte,
                    message: e.to_string(),
                }
            } else {
                Error::new(at + byte, e.to_string())
            }
        })?;
        let mut m = Self {
            source,
            external,
            offset: at,
            init: false,
            reads: BTreeMap::new(),
            actions: BTreeMap::new(),
            projections: vec![],
            guard: None,
        };
        let mut found = false;
        for item in &file.items {
            match item {
                Item::Struct(s) if s.ident == "State" && !conditional(&s.attrs) => {
                    found = true;
                    for f in &s.fields {
                        if let (Some(name), Some(ty)) = (&f.ident, scalar(&f.ty))
                            && !conditional(&f.attrs)
                        {
                            m.read(name.to_string(), ty, format!("self.0.{name}"))?;
                        }
                    }
                }
                Item::Type(t) if t.ident == "State" && !conditional(&t.attrs) => {
                    found = true;
                    if let Some(ty) = scalar(&t.ty) {
                        m.read("state".into(), ty, "self.0".into())?
                    }
                }
                Item::Enum(e) if e.ident == "State" => found = true,
                Item::Fn(f) if !conditional(&f.attrs) => m.function(&f.sig, false)?,
                Item::Impl(i)
                    if state(&i.self_ty) && i.trait_.is_none() && !conditional(&i.attrs) =>
                {
                    for member in &i.items {
                        if let syn::ImplItem::Fn(f) = member
                            && !conditional(&f.attrs)
                        {
                            m.function(&f.sig, true)?
                        }
                    }
                }
                _ => {}
            }
        }
        if !found {
            return Err(err(
                "Declare type State, struct State or enum State in the Rust module",
            ));
        }
        Ok(m)
    }
    fn read(&mut self, name: String, ty: Type, code: String) -> Result<()> {
        if self.reads.insert(name.clone(), (ty, code)).is_some() {
            return Err(Error::new(
                self.offset,
                format!("Ambiguous Rust binding {name}"),
            ));
        }
        Ok(())
    }
    fn function(&mut self, s: &Signature, method: bool) -> Result<()> {
        let name = s.ident.to_string();
        if !method && name == "init" {
            self.init = true;
            return Ok(());
        }
        if !s.generics.params.is_empty() || s.asyncness.is_some() || s.unsafety.is_some() {
            return Ok(());
        }
        let mutable = match s.inputs.iter().collect::<Vec<_>>().as_slice() {
            [FnArg::Receiver(r)] if method && r.reference.is_some() => r.mutability.is_some(),
            [FnArg::Typed(p)] if !method => match &*p.ty {
                syn::Type::Reference(r) if state(&r.elem) => r.mutability.is_some(),
                _ => return Ok(()),
            },
            [] if !method && matches!(s.output, ReturnType::Default) => false,
            _ => return Ok(()),
        };
        let call = if method {
            format!("self.0.{name}()")
        } else if s.inputs.is_empty() {
            format!("{name}()")
        } else if mutable {
            format!("{name}(&mut self.0)")
        } else {
            format!("{name}(&self.0)")
        };
        match &s.output {
            ReturnType::Type(_, ty) if !mutable && scalar(ty).is_some() => {
                self.read(name, scalar(ty).unwrap(), call)?
            }
            out if matches!(out, ReturnType::Default)
                || matches!(out,ReturnType::Type(_,ty) if matches!(&**ty,syn::Type::Tuple(t) if t.elems.is_empty())) =>
            {
                let existing = self.actions.insert(name.clone(), call);
                if existing.is_some() {
                    return Err(Error::new(
                        self.offset,
                        format!("Ambiguous Rust action {name}"),
                    ));
                }
            }
            _ => {}
        }
        Ok(())
    }
}

impl Module {
    pub(crate) fn expression(
        &self,
        e: &oxc_ast::ast::Expression<'_>,
        at: usize,
        depth: u8,
    ) -> Result<Expr> {
        use oxc_ast::ast::Expression as E;
        use oxc_span::GetSpan;
        use ruvue_view::{Op, Scalar};
        let pos = at + e.span().start as usize;
        let unsupported = || {
            Error::new(
                pos,
                "Unsupported native view expression. Use a Rust getter or a named event handler",
            )
        };
        if depth > 36 {
            return Err(unsupported());
        }
        let sub = |x| self.expression(x, at, depth + 1).map(Box::new);
        let read = |name: &str| {
            self.reads
                .keys()
                .position(|k| k == name)
                .map(Expr::Read)
                .ok_or_else(|| Error::new(pos, format!("Unknown Rust view field or getter {name}")))
        };
        let op = |key: &str| {
            Ok(match key {
                "+" => Op::Add,
                "-" => Op::Sub,
                "*" => Op::Mul,
                "/" => Op::Div,
                "%" => Op::Rem,
                "<" => Op::Lt,
                ">" => Op::Gt,
                "<=" => Op::Le,
                ">=" => Op::Ge,
                "==" | "===" => Op::Eq,
                "!=" | "!==" => Op::Ne,
                "&&" => Op::And,
                "||" => Op::Or,
                _ => return Err(unsupported()),
            })
        };
        Ok(match e {
            E::ParenthesizedExpression(x) => *sub(&x.expression)?,
            E::Identifier(i) => read(i.name.as_str())?,
            E::StaticMemberExpression(m) if matches!(&m.object,E::Identifier(id) if id.name=="state") => {
                read(m.property.name.as_str())?
            }
            E::BooleanLiteral(x) => Expr::Const(Scalar::Bool(x.value)),
            E::NumericLiteral(x) if (x.value as i32) as f64 == x.value => {
                Expr::Const(Scalar::Int(x.value as i32))
            }
            E::StringLiteral(x) => Expr::Const(Scalar::String(
                x.value.as_str().ok_or_else(unsupported)?.into(),
            )),
            E::UnaryExpression(x) if x.operator.as_str() == "!" => Expr::Not(sub(&x.argument)?),
            E::UnaryExpression(x) if x.operator.as_str() == "-" => Expr::Binary(
                Op::Sub,
                Box::new(Expr::Const(Scalar::Int(0))),
                sub(&x.argument)?,
            ),
            E::BinaryExpression(x) => {
                Expr::Binary(op(x.operator.as_str())?, sub(&x.left)?, sub(&x.right)?)
            }
            E::LogicalExpression(x) => {
                Expr::Binary(op(x.operator.as_str())?, sub(&x.left)?, sub(&x.right)?)
            }
            E::ConditionalExpression(x) => {
                Expr::Choose(sub(&x.test)?, sub(&x.consequent)?, sub(&x.alternate)?)
            }
            _ => return Err(unsupported()),
        })
    }
    pub(crate) fn project(
        &mut self,
        setup: &mut Setup,
        mut expr: Expr,
        kind: ValueType,
        at: usize,
    ) -> Result<String> {
        let fields = self.reads.values().map(|(ty, _)| *ty).collect::<Vec<_>>();
        let ty = expr.ty(&fields).map_err(|e| Error::new(at, e))?;
        match (&kind, ty) {
            (ValueType::String, Type::String)
            | (ValueType::Bool, Type::Bool)
            | (ValueType::Int | ValueType::Float, Type::Int) => {}
            (ValueType::String, _) => expr = Expr::Text(vec![expr]),
            _ => {
                return Err(Error::new(
                    at,
                    format!("Expected {kind:?} but found {ty:?}"),
                ));
            }
        }
        let slot = format!("rvView{}", self.projections.len());
        self.projections.push((
            kind.clone(),
            Projection {
                guard: self.guard,
                expr,
            },
        ));
        setup.interface.properties.insert(
            slot.clone(),
            Property {
                ty: kind,
                access: Access::Computed,
                required: false,
            },
        );
        Ok(slot)
    }
}

// Vue-style conditional siblings share a chain. Keep tests short-circuited
// and cache getter reads once per settlement.
pub(crate) fn branches(root: &mut UiNode) -> Result<()> {
    let mut previous = None;
    for node in &mut root.children {
        if node
            .raw_text
            .as_deref()
            .is_some_and(|s| s.trim().is_empty())
        {
            continue;
        }
        let alt = node
            .attributes
            .iter_mut()
            .find(|a| matches!(a.spelling.as_str(), "v-else" | "v-else-if"));
        if let Some(a) = alt {
            let Some(test) = previous.take() else {
                return Err(Error::new(
                    a.byte,
                    "Expected v-if or v-else-if immediately before this branch",
                ));
            };
            if !matches!(node.flow, Flow::Always)
                || node.root
                || a.spelling == "v-else" && !a.value.is_empty()
            {
                return Err(Error::new(a.byte, "Invalid conditional branch"));
            }
            let expr = if a.spelling == "v-else-if" {
                previous = Some(format!("({test}) || ({})", a.value));
                format!("!({test}) && ({})", a.value)
            } else {
                format!("!({test})")
            };
            a.name = "v-if".into();
            a.spelling = a.name.clone();
            a.role = Role::Condition;
            a.value = expr.clone();
            node.flow = Flow::If(expr);
            node.conditional = true;
        } else {
            previous = match &node.flow {
                Flow::If(e) => Some(e.clone()),
                _ => None,
            };
        }
        branches(node)?;
    }
    Ok(())
}

impl Module {
    pub fn marker(&self, path: &Path) -> String {
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| syn::parse_str::<syn::Ident>(s).is_ok())
            .unwrap_or("Root");
        format!("#[allow(non_camel_case_types)] pub mod views {{ pub struct {name}; }}\n")
    }
    pub fn catalog(&self) -> String {
        let fields = self
            .reads
            .iter()
            .map(|(name, (ty, _))| format!("{name}:{ty:?}"))
            .collect::<Vec<_>>();
        let actions = self.actions.keys().collect::<Vec<_>>();
        format!("{fields:?}/{actions:?}")
    }
}
