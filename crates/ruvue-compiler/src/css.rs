use super::*;
pub fn parse(css: &str, base: usize) -> Result<Vec<StyleRule>> {
    let mut clean = css.to_owned();
    while let Some(i) = clean.find("/*") {
        let n = clean[i + 2..]
            .find("*/")
            .ok_or_else(|| Error::new(base + i, "Unterminated CSS comment"))?
            + 4;
        clean.replace_range(i..i + n, &" ".repeat(n));
    }
    let offset = |s: &str| base + clean.len() - s.len();
    let mut rest = clean.trim_start();
    let mut rules = Vec::new();
    while !rest.is_empty() {
        let (selector, body) = rest
            .split_once('{')
            .ok_or_else(|| Error::new(offset(rest), "Missing {"))?;
        let class = selector.trim().strip_prefix('.').unwrap_or("");
        let (base_class, state) = class.split_once(':').unwrap_or((class, ""));
        if base_class.is_empty()
            || (class.contains(':')
                && !matches!(state, "hover" | "active" | "focus-visible" | "disabled"))
            || !base_class
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Err(Error::new(
                offset(rest),
                "Expected .class with an optional supported state",
            ));
        }
        let (block, tail) = body
            .split_once('}')
            .ok_or_else(|| Error::new(offset(body), "Missing }"))?;
        let mut pos = offset(body);
        let mut values = vec![];
        for decl in block.split(';') {
            let at = pos + decl.len() - decl.trim_start().len();
            pos += decl.len() + 1;
            if decl.trim().is_empty() {
                continue;
            }
            let (key, val) = decl
                .split_once(':')
                .ok_or_else(|| Error::new(at, "Missing colon in CSS declaration"))?;

            let key = key.trim();
            let val = val.trim();
            let invalid = || Error::new(at, format!("Unsupported CSS declaration {}", decl.trim()));
            if key.is_empty() || val.is_empty() {
                return Err(invalid());
            }
            let mut push = |name: &str, value: &str| values.push(Declaration::new(name, value, at));
            if matches!(key, "grid-row" | "grid-column") {
                let (start, end) = val
                    .split_once('/')
                    .map_or((val, None), |(a, b)| (a.trim(), Some(b.trim())));
                let start = start
                    .parse::<u16>()
                    .ok()
                    .filter(|x| *x > 0)
                    .ok_or_else(invalid)?;
                let span = match end {
                    None => 1,
                    Some(b) => if let Some(n) = b.strip_prefix("span ") {
                        n.trim().parse::<u16>().ok()
                    } else {
                        b.parse::<u16>().ok().and_then(|x| x.checked_sub(start))
                    }
                    .filter(|x| *x > 0 && (start - 1).checked_add(*x).is_some())
                    .ok_or_else(invalid)?,
                };
                let mut d = Declaration::new(key, val, at);
                d.domain = Domain::Grid;
                d.value = Measure::GridPlacement { start, span };
                values.push(d);
                continue;
            }
            let parts = val.split_whitespace().collect::<Vec<_>>();
            match (key, parts.as_slice()) {
                ("gap", [a, b]) => {
                    push("row-gap", a);
                    push("column-gap", b);
                }
                ("padding", [a, b, ..]) if parts.len() <= 4 => {
                    push("padding-top", a);
                    push("padding-right", b);
                    push("padding-bottom", parts.get(2).unwrap_or(a));
                    push("padding-left", parts.get(3).unwrap_or(b));
                }
                _ => push(key, val),
            }
        }
        rules.push(StyleRule {
            byte: offset(rest),
            class: class.to_owned(),
            values,
        });
        rest = tail.trim_start();
    }
    Ok(rules)
}
