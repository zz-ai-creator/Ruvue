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

/// A homogeneous boolean chain with static slot tests and at most one live field.
pub fn slot_condition(src: &str) -> Option<(Option<&str>, &'static str, Vec<&str>)> {
    if !src.contains("$slots.") {
        return None;
    }
    let op = if src.contains("||") {
        "||"
    } else if src.contains("&&") {
        "&&"
    } else {
        return None;
    };
    let mut field = None;
    let mut slots = Vec::new();
    for term in src.split(op).map(str::trim) {
        let bare = term
            .strip_prefix("!!")
            .or_else(|| term.strip_prefix('!'))
            .unwrap_or(term)
            .trim_start();
        if bare.strip_prefix("$slots.").is_some_and(ident) {
            slots.push(term);
        } else if ident(bare)
            && !matches!(bare, "true" | "false" | "null" | "undefined")
            && field.is_none()
        {
            field = Some(term);
        } else {
            return None;
        }
    }
    (!slots.is_empty()).then_some((field, op, slots))
}

fn parse<'a>(arena: &'a Allocator, src: &'a str, at: usize) -> Result<Expression<'a>> {
    oxc_parser::Parser::new(arena, src, SourceType::mjs())
        .parse_expression()
        .map_err(|_| Error::new(at, "Expected one JavaScript expression"))
}

fn surface_value(expr: &Expression<'_>, setup: &Setup, at: usize) -> Result<String> {
    match expr {
        Expression::Identifier(id)
            if setup.constants.contains(id.name.as_str())
                && !setup.interface.properties.contains_key(id.name.as_str()) =>
        {
            Ok(id.name.to_string())
        }
        Expression::NullLiteral(_) => Ok("null".into()),
        Expression::ConditionalExpression(c) => {
            if let Expression::Identifier(flag) = &c.test
                && setup
                    .interface
                    .properties
                    .get(flag.name.as_str())
                    .is_some_and(|p| p.ty == ValueType::Bool && p.access != Access::Input)
            {
                let yes = surface_value(&c.consequent, setup, at)?;
                let no = surface_value(&c.alternate, setup, at)?;
                Ok(format!("({}.value ? {yes} : {no})", flag.name))
            } else {
                Err(Error::new(at, "Select surfaces with a boolean ref"))
            }
        }
        _ => Err(Error::new(
            at,
            "Bind a named SurfaceSource created once in setup",
        )),
    }
}

struct RowScope {
    // Row-dependent expressions share one projection for this keyed loop.
    columns: std::cell::RefCell<Vec<String>>,
    item: String,
    source: String,
    key: String,
}

