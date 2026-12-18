//! Lower native template expressions into worker-side bindings before component expansion.
use super::*;
use oxc_allocator::Allocator;
use oxc_ast::ast::*;
use oxc_ast_visit::Visit;
use oxc_span::{GetSpan, SourceType};
use std::fmt::Write;

fn ident(s: &str) -> bool {
    s.starts_with(|c: char| c == '_' || c.is_ascii_alphabetic())
        && s.chars().all(|c| c == '_' || c.is_ascii_alphanumeric())
}
fn parse<'a>(arena: &'a Allocator, src: &'a str, at: usize) -> Result<Expression<'a>> {
    oxc_parser::Parser::new(arena, src, SourceType::mjs())
        .parse_expression()
        .map_err(|_| Error::new(at, "Expected one JavaScript expression"))
}

struct Rewrite<'s> {
    setup: &'s Setup,
    src: &'s str,
    at: usize,
    edits: Vec<(usize, usize, String)>,
    error: Option<Error>,
    event: bool,
}
impl<'a> Visit<'a> for Rewrite<'_> {
    fn visit_identifier_reference(&mut self, node: &IdentifierReference<'a>) {
        let key = node.name.as_str();
        let start = node.span.start as usize;
        let end = node.span.end as usize;
        let value = if let Some(p) = self.setup.interface.properties.get(key) {
            if p.access == Access::Input
                && let Some(obj) = &self.setup.props_name
            {
                format!("{obj}.{key}")
            } else if self.setup.ids.contains(key) || self.src[end..].starts_with(".value") {
                return;
            } else {
                format!("{key}.value")
            }
        } else if self.setup.template_refs.contains_key(key) {
            format!("{key}.value")
        } else if self.setup.functions.contains_key(key)
            || self.setup.props_name.as_deref() == Some(key)
            || self.setup.emitter.as_deref() == Some(key)
            || matches!(
                key,
                "Math"
                    | "Number"
                    | "String"
                    | "Boolean"
                    | "JSON"
                    | "Array"
                    | "Object"
                    | "undefined"
                    | "NaN"
                    | "Infinity"
            )
            || self.event && key == "$event"
        {
            return;
        } else {
            self.error = Some(Error::new(
                self.at,
                format!("Unknown template identifier {key}"),
            ));
            return;
        };
        self.edits.push((start, end, value));
    }
    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {
        self.error = Some(Error::new(self.at, "Declare closures in script setup"))
    }
    fn visit_assignment_expression(&mut self, n: &AssignmentExpression<'a>) {
        if !self.event {
            self.error = Some(Error::new(self.at, "Assignments require an event handler"))
        } else {
            oxc_ast_visit::walk::walk_assignment_expression(self, n)
        }
    }
    fn visit_update_expression(&mut self, n: &UpdateExpression<'a>) {
        if !self.event {
            self.error = Some(Error::new(self.at, "Updates require an event handler"))
        } else {
            oxc_ast_visit::walk::walk_update_expression(self, n)
        }
    }
}
struct Pass<'s> {
    setup: &'s mut Setup,
    lookup: &'s mut dyn FnMut(&str, &str) -> Option<ValueType>,
    serial: usize,
}
impl Pass<'_> {
    // A slot exists per call site. Preserve simple presence tests for
    // component expansion instead of emitting a worker-side JS expression.
    fn condition(&mut self, src: &str, at: usize) -> Result<String> {
        let src = src.trim();
        let test = src
            .strip_prefix("!!")
            .or_else(|| src.strip_prefix('!'))
            .unwrap_or(src);
        if test.trim_start().strip_prefix("$slots.").is_some_and(ident) {
            return Ok(src.into());
        }
        self.expression(src, at, Some(ValueType::Bool))
    }
    fn expression(&mut self, src: &str, at: usize, kind: Option<ValueType>) -> Result<String> {
        let src = src.trim();
        if ident(src) && !matches!(src, "true" | "false" | "null" | "undefined") {
            return Ok(src.into());
        }
        if kind.is_some()
            && src.split_once('.').is_some_and(|(a, b)| {
                ident(a)
                    && ident(b)
                    && !self.setup.template_refs.contains_key(a)
                    && !self.setup.interface.properties.contains_key(a)
            })
        {
            return Ok(src.into());
        }
        let arena = Allocator::default();
        let expr = parse(&arena, src, at)?;
        let mut rewrite = Rewrite {
            setup: self.setup,
            src,
            at,
            edits: vec![],
            error: None,
            event: kind.is_none(),
        };
        rewrite.visit_expression(&expr);
        if let Some(err) = rewrite.error {
            return Err(err);
        }
        let mut code = src.to_string();
        for (start, end, value) in rewrite.edits.into_iter().rev() {
            code.replace_range(start..end, &value)
        }
        self.serial += 1;
        let key = format!("__rvExpr{}", self.serial);
        if self.setup.interface.properties.contains_key(&key)
            || self.setup.functions.contains_key(&key)
        {
            return Err(Error::new(at, "Reserved template binding name"));
        }
        if let Some(ty) = kind {
            let body = if ty == ValueType::Bool {
                format!("Boolean(({code}))")
            } else if matches!(ty, ValueType::Int | ValueType::Float) {
                format!("({code})")
            } else {
                format!("String(({code}) ?? '')")
            };
            self.setup.derived.insert(key.clone());
            self.setup.interface.properties.insert(
                key.clone(),
                Property {
                    ty,
                    access: Access::Computed,
                    required: false,
                },
            );
            writeln!(
                self.setup.code,
                "\n;const {key}=__rv.computed({key:?},()=>{body});"
            )
            .unwrap();
        } else {
            writeln!(
                self.setup.code,
                "\n;function {key}($event){{return ({code});}}"
            )
            .unwrap();
            self.setup.functions.insert(key.clone(), vec![]);
        }
        Ok(key)
    }
}

