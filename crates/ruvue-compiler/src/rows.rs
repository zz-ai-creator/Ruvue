//! Fixed-schema literal models lowered to anonymous Slint structs.
use super::{Error, Module, Props, Result, expression::Expr, modules::ident};

pub fn body(rest: &str, at: usize) -> Result<(&str, &str)> {
    let body = parts(rest, '}').next().unwrap_or_default();
    let tail = rest
        .get(body.len() + 1..)
        .ok_or_else(|| Error::new(at, "Unclosed function body"))?;
    Ok((body, tail))
}

/// Split only at top level. The static grammar rejects escaped string literals.
pub fn parts(s: &str, delimiter: char) -> impl Iterator<Item = &str> {
    let mut quote = None;
    let mut depth = 0usize;
    s.split(move |c: char| {
        if let Some(q) = quote {
            if c == q {
                quote = None;
            }
            return false;
        }
        if c == delimiter && depth == 0 {
            return true;
        }
        match c {
            '\'' | '"' => quote = Some(c),
            '{' | '[' | '(' => depth += 1,
            '}' | ']' | ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
        false
    })
}
pub fn field<'a>(ty: &'a str, key: &str) -> Option<&'a str> {
    ty.strip_prefix('{')?
        .strip_suffix('}')?
        .split(',')
        .filter_map(|x| x.split_once(':'))
        .find(|(k, _)| *k == key)
        .map(|(_, t)| t)
}
pub fn parse(m: &Module, s: &str, at: usize, expected: Option<&str>) -> Result<(String, String)> {
    let bad = || {
        Error::new(
            at,
            "Expected an array of records with identical, unique scalar fields",
        )
    };
    let inner = s
        .trim()
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .ok_or_else(bad)?
        .trim();
    let mut schema = expected.map(String::from);
    let mut values = vec![];
    for row in parts(inner.strip_suffix(',').unwrap_or(inner), ',').filter(|_| !inner.is_empty()) {
        let fields = row
            .trim()
            .strip_prefix('{')
            .and_then(|s| s.strip_suffix('}'))
            .ok_or_else(bad)?;
        let mut types = Props::new();
        let mut data = vec![];
        for f in parts(fields.trim().strip_suffix(',').unwrap_or(fields), ',') {
            let (k, v) = f.split_once(':').ok_or_else(bad)?;
            let k = k.trim();
            if !ident(k) || types.contains_key(k) {
                return Err(bad());
            }
            let expr = Expr::parse(v.trim(), at)?;
            if !expr.literal() {
                return Err(bad());
            }
            let (ty, value) = expr.emit(m, None)?;
            if ty.starts_with('[') {
                return Err(bad());
            }
            types.insert(k.into(), ty);
            data.push(format!("{k}: {value}"));
        }
        let fields = types
            .iter()
            .map(|(k, t)| format!("{k}:{t}"))
            .collect::<Vec<_>>()
            .join(",");
        let ty = format!("[{{{fields}}}]");
        if schema.get_or_insert(ty.clone()) != &ty {
            return Err(bad());
        }
        values.push(format!("{{ {} }}", data.join(", ")));
    }
    Ok((schema.ok_or_else(bad)?, format!("[{}]", values.join(", "))))
}
