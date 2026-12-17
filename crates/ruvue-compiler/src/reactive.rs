//! Checked, statically lowered subset of script setup.
use super::{
    Error, Props, Result, literal,
    modules::{Module, ident},
};
use std::{collections::BTreeMap, fmt::Write};

#[derive(Clone, Default)]
pub struct State {
    pub types: Props,
    pub modes: Props,
    pub declarations: Props,
    pub handlers: Props,
    pub returns: Props,
    pub events: BTreeMap<String, Vec<String>>,
    pub parameters: BTreeMap<String, Vec<String>>,
    pub(crate) arguments: BTreeMap<String, (String, String)>,
}

fn primitive(ty: &str) -> Option<&'static str> {
    match ty.trim() {
        "string" => Some("string"),
        "boolean" => Some("bool"),
        "number" | "float" => Some("float"),
        "int" => Some("int"),
        _ => None,
    }
}
pub(crate) fn scalar(s: &str) -> Option<(&'static str, String)> {
    if let Some(items) = s.strip_prefix('[').and_then(|x| x.strip_suffix(']')) {
        let mut remaining = items.trim();
        let mut values = vec![];
        while !remaining.is_empty() {
            let quote = remaining
                .chars()
                .next()
                .filter(|c| matches!(c, '\'' | '"'))?;
            let (item, tail) = remaining[1..].split_once(quote)?;
            if item.contains('\\') {
                return None;
            }
            values.push(literal(item));
            remaining = tail.trim();
            if !remaining.is_empty() {
                remaining = remaining.strip_prefix(',')?.trim_start();
            }
        }
        return Some(("[string]", format!("[{}]", values.join(", "))));
    }
    if matches!(s, "true" | "false") {
        return Some(("bool", s.into()));
    }
    let q = s.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
    let inner = s.strip_prefix(q)?.strip_suffix(q)?;
    (!inner.contains([q, '\\'])).then(|| ("string", literal(inner)))
}

use crate::expression::Expr;