fn css_key(name: &str) -> String {
    let mut result = String::new();
    for c in name.chars() {
        if c.is_ascii_uppercase() {
            result.push('-')
        }
        result.push(c.to_ascii_lowercase());
    }
    if result == "background-color" {
        return "background".into();
    }
    result
}

fn pairs(
    expr: &Expression<'_>,
    src: &str,
    at: usize,
    class: bool,
    items: &mut BTreeMap<String, String>,
) -> Result<()> {
    let bad = || {
        Error::new(
            at,
            "Use class or style objects with static keys, or arrays of those objects",
        )
    };
    match expr {
        Expression::ConditionalExpression(choice) if class => {
            let test = choice.test.span().source_text(src);
            for (cond, expr) in [(true, &choice.consequent), (false, &choice.alternate)] {
                let mut branch = BTreeMap::new();
                pairs(expr, src, at, true, &mut branch)?;
                for (key, code) in branch {
                    let guard = if cond {
                        format!("({test})")
                    } else {
                        format!("!({test})")
                    };
                    let previous = items.remove(&key).unwrap_or_else(|| "false".into());
                    items.insert(key, format!("({previous}) || ({guard} && ({code}))"));
                }
            }
        }
        Expression::ArrayExpression(array) => {
            for e in &array.elements {
                pairs(e.as_expression().ok_or_else(bad)?, src, at, class, items)?
            }
        }
        Expression::StringLiteral(s) if class => {
            for key in s.value.as_str().ok_or_else(bad)?.split_whitespace() {
                items.insert(key.into(), "true".into());
            }
        }
        Expression::ObjectExpression(obj) => {
            let mut keys = BTreeSet::new();
            for p in &obj.properties {
                let ObjectPropertyKind::ObjectProperty(p) = p else {
                    return Err(bad());
                };
                let key = match &p.key {
                    PropertyKey::StaticIdentifier(id) => id.name.as_str(),
                    PropertyKey::StaticStringLiteral(s) => s.value.as_str().ok_or_else(bad)?,
                    _ => return Err(bad()),
                };
                if key.is_empty()
                    || !key
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
                {
                    return Err(bad());
                }
                let key = if class { key.into() } else { css_key(key) };
                if !keys.insert(key.clone()) {
                    return Err(Error::new(at, format!("Duplicate binding key {key}")));
                }
                let code = p.value.span().source_text(src).to_owned();
                if class && let Some(prev) = items.get(&key) {
                    items.insert(key, format!("({prev}) || ({code})"));
                } else {
                    items.insert(key, code);
                }
            }
        }
        _ => return Err(bad()),
    }
    Ok(())
}

