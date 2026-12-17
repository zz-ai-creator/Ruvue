//! UI types and declarations extracted from script setup.
use super::{
    Error, Props, Result, literal,
    modules::{Module, ident},
};
use std::collections::BTreeMap;

#[derive(Clone, Default)]
pub struct State {
    pub types: Props,
    pub modes: Props,
    pub declarations: Props,
    pub events: BTreeMap<String, Vec<String>>,
}

pub(crate) fn primitive(ty: &str) -> Option<&'static str> {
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
        };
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
        _native: bool,
        at: usize,
    ) -> Result<(String, String)> {
        let params = self.events.get(handler).ok_or_else(|| {
            Error::new(
                at,
                format!("Undeclared handler or forwarded event {handler}"),
            )
        })?;
        if params != signature {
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
        let body = format!("root.rv-event-{handler}({names});");
        let suffix = if names.is_empty() {
            String::new()
        } else {
            format!("({names})")
        };
        Ok((format!("{callback}{suffix}"), format!("=> {body}")))
    }
}