impl Module {
    pub fn ty(&self, key: &str) -> Option<&str> {
        self.state
            .types
            .get(key)
            .or_else(|| self.inputs.get(key))
            .map(String::as_str)
    }
    pub fn writable(&self, key: &str) -> bool {
        matches!(
            self.state.modes.get(key).map(String::as_str),
            Some("ref" | "model" | "output")
        )
    }
    fn statements(
        &mut self,
        body: &str,
        at: usize,
        result: Option<&str>,
        depth: u8,
    ) -> Result<String> {
        let bad = || Error::new(at, "Unsupported synchronous statement");
        if depth > 24 {
            return Err(Error::new(at, "Conditional nesting exceeds 24"));
        }
        let mut code = String::new();
        let mut returned = false;
        for stmt in crate::rows::parts(body, '\n')
            .flat_map(|line| crate::rows::parts(line, ';'))
            .map(str::trim)
            .filter(|x| !x.is_empty())
        {
            let pos = at + stmt.as_ptr() as usize - body.as_ptr() as usize;
            if returned {
                return Err(Error::new(pos, "Unreachable statement after return"));
            }
            if let Some(rhs) = stmt.strip_prefix("return ") {
                let ty = result.ok_or_else(|| {
                    Error::new(pos, "Declare a scalar result type before returning a value")
                })?;
                let (_, v) = Expr::parse(rhs, pos + 7)?.emit(self, Some(ty))?;
                write!(code, "return {v}; ").unwrap();
                returned = true;
                continue;
            }
            if let Some(local) = stmt.strip_prefix("const ") {
                let (id, rhs) = local.split_once('=').ok_or_else(bad)?;
                let id = id.trim();
                if !ident(id) || self.ty(id).is_some() || self.state.arguments.contains_key(id) {
                    return Err(Error::new(pos, "Invalid or shadowing local constant"));
                }
                let (ty, v) =
                    Expr::parse(rhs, pos + stmt.find('=').unwrap() + 1)?.emit(self, None)?;
                if ty.starts_with('[') {
                    return Err(bad());
                }
                self.state
                    .arguments
                    .insert(id.into(), (ty, format!("rv-local-{id}")));
                write!(code, "let rv-local-{id} = {v}; ").unwrap();
                continue;
            }
            if let Some(branch) = stmt
                .strip_prefix("if")
                .filter(|s| s.trim_start().starts_with('('))
            {
                let (condition, rest) = branch.split_once('{').ok_or_else(bad)?;
                let (_, test) = Expr::parse(condition, pos + 2)?.emit(self, Some("bool"))?;
                let (yes, tail) = crate::rows::body(rest, pos)?;
                let saved = self.state.arguments.clone();
                let mut lower = |part: &str| -> Result<String> {
                    let code = self.statements(
                        part,
                        pos + (part.as_ptr() as usize - stmt.as_ptr() as usize),
                        None,
                        depth + 1,
                    )?;
                    self.state.arguments = saved.clone();
                    Ok(code)
                };
                write!(code, "if ({test}) {{ {} }} ", lower(yes)?).unwrap();
                if !tail.trim().is_empty() {
                    let other = tail
                        .trim()
                        .strip_prefix("else")
                        .and_then(|s| s.trim().strip_prefix('{'))
                        .ok_or_else(bad)?;
                    let (no, end) = crate::rows::body(other, pos)?;
                    if !end.trim().is_empty() {
                        return Err(bad());
                    }
                    write!(code, "else {{ {} }} ", lower(no)?).unwrap();
                }
                continue;
            }
            if let Some((event, arg)) = stmt.strip_suffix(')').and_then(|x| x.split_once('('))
                && let Some(expected) = self.state.events.get(event.trim())
            {
                let values = crate::expression::arguments(arg, pos + event.len() + 1)?;
                if values.len() != expected.len() {
                    return Err(Error::new(
                        pos,
                        format!(
                            "Event argument type or count mismatch, expected {}, found {}",
                            expected.len(),
                            values.len()
                        ),
                    ));
                }
                let values = values
                    .iter()
                    .zip(expected)
                    .enumerate()
                    .map(|(i, (expr, ty))| {
                        expr.emit(self, Some(ty))
                            .map(|(_, value)| value)
                            .map_err(|e| {
                                Error::new(
                                    e.offset,
                                    format!(
                                        "Event argument type mismatch at position {}. {}",
                                        i + 1,
                                        e.message
                                    ),
                                )
                            })
                    })
                    .collect::<Result<Vec<_>>>()?;
                write!(
                    code,
                    "root.rv-event-{}({}); ",
                    event.trim(),
                    values.join(", ")
                )
                .unwrap();
                continue;
            }
            let (lhs, rhs) = if let Some(lhs) = stmt.strip_suffix("++") {
                (lhs, format!("{lhs} + 1"))
            } else {
                let (l, r) = stmt.split_once('=').ok_or_else(bad)?;
                (l, r.to_string())
            };
            let key = lhs
                .trim()
                .strip_suffix(".value")
                .ok_or_else(|| Error::new(pos, "Assignment requires .value"))?;
            if !self.writable(key) {
                return Err(Error::new(pos, format!("{key} is read-only or undeclared")));
            }
            let rhs_pos = pos + stmt.find('=').map_or(0, |x| x + 1);
            let (_, v) = if self.ty(key).is_some_and(|t| t.starts_with("[{"))
                && rhs.trim().starts_with('[')
            {
                crate::rows::parse(self, &rhs, rhs_pos, self.ty(key))?
            } else {
                Expr::parse(&rhs, rhs_pos)?.emit(self, self.ty(key))?
            };
            write!(code, "root.rv-{key} = {v}; ").unwrap();
        }
        if result.is_some() && !returned {
            return Err(Error::new(
                at,
                "Typed functions require a final return value",
            ));
        }
        Ok(code)
    }
    pub fn statement<'a>(
        &mut self,
        s: &'a str,
        at: usize,
        pending: &mut BTreeMap<String, Expr>,
    ) -> Result<&'a str> {
        let bad = || {
            Error::new(
                at,
                "Unsupported declaration or duplicate identifier in script setup",
            )
        };
        let valid = |key: &str| {
            ident(key)
                && !self.state.events.contains_key(key)
                && !pending.contains_key(key)
                && self.ty(key).is_none()
                && !self.state.handlers.contains_key(key)
        };
        if let Some(line) = s.strip_prefix("function ") {
            let (head, rest) = line.split_once('{').ok_or_else(bad)?;
            let (head, result) = if let Some((params, ret)) = head.rsplit_once(')')
                && !ret.trim().is_empty()
            {
                let ty = ret
                    .trim()
                    .strip_prefix(':')
                    .and_then(primitive)
                    .ok_or_else(bad)?;
                (&head[..params.len() + 1], Some(ty))
            } else {
                (head, None)
            };
            let (name, param) = head
                .trim()
                .strip_suffix(')')
                .and_then(|h| h.split_once('('))
                .ok_or_else(bad)?;
            let name = name.trim();
            if !valid(name) {
                return Err(bad());
            }
            let mut types = vec![];
            if !param.trim().is_empty() {
                for (index, param) in param.split(',').enumerate() {
                    let (id, ty) = param.split_once(':').ok_or_else(bad)?;
                    let id = id.trim();
                    if !ident(id) || self.state.arguments.contains_key(id) || self.ty(id).is_some()
                    {
                        return Err(Error::new(
                            at,
                            format!("Invalid, duplicate or shadowing parameter {id}"),
                        ));
                    }
                    let ty = primitive(ty).ok_or_else(bad)?;
                    self.state
                        .arguments
                        .insert(id.into(), (ty.into(), argument_name(index)));
                    types.push(ty.into());
                }
            }
            self.state.parameters.insert(name.into(), types);
            let (body, tail) = crate::rows::body(rest, at)?;
            let code = self.statements(
                body,
                at + (body.as_ptr() as usize - s.as_ptr() as usize),
                result,
                0,
            )?;
            if let Some(ty) = result {
                self.state.returns.insert(name.into(), ty.into());
                let args = self.state.parameters[name]
                    .iter()
                    .enumerate()
                    .map(|(i, t)| format!("{}: {t}", argument_name(i)))
                    .collect::<Vec<_>>()
                    .join(", ");
                let key = format!("function rv-f-{name}({args}) -> {ty}");
                self.origins.insert(name.into(), at);
                self.state.declarations.insert(key, code.clone());
            }
            self.state.arguments.clear();
            self.state.handlers.insert(name.into(), code);
            return Ok(tail);
        }
        let line = crate::rows::parts(s, '\n').next().ok_or_else(bad)?;
        let line = crate::rows::parts(line, ';').next().ok_or_else(bad)?;
        let tail = &s[line.len()..];
        let (key, call) = line
            .strip_prefix("const ")
            .and_then(|l| l.split_once('='))
            .ok_or_else(bad)?;
        let key = key.trim();
        if !valid(key) {
            return Err(bad());
        }
        let (mode, arg) = call
            .trim()
            .strip_suffix(')')
            .and_then(|x| x.split_once('('))
            .ok_or_else(bad)?;
        self.origins.insert(key.into(), at);
        if mode == "event" || mode.starts_with("event<") {
            if !arg.trim().is_empty() {
                return Err(bad());
            }
            let mut types = vec![];
            if mode != "event" {
                let arg = mode
                    .strip_prefix("event<")
                    .and_then(|s| s.strip_suffix('>'))
                    .ok_or_else(bad)?
                    .trim();
                if let Some(tuple) = arg.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                    for item in tuple.split(',') {
                        types.push(primitive(item).ok_or_else(bad)?.into());
                    }
                } else {
                    types.push(primitive(arg).ok_or_else(bad)?.into())
                }
            }
            self.state.events.insert(key.into(), types);
            return Ok(tail);
        }
        if mode == "computed" {
            let expr = arg
                .trim()
                .strip_prefix("()")
                .and_then(|x| x.trim().strip_prefix("=>"))
                .ok_or_else(bad)?;
            pending.insert(
                key.into(),
                Expr::parse(expr, at + (expr.as_ptr() as usize - s.as_ptr() as usize))?,
            );
            self.state.modes.insert(key.into(), "computed".into());
            return Ok(tail);
        }
        let (mode, expected) = if let Some((kind, generic)) = mode.split_once('<') {
            (
                kind,
                Some(
                    generic
                        .strip_suffix('>')
                        .and_then(primitive)
                        .ok_or_else(bad)?,
                ),
            )
        } else {
            (mode, None)
        };
        let arg = arg.trim();
        let pos = at + (arg.as_ptr() as usize - s.as_ptr() as usize);
        let (ty, val) = if matches!(mode, "ref" | "model")
            && expected.is_none()
            && arg
                .strip_prefix('[')
                .is_some_and(|s| s.trim_start().starts_with('{'))
        {
            crate::rows::parse(self, arg, pos, None)?
        } else {
            let value = Expr::parse(arg, pos)?;
            if !value.literal() {
                return Err(bad());
            }
            value.emit(self, expected)?
        };
        if ty == "[string]" && !matches!(mode, "ref" | "computed") {
            return Err(Error::new(at, "String arrays require ref or computed"));
        }
        let visibility = match mode {
            "ref" | "computed" => "private",
            "input" => "in",
            "output" => "out",
            "model" => "in-out",
            _ => return Err(bad()),
        };
        if matches!(mode, "input" | "model") && matches!(key, "ref" | "class") {
            return Err(Error::new(
                at,
                "ref and class are reserved template attributes",
            ));
        }
        if matches!(mode, "model" | "input") {
            self.inputs.insert(key.into(), ty.clone());
        }
        self.state
            .declarations
            .insert(format!("{visibility} property <{ty}> rv-{key}"), val);
        self.state.modes.insert(key.into(), mode.into());
        self.state.types.insert(key.into(), ty);
        Ok(tail)
    }
}