struct Rewrite<'s> {
    setup: &'s Setup,
    src: &'s str,
    at: usize,
    edits: Vec<(usize, usize, String)>,
    error: Option<Error>,
    event: bool,
    row: Option<&'s RowScope>,
    uses_row: bool,
}
impl<'a> Visit<'a> for Rewrite<'_> {
    fn visit_identifier_reference(&mut self, node: &IdentifierReference<'a>) {
        let key = node.name.as_str();
        if self.row.is_some_and(|row| row.item == key) {
            self.uses_row = true;
            return;
        }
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
    rust: Option<&'s mut rust::Module>,
    setup: &'s mut Setup,
    lookup: &'s mut dyn FnMut(&str, &str) -> Option<ValueType>,
    serial: usize,
    styles: &'s mut Vec<StyleRule>,
}
impl Pass<'_> {
    // A slot exists per call site. Preserve simple presence tests for
    // component expansion instead of emitting a worker-side JS expression.
    fn condition(&mut self, src: &str, at: usize) -> Result<String> {
        let src = src.trim();
        if let Some((field, op, slots)) = slot_condition(src) {
            let tests = slots.join(&format!(" {op} "));
            return match field {
                Some(field) => {
                    let binding = self.expression(field, at, Some(ValueType::Bool))?;
                    Ok(format!("{binding} {op} {tests}"))
                }
                None => Ok(tests),
            };
        }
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
        self.scoped_expression(src, at, kind, None, false)
    }
    fn scoped_expression(
        &mut self,
        src: &str,
        at: usize,
        kind: Option<ValueType>,
        row: Option<&RowScope>,
        editor: bool,
    ) -> Result<String> {
        let src = src.trim();
        if let Some(module) = self.rust.as_deref_mut() {
            let Some(kind) = kind else {
                let name = src.strip_suffix("()").unwrap_or(src).trim();
                if module.actions.contains_key(name) {
                    return Ok(name.to_owned());
                }
                return Err(Error::new(
                    at,
                    format!("Expected a registered Rust action, found {src}"),
                ));
            };
            let arena = Allocator::default();
            let expr = parse(&arena, src, at)?;
            let expr = module.expression(&expr, at, 0)?;
            return module.project(self.setup, expr, kind, at);
        }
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
            row,
            uses_row: false,
        };
        rewrite.visit_expression(&expr);
        if let Some(err) = rewrite.error {
            return Err(err);
        }
        let row = row.filter(|_| rewrite.uses_row);
        let mut code = src.to_string();
        for (start, end, value) in rewrite.edits.into_iter().rev() {
            code.replace_range(start..end, &value)
        }
        self.serial += 1;
        let key = if row.is_some() {
            format!("__rvRowExpr{}", self.serial)
        } else {
            format!("__rvExpr{}", self.serial)
        };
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
            if let Some(row) = row {
                row.columns.borrow_mut().push(format!("{key}:{body}"));
                return Ok(format!("{}.{key}", row.item));
            }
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
                "\n;const {key}=__rv.computed({key:?},()=>{body}{});",
                if editor { ",false,true" } else { "" }
            )
            .unwrap();
        } else {
            if let Some(RowScope {
                item,
                source,
                key: field,
                ..
            }) = row
            {
                // Native events carry a string key. Resolve the current object on
                // the worker so replaced rows retain their original field types.
                // Declared component events pass their payload separately.
                let source = self.row_source(source);
                let body = format!(
                    "(__rvKey,$event)=>{{for(const __rvRow of {source}){{if(String(__rvRow[{field:?}])===__rvKey)return (({item})=>({code}))(__rvRow);}}}}"
                );
                parse(&arena, &body, at)?;
                writeln!(
                    self.setup.code,
                    "\n;function {key}(id){{return {key}.__rvRow(id,id);}}\n{key}.__rvRow={body};"
                )
                .unwrap();
            } else {
                writeln!(
                    self.setup.code,
                    "\n;function {key}($event){{return ({code});}}"
                )
                .unwrap();
            }
            self.setup.functions.insert(key.clone(), vec![]);
        }
        Ok(key)
    }
}

