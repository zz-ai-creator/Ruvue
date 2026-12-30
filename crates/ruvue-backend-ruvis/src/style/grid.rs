//! Grid syntax is tokenized at compile time. Generated applications only construct Taffy values.
use super::{BTreeMap, track};
use cssparser::{ParseError, Parser, Token};
use ruvue_view::binary::GridValue;

// Layout fields use strings as their canonical sort and deduplication keys.
// Keep user-provided identifiers as data until choosing the host.
fn metadata(value: GridValue) -> String {
    format!("@{}", serde_json::to_string(&value).unwrap())
}

pub(crate) fn rust(value: &str) -> std::borrow::Cow<'_, str> {
    // Attachment to the viewport happens in the host, before Taffy layout.
    if value == "Position::Fixed" {
        return "Position::Absolute".into();
    }
    let Some(raw) = value.strip_prefix('@') else {
        return value.into();
    };
    let rendered = match serde_json::from_str::<GridValue>(raw).expect("compiler grid metadata") {
        GridValue::Names(groups) => {
            let groups = groups
                .iter()
                .map(|names| {
                    let entries = names
                        .iter()
                        .map(|n| format!("{n:?}.into()"))
                        .collect::<Vec<_>>()
                        .join(",");
                    format!("vec![{entries}]")
                })
                .collect::<Vec<_>>()
                .join(",");
            format!("vec![{groups}]")
        }
        GridValue::Areas(rows, cols, areas) => {
            let areas=areas.into_iter().map(|(name,[t,l,b,r])|format!("ui::taffy::GridTemplateArea{{name:{name:?}.into(),row_start:{t},row_end:{b},column_start:{l},column_end:{r}}}")).collect::<Vec<_>>().join(",");
            format!(
                "Some(ui::taffy::GridTemplateAreas{{areas:vec![{areas}],row_count:{rows},column_count:{cols}}})"
            )
        }
        GridValue::Line(n, i) => format!("GridPlacement::NamedLine({n:?}.into(),{i})"),
        GridValue::Span(n, i) => format!("GridPlacement::NamedSpan({n:?}.into(),{i})"),
    };
    rendered.into()
}