// XML excludes @ and unbound namespace prefixes. Keep source byte offsets intact.
pub fn normalize(xml: &str) -> String {
    let mut out = xml.as_bytes().to_vec();
    let mut tag = false;
    let mut quote = None;
    let mut i = 0;
    while i < out.len() {
        let c = out[i];
        if let Some(q) = quote {
            if c == q {
                quote = None
            }
        } else if !tag && out[i..].starts_with(b"<!--") {
            i += xml[i..].find("-->").unwrap_or(xml.len() - i) + 2;
        } else if c == b'<' {
            tag = true
        } else if c == b'>' {
            tag = false
        } else if tag && matches!(c, b'\'' | b'"') {
            quote = Some(c)
        } else if tag && i > 0 && out[i - 1].is_ascii_whitespace() {
            if c == b'@' || out[i..].starts_with(b":class") {
                out[i] = b'_'
            }
            if out[i..].starts_with(b"v-model:") {
                out[i + 7] = b'-'
            }
        }
        i += 1;
    }
    String::from_utf8(out).unwrap()
}

fn argument_name(index: usize) -> String {
    if index == 0 {
        "rv-arg".into()
    } else {
        format!("rv-arg{index}")
    }
}

impl State {
    pub fn connect(
        &self,
        callback: &str,
        signature: &[String],
        handler: &str,
        native: bool,
        at: usize,
    ) -> Result<(String, String)> {
        let params = self
            .events
            .get(handler)
            .or_else(|| self.parameters.get(handler))
            .ok_or_else(|| {
                Error::new(
                    at,
                    format!("Undeclared handler or forwarded event {handler}"),
                )
            })?;
        let forward = self.events.contains_key(handler);
        if params != signature && !(native && !forward && params.is_empty()) {
            return Err(Error::new(
                at,
                format!(
                    "Event {callback} argument type mismatch, expected ({}), {handler} declares ({})",
                    signature.join(", "),
                    params.join(", ")
                ),
            ));
        }
        let names = (0..params.len())
            .map(argument_name)
            .collect::<Vec<_>>()
            .join(", ");
        let body = if forward {
            format!("root.rv-event-{handler}({names});")
        } else {
            self.handlers[handler].clone()
        };
        let suffix = if names.is_empty() {
            String::new()
        } else {
            format!("({names})")
        };
        Ok((format!("{callback}{suffix}"), format!("=> {body}")))
    }
}