impl Pass<'_> {
    fn visit(&mut self, n: &mut UiNode) -> Result<()> {
        if let Some(text) = n.raw_text.as_deref().map(str::trim)
            && text.contains("{{")
            && (!text.starts_with("{{") || !text.ends_with("}}") || text.matches("{{").count() > 1)
        {
            let mut tail = text;
            let mut parts = vec![];
            while let Some((prefix, rest)) = tail.split_once("{{") {
                let (expr, after) = rest
                    .split_once("}}")
                    .ok_or_else(|| Error::new(n.byte, "Unclosed interpolation"))?;
                parts.push(format!("{prefix:?}+String(({}) ?? '')", expr.trim()));
                tail = after;
            }
            parts.push(format!("{tail:?}"));
            n.content = Some(Content::Interpolation(parts.join("+")));
        }
        if let Some(Content::Interpolation(value)) = &mut n.content {
            *value = self.expression(value, n.byte, Some(ValueType::String))?;
        }
        let checkbox = n
            .attributes
            .iter()
            .any(|a| a.name == "role" && a.value == "checkbox");
        let mut attrs = BTreeSet::new();
        for a in &mut n.attributes {
            if a.name == "aria-label" && matches!(a.role, Role::Literal | Role::Binding) {
                a.name = "accessible-label".into();
                a.spelling = if a.role == Role::Binding {
                    ":accessible-label"
                } else {
                    "accessible-label"
                }
                .into();
            }
            let id = if a.name == "accessible-label" {
                "accessible-label"
            } else {
                &a.spelling
            };
            if !attrs.insert(id.to_string()) {
                return Err(Error::new(a.byte, format!("Duplicate attribute {id}")));
            }
            match a.role {
                Role::Class | Role::Style => {
                    let class = a.role == Role::Class;
                    let mut entries = BTreeMap::new();
                    let arena = Allocator::default();
                    pairs(
                        &parse(&arena, &a.value, a.byte)?,
                        &a.value,
                        a.byte,
                        class,
                        &mut entries,
                    )?;
                    let mut fields = Vec::new();
                    for (key, src) in entries {
                        let field = if class {
                            self.condition(&src, a.byte)?
                        } else {
                            self.expression(&src, a.byte, Some(ValueType::String))?
                        };
                        fields.push(format!("{key}:{field}"));
                    }
                    a.value = format!("{{{}}}", fields.join(","));
                }
                Role::Event => a.value = self.expression(&a.value, a.byte, None)?,
                Role::Condition => {
                    a.value = self.condition(&a.value, a.byte)?;
                    n.flow = Flow::If(a.value.clone());
                }
                Role::Literal if a.name == "v-show" => {
                    if n.root || n.tag == "dialog" {
                        return Err(Error::new(a.byte, "v-show requires a non-window view"));
                    }
                    a.role = Role::Binding;
                    a.value = self.expression(&a.value, a.byte, Some(ValueType::Bool))?;
                }
                Role::Binding
                    if matches!(
                        a.name.as_str(),
                        "tabindex" | "aria-valuemin" | "aria-valuemax" | "aria-valuenow"
                    ) && a.value.trim().parse::<f64>().is_ok_and(f64::is_finite) =>
                {
                    a.role = Role::Literal;
                    a.value = a.value.trim().to_string();
                    a.spelling = a.name.clone();
                }
                Role::Binding
                    if a.name != "key"
                        && !(a.name == "disabled"
                            && matches!(a.value.as_str(), "true" | "false")) =>
                {
                    // Preserve quoted ARIA tokens. JavaScript truthiness would make both
                    // 'false' and 'mixed' true before the native role can validate them.
                    if matches!(
                        a.name.as_str(),
                        "aria-checked"
                            | "aria-selected"
                            | "aria-orientation"
                            | "aria-expanded"
                            | "aria-disabled"
                            | "aria-controls"
                            | "aria-required"
                            | "aria-invalid"
                            | "aria-labelledby"
                            | "aria-describedby"
                            | "aria-haspopup"
                    ) && a.value.trim().starts_with(['\'', '"'])
                        && let Expression::StringLiteral(s) =
                            parse(&Allocator::default(), &a.value, a.byte)?
                        && let Some(value) = s.value.as_str()
                    {
                        a.role = Role::Literal;
                        a.value = value.to_string();
                        a.spelling = a.name.clone();
                        continue;
                    }
                    let ty = match a.name.as_str() {
                        "text" | "accessible-label" | "aria-valuetext" | "placeholder" => {
                            Some(ValueType::String)
                        }
                        "id" | "for" | "aria-orientation" | "aria-controls" | "aria-labelledby"
                        | "aria-describedby" => Some(ValueType::String),
                        "tabindex" => Some(ValueType::Int),
                        "aria-valuemin" | "aria-valuemax" | "aria-valuenow" => {
                            Some(ValueType::Float)
                        }
                        // A boolean coercion would silently convert "mixed" to true.
                        "aria-checked" if checkbox => Some(ValueType::String),
                        "disabled" | "aria-disabled" | "aria-expanded" | "aria-selected"
                        | "aria-checked" | "aria-invalid" | "readonly" | "aria-required" => {
                            Some(ValueType::Bool)
                        }
                        "required" if matches!(n.tag.as_str(), "input" | "textarea") => {
                            Some(ValueType::Bool)
                        }
                        _ if !ident(a.value.trim())
                            && !a
                                .value
                                .split_once('.')
                                .is_some_and(|(x, y)| ident(x) && ident(y)) =>
                        {
                            (self.lookup)(&n.tag, &a.name)
                        }
                        _ => None,
                    };
                    if let Some(ty) = ty {
                        a.value = self.expression(&a.value, a.byte, Some(ty))?;
                    }
                }
                _ => {}
            }
        }
        for child in &mut n.children {
            self.visit(child)?
        }
        Ok(())
    }
}
pub fn lower_bindings(
    c: &mut Component,
    mut lookup: impl FnMut(&str, &str) -> Option<ValueType>,
) -> Result<()> {
    Pass {
        setup: &mut c.setup,
        lookup: &mut lookup,
        serial: 0,
    }
    .visit(&mut c.root)
}