fn valid(name: &str) -> bool {
    !matches!(
        name,
        "span" | "auto" | "inherit" | "initial" | "unset" | "revert" | "default"
    ) && !name.is_empty()
}
fn list(
    p: &mut Parser,
    implicit: bool,
    repeat: bool,
    sizes: &mut Vec<String>,
    names: &mut Vec<Vec<String>>,
) -> Option<()> {
    while !p.is_exhausted() {
        p.skip_whitespace();
        let start = p.position();
        match p.next().ok()? {
            Token::SquareBracketBlock if !implicit => {
                let boundary = names.last_mut()?;
                p.parse_nested_block(|q| {
                    while !q.is_exhausted() {
                        let n = q.expect_ident_cloned()?;
                        if !valid(&n) {
                            return Err(ParseError::<()>::unexpected_token());
                        }
                        boundary.push(n.to_string());
                    }
                    Ok(())
                })
                .ok()?;
                continue;
            }
            Token::Function(n) if *n == "repeat" && !implicit && !repeat => {
                p.parse_nested_block(|q| {
                    let count = q.expect_integer()?;
                    q.expect_comma()?;
                    if !(1..=256).contains(&count) {
                        return Err(ParseError::<()>::unexpected_token());
                    }
                    let pos = q.state();
                    for _ in 0..count {
                        q.reset(&pos);
                        let before = sizes.len();
                        if list(q, false, true, sizes, names).is_none() || before == sizes.len() {
                            return Err(ParseError::unexpected_token());
                        }
                    }
                    Ok(())
                })
                .ok()?;
                continue;
            }
            Token::Function(n) if *n == "fit-content" => {
                let limit = p
                    .parse_nested_block(|q| {
                        let start = q.position();
                        q.next()?;
                        super::length(q.slice_from(start).trim(), false)
                            .ok_or_else(ParseError::<()>::unexpected_token)
                    })
                    .ok()?;
                sizes.push(format!("fit_content({limit})"));
            }
            Token::Function(n) if *n == "minmax" => {
                p.parse_nested_block(|q| {
                    while q.next().is_ok() {}
                    Ok::<_, ParseError<()>>(())
                })
                .ok()?;
                let (lo, hi) = p
                    .slice_from(start)
                    .strip_prefix("minmax(")?
                    .strip_suffix(')')?
                    .split_once(',')?;
                sizes.push(format!(
                    "minmax({},{})",
                    track(lo.trim(), false)?,
                    track(hi.trim(), true)?
                ));
            }
            Token::Dimension { .. }
            | Token::Percentage { .. }
            | Token::Number { .. }
            | Token::Ident(_) => sizes.push(track(p.slice_from(start), true)?),
            _ => return None,
        }
        if sizes.len() > 256 {
            return None;
        }
        names.push(vec![]);
    }
    Some(())
}
pub(super) fn tracks(v: &str, implicit: bool) -> Option<(String, String)> {
    if !implicit && v == "none" {
        return Some(("vec![]".into(), "vec![]".into()));
    }
    let mut sizes = vec![];
    let mut names = vec![vec![]];
    list(&mut Parser::new(v), implicit, false, &mut sizes, &mut names)?;
    if sizes.is_empty() {
        return None;
    }
    let boundaries = if names.iter().all(Vec::is_empty) {
        "vec![]".into()
    } else {
        metadata(GridValue::Names(names))
    };
    Some((format!("vec![{}]", sizes.join(",")), boundaries))
}
/// Explicit tracks and the two auto-flow forms. Validate both axes before
/// modifying any longhand. Template-only declarations leave implicit tracks alone.
pub(super) fn shorthand(layout: &mut BTreeMap<String, String>, key: &str, v: &str) -> Option<()> {
    let (mut rows, mut columns) = match v {
        "none" | "initial" | "unset" => ("none", "none"),
        _ => v.split_once('/')?,
    };
    let mut implicit_rows = None;
    let mut implicit_columns = None;
    let mut flow = "Row";
    if key == "grid" {
        for (axis, implicit, normal, dense) in [
            (&mut rows, &mut implicit_rows, "Row", "RowDense"),
            (&mut columns, &mut implicit_columns, "Column", "ColumnDense"),
        ] {
            let mut words = axis.split_whitespace().peekable();
            let first_dense = words.peek() == Some(&"dense");
            if first_dense {
                words.next();
            }
            if words.next() != Some("auto-flow") {
                continue;
            }
            let last_dense = words.peek() == Some(&"dense");
            if last_dense {
                if first_dense {
                    return None;
                }
                words.next();
            }
            let rest = words.collect::<Vec<_>>().join(" ");
            *implicit = Some(tracks(if rest.is_empty() { "auto" } else { &rest }, true)?.0);
            flow = if first_dense || last_dense {
                dense
            } else {
                normal
            };
            *axis = "none";
        }
    }
    if implicit_rows.is_some() && implicit_columns.is_some() {
        return None;
    }
    let (r, rn) = tracks(rows.trim(), false)?;
    let (c, cn) = tracks(columns.trim(), false)?;
    for (name, value) in [
        ("grid_template_rows", r),
        ("grid_template_row_names", rn),
        ("grid_template_columns", c),
        ("grid_template_column_names", cn),
        ("grid_template_areas", "None".to_owned()),
    ] {
        layout.insert(name.into(), value);
    }
    if key == "grid" {
        layout.insert("grid_auto_flow".into(), format!("GridAutoFlow::{flow}"));
        for (k, val) in [
            ("grid_auto_rows", implicit_rows),
            ("grid_auto_columns", implicit_columns),
        ] {
            if let Some(tracks) = val {
                layout.insert(k.into(), tracks);
            } else {
                layout.remove(k);
            }
        }
    }
    Some(())
}