fn css_key(name: &str) -> String {
    if name.starts_with("--") {
        return name.into();
    }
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

fn literal_options(expr: &Expression<'_>, src: &str, guard: &str) -> Option<Vec<(String, String)>> {
    match expr {
        Expression::ParenthesizedExpression(e) => literal_options(&e.expression, src, guard),
        Expression::NullLiteral(_) => Some(vec![]),
        Expression::StringLiteral(s) => Some(vec![(s.value.as_str()?.into(), guard.into())]),
        Expression::NumericLiteral(n) => Some(vec![(n.value.to_string(), guard.into())]),
        Expression::ConditionalExpression(c) => {
            let test = c.test.span().source_text(src);
            let mut result =
                literal_options(&c.consequent, src, &format!("({guard}) && ({test})"))?;
            result.extend(literal_options(
                &c.alternate,
                src,
                &format!("({guard}) && !({test})"),
            )?);
            Some(result)
        }
        _ => None,
    }
}
fn pairs(
    expr: &Expression<'_>,
    src: &str,
    at: usize,
    class: bool,
    styles: &[StyleRule],
    items: &mut BTreeMap<String, String>,
) -> Result<()> {
    let bad = || {
        Error::new(
            at,
            "Use class or style objects with static keys, or arrays of those objects",
        )
    };
    match expr {
        Expression::ConditionalExpression(choice) => {
            let test = choice.test.span().source_text(src);
            for (cond, expr) in [(true, &choice.consequent), (false, &choice.alternate)] {
                let mut branch = BTreeMap::new();
                pairs(expr, src, at, class, styles, &mut branch)?;
                for (key, code) in branch {
                    let guard = if cond {
                        format!("({test})")
                    } else {
                        format!("!({test})")
                    };
                    if !class {
                        let previous = items.remove(&key).unwrap_or_else(|| "null".into());
                        items.insert(key, format!("{guard} ? ({code}) : ({previous})"));
                        continue;
                    }
                    let previous = items.remove(&key).unwrap_or_else(|| "false".into());
                    items.insert(key, format!("({previous}) || ({guard} && ({code}))"));
                }
            }
        }
        Expression::ArrayExpression(array) => {
            for e in &array.elements {
                pairs(
                    e.as_expression().ok_or_else(bad)?,
                    src,
                    at,
                    class,
                    styles,
                    items,
                )?
            }
        }
        Expression::NullLiteral(_) => {}
        Expression::Identifier(_) | Expression::StaticMemberExpression(_) => {
            let path = expr.span().source_text(src);
            if class {
                let names = styles
                    .iter()
                    .filter(|r| !r.default_rule)
                    .flat_map(|r| r.class.split_whitespace())
                    .flat_map(|v| {
                        v.trim_end_matches('>')
                            .split(':')
                            .next()
                            .unwrap()
                            .split('.')
                    })
                    .filter(|s| !s.starts_with(['!', '@']))
                    .collect::<BTreeSet<_>>();
                for atom in names {
                    let previous = items.remove(atom).unwrap_or_else(|| "false".into());
                    items.insert(atom.into(),format!("({previous}) || String(({path}) ?? '').split(/\\s+/).includes({atom:?})"));
                }
            } else {
                items.insert("$css".into(), path.into());
            }
        }
        Expression::StringLiteral(s) if !class => {
            let styles = css::parse(
                &format!(".inline{{{}}}", s.value.as_str().ok_or_else(bad)?),
                at,
            )?;
            if styles.len() != 1 {
                return Err(bad());
            }
            for d in &styles[0].values {
                let priority = if d.important { " !important" } else { "" };
                items.insert(
                    css_key(&d.name),
                    format!("{:?}", format!("{}{priority}", d.source)),
                );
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
                if !class
                    && matches!(
                        p.value,
                        Expression::BooleanLiteral(_)
                            | Expression::ArrayExpression(_)
                            | Expression::ObjectExpression(_)
                    )
                {
                    return Err(bad());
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
    fn row_source(&self, source: &str) -> String {
        if let Some(obj) = &self.setup.props_name
            && self
                .setup
                .interface
                .properties
                .get(source)
                .is_some_and(|p| p.access == Access::Input)
        {
            return format!("{obj}.{source}");
        }
        format!("{source}.value")
    }

    fn visit(&mut self, n: &mut UiNode, outer: Option<&RowScope>) -> Result<()> {
        let local = match &n.flow {
            Flow::For { item, source, .. } if ident(item) && ident(source) => n
                .attributes
                .iter()
                .find(|a| a.role == Role::Binding && a.name == "key")
                .and_then(|a| a.value.trim().split_once('.'))
                .filter(|(alias, field)| *alias == item && ident(field))
                .map(|(_, field)| RowScope {
                    columns: Default::default(),
                    item: item.clone(),
                    source: source.clone(),
                    key: field.into(),
                }),
            _ => None,
        };
        let row = local.as_ref().or(outer);
        if let Some(module) = self.rust.as_deref_mut() {
            if let Some(text) = n
                .raw_text
                .as_deref()
                .map(str::trim)
                .filter(|s| s.contains("{{"))
            {
                let mut tail = text;
                let mut parts = Vec::new();
                while let Some((prefix, rest)) = tail.split_once("{{") {
                    let at = n.byte + text.len() - rest.len();
                    let (expr, next) = rest
                        .split_once("}}")
                        .ok_or_else(|| Error::new(at, "Unclosed interpolation"))?;
                    if !prefix.is_empty() {
                        parts.push(ruvue_view::Expr::Const(ruvue_view::Scalar::String(
                            prefix.to_owned(),
                        )))
                    }
                    let arena = Allocator::default();
                    let expr = parse(&arena, expr, at)?;
                    parts.push(module.expression(&expr, at, 0)?);
                    tail = next;
                }
                if !tail.is_empty() {
                    parts.push(ruvue_view::Expr::Const(ruvue_view::Scalar::String(
                        tail.to_owned(),
                    )))
                }
                n.content = Some(Content::Interpolation(module.project(
                    self.setup,
                    ruvue_view::Expr::Text(parts),
                    ValueType::String,
                    n.byte,
                )?));
            }
            if n.attributes.iter().any(|a| {
                matches!(
                    a.role,
                    Role::Repeat | Role::Model | Role::Reference | Role::Translation
                )
            }) {
                return Err(Error::new(
                    n.byte,
                    "Rust view requires read-only bindings and named actions at this stage",
                ));
            }
        } else {
            if let Some(text) = n.raw_text.as_deref().map(str::trim)
                && text.contains("{{")
                && (!text.starts_with("{{")
                    || !text.ends_with("}}")
                    || text.matches("{{").count() > 1)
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
        }
        let outer_guard = self.rust.as_ref().and_then(|m| m.guard);
        if self.rust.is_some() {
            // Lower the condition before all other bindings on this node.
            n.attributes.sort_by_key(|a| a.role != Role::Condition);
        }
        let spin = n.tag == "input"
            && n.attributes
                .iter()
                .any(|a| a.name == "role" && a.value == "spinbutton");
        let controlled_editor = n
            .attributes
            .iter()
            .any(|a| a.role == Role::Event && a.name == "input");
        let tab = n
            .attributes
            .iter()
            .any(|a| a.name == "role" && a.value == "tab");
        let checkbox = n
            .attributes
            .iter()
            .any(|a| a.name == "role" && a.value == "checkbox");
        let mut extra = Vec::new();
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
                    let expr = parse(&arena, &a.value, a.byte)?;
                    pairs(&expr, &a.value, a.byte, class, self.styles, &mut entries)?;
                    let mut fields = Vec::new();
                    for (key, src) in entries {
                        if class && src == "true" {
                            let mut attr = a.clone();
                            attr.name = "class".into();
                            attr.role = Role::Literal;
                            attr.value = key;
                            extra.push(attr);
                            continue;
                        }
                        if !class && src == "null" {
                            continue;
                        }
                        if !class
                            && key != "$css"
                            && let Some(options) =
                                literal_options(&parse(&arena, &src, a.byte)?, &src, "true")
                        {
                            for (value, test) in options {
                                if value.is_empty() {
                                    continue;
                                }
                                let value = if value.parse::<f32>().is_ok()
                                    && !matches!(
                                        key.as_str(),
                                        "opacity"
                                            | "font-weight"
                                            | "flex-grow"
                                            | "flex-shrink"
                                            | "z-index"
                                    )
                                    && !key.starts_with("--")
                                {
                                    format!("{value}px")
                                } else {
                                    value
                                };
                                let class = format!("!rvBound{}", self.styles.len());
                                let mut rules =
                                    css::parse(&format!(".bound{{{key}:{value}}}"), a.byte)?;
                                if rules.len() != 1 {
                                    return Err(Error::new(a.byte, "Invalid bound declaration"));
                                }
                                rules[0].class = class.clone();
                                self.styles.extend(rules);
                                let mut attr = a.clone();
                                attr.name = "class".into();
                                if test == "true" {
                                    attr.role = Role::Literal;
                                    attr.value = class;
                                } else {
                                    let field = self.condition(&test, a.byte)?;
                                    attr.role = Role::Class;
                                    attr.value = format!("{{{class}:{field}}}");
                                }
                                extra.push(attr);
                            }
                            continue;
                        }

                        let field = if class {
                            self.condition(&src, a.byte)?
                        } else {
                            self.expression(&src, a.byte, Some(ValueType::String))?
                        };
                        fields.push(format!("{key}:{field}"));
                    }
                    a.value = format!("{{{}}}", fields.join(","));
                }
                Role::Event => {
                    if self.rust.is_some()
                        && matches!(a.name.as_str(), "layout" | "input" | "change")
                    {
                        return Err(Error::new(
                            a.byte,
                            "Rust handlers with event payloads are not supported yet",
                        ));
                    }
                    if a.name == "layout"
                        && matches!(n.tag.as_str(), "div" | "surface")
                        && !ident(a.value.trim())
                    {
                        return Err(Error::new(
                            a.byte,
                            "@layout requires a named script handler",
                        ));
                    }
                    a.value = self.scoped_expression(&a.value, a.byte, None, row, false)?;
                }
                Role::Condition => {
                    if let Some(m) = self.rust.as_deref_mut() {
                        let index = m.projections.len();
                        a.value = self.expression(&a.value, a.byte, Some(ValueType::Bool))?;
                        self.rust.as_deref_mut().unwrap().guard = Some(index);
                    } else {
                        a.value = self.condition(&a.value, a.byte)?;
                    }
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
                    if matches!(n.tag.as_str(), "input" | "textarea")
                        && a.name == "value"
                        && controlled_editor =>
                {
                    // Isolate tentative native edits from the caller's read-only source.
                    a.value = self.scoped_expression(
                        &format!("({})", a.value),
                        a.byte,
                        Some(ValueType::String),
                        None,
                        true,
                    )?;
                }
                Role::Binding if n.tag == "surface" && a.name == "source" => {
                    // Never evaluate a native factory on every layout update.
                    let arena = Allocator::default();
                    let expr = parse(&arena, a.value.trim(), a.byte)?;
                    let source = surface_value(&expr, self.setup, a.byte)?;
                    self.serial += 1;
                    let key = format!("__rvSurface{}", self.serial);
                    if self.setup.interface.properties.contains_key(&key) {
                        return Err(Error::new(a.byte, "Reserved surface binding name"));
                    }
                    self.setup.interface.properties.insert(
                        key.clone(),
                        Property {
                            ty: ValueType::Int,
                            access: Access::Computed,
                            required: false,
                        },
                    );
                    self.setup.derived.insert(key.clone());
                    writeln!(self.setup.code,"\n;const {key}=__rv.computed({key:?},()=>globalThis.__rvSurfaceId({source}));").unwrap();
                    a.value = key;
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
                            | "aria-current"
                            | "aria-pressed"
                            | "aria-expanded"
                            | "aria-disabled"
                            | "aria-controls"
                            | "aria-hidden"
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
                        "aria-current" | "id" | "for" | "aria-orientation" | "aria-controls"
                        | "aria-labelledby" | "aria-describedby" => Some(ValueType::String),
                        "tabindex" => Some(ValueType::Int),
                        // A missing numeric prop otherwise becomes zero in the native slot.
                        // Project it before transport, retaining an explicit zero.
                        "aria-valuemin" | "aria-valuemax" | "aria-valuenow"
                            if spin
                                && self
                                    .setup
                                    .interface
                                    .properties
                                    .get(a.value.trim())
                                    .is_some_and(|p| {
                                        p.access == Access::Input
                                            && !p.required
                                            && matches!(p.ty, ValueType::Int | ValueType::Float)
                                    }) =>
                        {
                            a.value = format!("({})", a.value);
                            Some(ValueType::String)
                        }
                        "aria-valuemin" | "aria-valuemax" | "aria-valuenow" => {
                            Some(ValueType::Float)
                        }
                        // A boolean coercion would silently convert "mixed" to true.
                        "aria-selected" if tab => Some(ValueType::String),
                        "aria-checked" if checkbox => Some(ValueType::String),
                        "disabled" | "aria-disabled" | "aria-pressed" | "aria-expanded"
                        | "aria-selected" | "aria-checked" | "aria-invalid" | "readonly"
                        | "aria-hidden" | "aria-required" => Some(ValueType::Bool),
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
                        a.value = self.scoped_expression(&a.value, a.byte, Some(ty), row, false)?;
                    }
                }
                _ => {}
            }
        }
        n.attributes
            .retain(|a| !matches!(a.role, Role::Class | Role::Style) || a.value != "{}");
        n.attributes.extend(extra);
        for child in &mut n.children {
            self.visit(child, row)?
        }
        if let Some(m) = self.rust.as_deref_mut() {
            m.guard = outer_guard;
        }
        if let Some(scope) = local
            && !scope.columns.borrow().is_empty()
            && let Flow::For { source, .. } = &mut n.flow
        {
            self.serial += 1;
            let key = format!("__rvProjectedRows{}", self.serial);
            if self.setup.interface.properties.contains_key(&key)
                || self.setup.functions.contains_key(&key)
            {
                return Err(Error::new(n.byte, "Reserved row projection name"));
            }
            let rows = self.row_source(source);
            let cols = scope.columns.into_inner().join(",");
            let item = scope.item;
            self.setup.derived.insert(key.clone());
            self.setup.interface.properties.insert(
                key.clone(),
                Property {
                    ty: ValueType::List(Box::new(ValueType::Inferred)),
                    access: Access::Computed,
                    required: false,
                },
            );
            writeln!(self.setup.code,"\n;const {key}=__rv.computed({key:?},()=>{rows}.map({item}=>({{...{item},{cols}}})));").unwrap();
            *source = key;
        }
        Ok(())
    }
}
pub fn lower_bindings(
    c: &mut Component,
    mut lookup: impl FnMut(&str, &str) -> Option<ValueType>,
) -> Result<()> {
    Pass {
        rust: c.rust.as_mut(),
        setup: &mut c.setup,
        lookup: &mut lookup,
        styles: &mut c.styles,
        serial: 0,
    }
    .visit(&mut c.root, None)
}
