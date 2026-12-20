use super::*;

// Lower logical conditions into the existing comma-list representation.
// Push negation down to each feature to avoid complementing a product twice.
const LIMIT: usize = 128;
type Branches = Vec<Conditions>;

pub(super) fn media_query(p: &mut Parser<'_>) -> Parsed<Group> {
    let mut result = vec![];
    p.parse_comma_separated(|q| {
        let mut branch = media_branch(q)?;
        if result.len() + branch.len() > LIMIT {
            return Err(ParseError::unexpected_token());
        }
        result.append(&mut branch);
        Ok(())
    })?;
    Ok(Group::Query(result))
}

fn media_branch(p: &mut Parser<'_>) -> Parsed<Branches> {
    let only = p.try_parse(|q| q.expect_ident_matching("only")).is_ok();
    let negated = !only && p.try_parse(|q| q.expect_ident_matching("not")).is_ok();
    let print = p.try_parse(|q| q.expect_ident_matching("print")).is_ok();
    if print
        || p.try_parse(|q| q.expect_ident_matching("screen")).is_ok()
        || p.try_parse(|q| q.expect_ident_matching("all")).is_ok()
    {
        if p.is_exhausted() {
            return Ok(truth(print == negated));
        }
        p.expect_ident_matching("and")?;
        let rest = expression(p, 0, negated, false)?;
        return Ok(if print { truth(negated) } else { rest });
    }
    if only {
        return Err(ParseError::unexpected_token());
    }
    if negated {
        let result = operand(p, 0, true)?;
        p.expect_exhausted()?;
        return Ok(result);
    }
    expression(p, 0, false, true)
}

fn truth(value: bool) -> Branches {
    if value {
        vec![Conditions::default()]
    } else {
        vec![]
    }
}

fn expression(p: &mut Parser<'_>, depth: usize, invert: bool, allow_or: bool) -> Parsed<Branches> {
    if p.try_parse(|q| q.expect_ident_matching("not")).is_ok() {
        let result = operand(p, depth, !invert)?;
        p.expect_exhausted()?;
        return Ok(result);
    }
    let mut result = operand(p, depth, invert)?;
    let mut operator = None;
    while !p.is_exhausted() {
        let and = match p.expect_ident_cloned()?.to_ascii_lowercase().as_str() {
            "and" => true,
            "or" if allow_or => false,
            _ => return Err(ParseError::unexpected_token()),
        };
        if operator.replace(and).is_some_and(|old| old != and) {
            return Err(ParseError::unexpected_token());
        }
        let right = operand(p, depth, invert)?;
        if and != invert {
            if result.len() * right.len() > LIMIT {
                return Err(ParseError::unexpected_token());
            }
            result = result
                .iter()
                .flat_map(|a| right.iter().filter_map(move |b| intersect(a, b)))
                .collect();
        } else {
            if result.len() + right.len() > LIMIT {
                return Err(ParseError::unexpected_token());
            }
            result.extend(right);
        }
    }
    Ok(result)
}

fn intersect(a: &Conditions, b: &Conditions) -> Option<Conditions> {
    let mut c = Conditions { ..*a };
    let mut media = c.lower.map(|v| (true, v));
    if !b.apply(
        &mut media,
        &mut c.upper,
        &mut c.reduced,
        &mut c.dark,
        &mut c.landscape,
        &mut c.viewport_ranges,
    ) {
        return None;
    }
    c.lower = None;
    if let Some((min, v)) = media {
        c.constrain(min, v);
    }
    Some(c)
}

fn operand(p: &mut Parser<'_>, depth: usize, invert: bool) -> Parsed<Branches> {
    if depth >= 32 {
        return Err(ParseError::unexpected_token());
    }
    p.expect_parenthesis_block()?;
    p.parse_nested_block(|q| {
        let state = q.state();
        let nested = matches!(q.next()?, Token::ParenthesisBlock);
        q.reset(&state);
        if nested || q.try_parse(|s| s.expect_ident_matching("not")).is_ok() {
            q.reset(&state);
            return expression(q, depth + 1, invert, true);
        }
        let mut atom = Conditions::default();
        media_atom(q, &mut atom)?;
        q.expect_exhausted()?;
        if atom.impossible {
            return Ok(truth(invert));
        }
        if !invert {
            return Ok(vec![atom]);
        }
        if atom.landscape.is_some() || atom.dark.is_some() || atom.reduced.is_some() {
            atom.landscape = atom.landscape.map(|v| !v);
            atom.dark = atom.dark.map(|v| !v);
            atom.reduced = atom.reduced.map(|v| !v);
            return Ok(vec![atom]);
        }
        let mut result = vec![];
        for (axis, [lo, hi]) in std::iter::once([atom.lower, atom.upper])
            .chain(atom.viewport_ranges.0)
            .enumerate()
        {
            for (min, bound) in [(false, lo), (true, hi)] {
                let Some(v) = bound else { continue };
                let v = if min { v.next_up() } else { v.next_down() };
                if v < 0. || !v.is_finite() {
                    continue;
                }
                let mut c = Conditions::default();
                if axis == 0 {
                    c.constrain(min, v);
                } else {
                    c.viewport_ranges.0[axis - 1][usize::from(!min)] = Some(v);
                }
                result.push(c);
            }
        }
        Ok(result)
    })
}

#[test]
fn negation_and_boolean_ranges() {
    let rules=parse("@media not screen and (240px <= width < 320px) and (prefers-color-scheme: dark){.x{color:red}}",0).unwrap();
    assert_eq!(rules.len(), 3);
    assert_eq!(rules[0].media, Some((false, 240f32.next_down())));
    assert_eq!(rules[1].media, Some((true, 320.)));
    assert_eq!(rules[2].prefers_dark, Some(false));
    let rules=parse("@media ((width <= 300px) or (height > 100px)) and (width >= 150px) and (not (prefers-reduced-motion:reduce)){.x{color:red}}",0).unwrap();
    assert_eq!(rules.len(), 2);
    assert_eq!(rules[0].media_upper, Some(300.));
    assert_eq!(rules[1].viewport_ranges.0[0][0], Some(100f32.next_up()));
    assert!(
        rules
            .iter()
            .all(|r| r.media == Some((true, 150.)) && r.reduced_motion == Some(false))
    );
    let rules = parse(
        "@media not print and (width:1px){.x{color:red}} @media not all {.x{color:blue}}",
        0,
    )
    .unwrap();
    assert_eq!(rules.len(), 1);
    assert!(rules[0].media.is_none());
}
#[test]
fn reject_mixed_or_unavailable_media() {
    for condition in [
        "(width:1px) or (height:2px) and (width:2px)",
        "only (width:2px)",
        "screen and (width:2px) or (height:2px)",
        "not (forced-colors:active)",
        "(width:1px) or (hover:hover)",
        "not (width:1px) and (height:2px)",
    ] {
        assert!(
            parse(&format!("@media {condition}{{.x{{color:red}}}}"), 0).is_err(),
            "{condition}"
        );
    }
    let large = ["((width:1px) or (height:1px))"; 8].join(" and ");
    assert!(parse(&format!("@media {large}{{.x{{color:red}}}}"), 0).is_err());
}