pub(super) fn areas(v: &str) -> Option<String> {
    if v == "none" {
        return Some("None".into());
    }
    let mut p = Parser::new(v);
    let mut bounds = BTreeMap::new();
    let (mut rows, mut cols) = (0u16, 0u16);
    while !p.is_exhausted() {
        let row = p.expect_string().ok()?;
        rows += 1;
        let mut width = 0;
        for name in row.split_ascii_whitespace() {
            width += 1;
            if width > 256 {
                return None;
            }
            if name.chars().all(|c| c == '.') {
                continue;
            }
            if !valid(name)
                || !name
                    .chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))
            {
                return None;
            }
            let (t, l, b, r, count) = bounds
                .entry(name.to_string())
                .or_insert((rows, width, rows, width, 0));
            *t = (*t).min(rows);
            *l = (*l).min(width);
            *b = rows;
            *r = (*r).max(width);
            *count += 1;
        }
        if !(1..=256).contains(&width) || rows > 256 || (rows > 1 && width != cols) {
            return None;
        }
        cols = width;
    }
    let mut areas = vec![];
    for (name, (t, l, b, r, count)) in bounds {
        if usize::from(b - t + 1) * usize::from(r - l + 1) != count {
            return None;
        }
        areas.push((name, [t, l, b + 1, r + 1]));
    }
    (rows > 0).then(|| metadata(GridValue::Areas(rows, cols, areas)))
}
fn placement(raw: &str) -> Option<(String, bool)> {
    let mut p = Parser::new(raw);
    let (mut span, mut name, mut num) = (false, None, None);
    while !p.is_exhausted() {
        match p.next().ok()? {
            Token::Ident(s) if *s == "auto" && raw.trim() == "auto" => {
                return Some(("GridPlacement::Auto".into(), false));
            }
            Token::Ident(s) if *s == "span" && !span => span = true,
            Token::Ident(s) if valid(s) && name.is_none() => name = Some(s.to_string()),
            Token::Number {
                int_value: Some(n), ..
            } if num.is_none() && *n != 0 && (-32767..=32767).contains(n) => num = Some(*n),
            _ => return None,
        }
    }
    if span && num.is_some_and(|n| n < 0) {
        return None;
    }
    let bare = !span && num.is_none();
    let value = match (span, name) {
        (false, None) => format!("line({})", num?),
        (true, None) => format!("span({})", num?),
        (false, Some(n)) => metadata(GridValue::Line(n, num.unwrap_or(0))),
        (true, Some(n)) => metadata(GridValue::Span(n, num.unwrap_or(0) as u16)),
    };
    Some((value, bare))
}
pub(super) fn place(layout: &mut BTreeMap<String, String>, key: &str, v: &str) -> Option<()> {
    // An explicit end line must remain fixed when a later longhand
    // overrides the start. Only an authored span moves with the start.
    let axis = key.replace('-', "_");
    if let Some((axis, end @ ("start" | "end"))) = axis.rsplit_once('_') {
        layout.insert(format!("{axis}.{end}"), placement(v)?.0);
        return Some(());
    }
    let mut parts = v.split('/').map(placement).collect::<Option<Vec<_>>>()?;
    let area = key == "grid-area";
    let count = if area { 4 } else { 2 };
    if parts.len() > count {
        return None;
    }
    while parts.len() < count {
        let i = if area && parts.len() == 3 { 1 } else { 0 };
        parts.push(if parts[i].1 {
            parts[i].clone()
        } else {
            ("GridPlacement::Auto".into(), false)
        });
    }
    for (i, (value, _)) in parts.into_iter().enumerate() {
        let field = if !area {
            &axis
        } else if i % 2 == 0 {
            "grid_row"
        } else {
            "grid_column"
        };
        let end = if i < count / 2 { "start" } else { "end" };
        layout.insert(format!("{field}.{end}"), value);
    }
    Some(())
}
