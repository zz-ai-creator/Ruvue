use super::*;

// Unknown capabilities remain diagnostics. Only select a fallback for
// property families whose implementation and limits are known.
pub(super) fn query(p: &mut Parser<'_>) -> Parsed<Group> {
    Ok(Group::Query(vec![Conditions {
        impossible: !condition(p, 0)?,
        ..Default::default()
    }]))
}

fn condition(p: &mut Parser<'_>, depth: usize) -> Parsed<bool> {
    if depth >= 32 {
        return Err(ParseError::unexpected_token());
    }
    if p.try_parse(|q| q.expect_ident_matching("not")).is_ok() {
        let value = operand(p, depth)?;
        p.expect_exhausted()?;
        return Ok(!value);
    }
    let mut value = operand(p, depth)?;
    let mut operator = None;
    while !p.is_exhausted() {
        let op = p.expect_ident_cloned()?.to_ascii_lowercase();
        if !matches!(op.as_ref(), "and" | "or")
            || operator.replace(op.clone()).is_some_and(|old| old != op)
        {
            return Err(ParseError::unexpected_token());
        }
        let right = operand(p, depth)?;
        value = if op == "and" {
            value && right
        } else {
            value || right
        };
    }
    Ok(value)
}
// Query only families with matching layout paths. Keep unresolved function
// syntax diagnostic rather than guessing which conditional branch to run.
pub(super) fn spacing_query(key: &str, p: &mut Parser<'_>) -> Parsed<Option<bool>> {
    let (family, limit) = match key {
        "gap" | "grid-gap" => ("gap", 2),
        "column-gap" | "row-gap" | "grid-column-gap" | "grid-row-gap" => ("gap", 1),
        "margin" | "padding" | "inset" => (key, 4),
        "top" | "right" | "bottom" | "left" => ("inset", 1),
        _ => match key.split_once('-') {
            Some((kind @ ("margin" | "padding"), "inline" | "block")) => (kind, 2),
            Some((
                kind @ ("margin" | "padding"),
                "left" | "right" | "top" | "bottom" | "inline-start" | "inline-end" | "block-start"
                | "block-end",
            )) => (kind, 1),
            _ => return Ok(None),
        },
    };
    let signed = matches!(family, "margin" | "inset");
    let mut count = 0;
    let mut valid = true;
    let mut wide = false;
    while !p.is_exhausted() {
        count += 1;
        valid &= match p.next()? {
            Token::Ident(name) => match name.to_ascii_lowercase().as_str() {
                "inherit" | "initial" | "unset" | "revert" | "revert-layer" => {
                    wide = true;
                    true
                }
                "normal" => family == "gap",
                "auto" => signed,
                _ => false,
            },
            Token::Number { value, .. } => *value == 0.,
            Token::Percentage { unit_value, .. } => {
                unit_value.is_finite() && (signed || *unit_value >= 0.)
            }
            Token::Dimension { unit, value, .. } => {
                let unit = unit.to_ascii_lowercase();
                value.is_finite()
                    && (signed || *value >= 0.)
                    && (matches!(
                        unit.as_str(),
                        "px" | "em" | "rem" | "in" | "cm" | "mm" | "q" | "pc" | "pt"
                    ) || (family != "gap" && matches!(unit.as_str(), "vw" | "vh")))
            }
            Token::Function(_) | Token::Semicolon | Token::Delim('!') => {
                return Err(ParseError::unexpected_token());
            }
            _ => false,
        };
    }
    if count == 0 {
        return Err(ParseError::unexpected_token());
    }
    Ok(Some(valid && count <= limit && (!wide || count == 1)))
}

fn operand(p: &mut Parser<'_>, depth: usize) -> Parsed<bool> {
    if p.try_parse(|q| q.expect_function_matching("selector"))
        .is_ok()
    {
        return p.parse_nested_block(|q| {
            let sheet = Sheet {
                in_scope: false,
                recovery: None,
                source: "",
                animations: vec![],
                base: 0,
                allow_media: true,
                depth: 0,
            };
            // Parse exactly one selector, without recovery or a forgiving list.
            let supported = q
                .try_parse(|q| q.parse_entirely(|q| sheet.selector(q, false)))
                .is_ok();
            if !supported {
                while q.next().is_ok() {}
            }
            Ok(supported)
        });
    }
    p.expect_parenthesis_block()?;
    p.parse_nested_block(|q| {
        let Ok(key) = q.try_parse(|r| -> Parsed<_> {
            let name = r.expect_ident_cloned()?;
            r.expect_colon()?;
            Ok(name.to_ascii_lowercase())
        }) else {
            return condition(q, depth + 1);
        };
        if let Some(result) = spacing_query(&key, q)? {
            return Ok(result);
        }
        let property = physical_size(&key);
        if matches!(
            property,
            "width" | "height" | "max-width" | "max-height" | "min-width" | "min-height"
        ) {
            let max = property.starts_with("max-");
            let supported = match q.next()? {
                Token::Function(name) if name.eq_ignore_ascii_case("fit-content") => {
                    let valid = q.parse_nested_block(|v| {
                        Ok(match v.next()? {
                            Token::Number { value, .. } => *value == 0.,
                            Token::Percentage { unit_value, .. } => *unit_value >= 0.,
                            Token::Dimension { value, unit, .. } => {
                                *value >= 0. && unit.eq_ignore_ascii_case("px")
                            }
                            _ => false,
                        })
                    })?;
                    valid && matches!(property, "width" | "height")
                }
                Token::Number { value, .. } => *value == 0.,
                Token::Percentage { unit_value, .. } => *unit_value >= 0.,
                Token::Dimension { value, unit, .. } => {
                    *value >= 0.
                        && matches!(
                            unit.to_ascii_lowercase().as_str(),
                            "px" | "em"
                                | "rem"
                                | "vw"
                                | "vh"
                                | "in"
                                | "cm"
                                | "mm"
                                | "q"
                                | "pc"
                                | "pt"
                        )
                }
                Token::Ident(name) => match name.to_ascii_lowercase().as_str() {
                    "inherit" | "initial" | "unset" => true,
                    "revert" | "revert-layer" => return Err(ParseError::unexpected_token()),
                    "min-content" | "max-content" | "fit-content" | "stretch" => {
                        matches!(property, "width" | "height")
                    }
                    "auto" => !max,
                    "none" => max,
                    _ => false,
                },
                _ => return Err(ParseError::unexpected_token()),
            };
            q.expect_exhausted()?;
            return Ok(supported);
        }
        let start = q.position();
        while let Ok(token) = q.next() {
            if token.is_parse_error() || matches!(token, Token::Semicolon | Token::Delim('!')) {
                return Err(ParseError::unexpected_token());
            }
        }
        let value = q.slice_from(start).trim();
        if value.is_empty() {
            return Err(ParseError::unexpected_token());
        }
        let lower = value.to_ascii_lowercase();
        Ok(match key.as_ref() {
            "color" | "background-color" => {
                lower == "currentcolor" || perceptual::parse(value).is_some()
            }
            "display" => match lower.as_str() {
                "flex" | "grid" | "block" | "none" | "inline-block" | "inline-flex"
                | "inline-grid" | "contents" => true,
                "inline" | "table" => false,
                _ => return Err(ParseError::unexpected_token()),
            },
            "box-sizing" | "flex-flow" | "flex-wrap" | "flex-direction"
                if matches!(lower.as_str(), "inherit" | "initial" | "unset") =>
            {
                true
            }
            "box-sizing" => matches!(lower.as_str(), "border-box" | "content-box"),
            "font" => {
                matches!(
                    lower.as_str(),
                    "inherit" | "initial" | "unset" | "revert" | "revert-layer"
                ) || crate::font_variants::font(value).is_some()
            }
            "font-variant" => crate::font_variants::shorthand(value).is_some(),
            key if key == "font-kerning" || crate::font_variants::VARIANTS.contains(&key) => {
                crate::font_variants::variant(key, value).is_some()
            }
            "place-items" | "place-self" | "place-content" | "align-items" | "align-self"
            | "align-content" | "justify-content" | "justify-items" | "justify-self" => {
                matches!(
                    lower.as_str(),
                    "inherit" | "initial" | "unset" | "revert" | "revert-layer"
                ) || parse_alignment(&key, value).is_some()
            }
            "flex-flow" => parse_flex_flow(value).is_some(),
            "flex-direction" => matches!(
                lower.as_str(),
                "row" | "row-reverse" | "column" | "column-reverse"
            ),
            "flex-wrap" => matches!(
                lower.split_whitespace().collect::<Vec<_>>().as_slice(),
                ["wrap" | "nowrap" | "wrap-reverse" | "balance"]
                    | ["wrap" | "wrap-reverse", "balance"]
                    | ["balance", "wrap" | "wrap-reverse"]
            ),
            "appearance" | "-webkit-appearance" | "-moz-appearance" => {
                matches!(lower.as_str(), "none" | "auto" | "button")
            }
            "position-area"
            | "corner-shape"
            | "contain-intrinsic-size"
            | "content-visibility"
            | "-webkit-overflow-scrolling"
            | "-webkit-nbsp-mode" => false,
            "text-wrap" | "text-wrap-mode" => matches!(lower.as_str(), "wrap" | "nowrap"),
            "overflow" | "overflow-x" | "overflow-y" | "overflow-inline" | "overflow-block" => {
                matches!(
                    lower.as_str(),
                    "visible" | "hidden" | "scroll" | "auto" | "clip"
                )
            }
            _ => return Err(ParseError::unexpected_token()),
        })
    })
}
#[test]
fn conditional_rules_and_declarations() {
    let css = "@supports (display:grid) and (not (content-visibility:hidden)) {
        .x {color:red; @supports (color:color-mix(in lab, red, blue)) {color:green}
        @supports (color:color-mix(in oklab, red, blue)) {color:blue} }
    }";
    let rules = parse(css, 0).unwrap();
    let values: Vec<_> = rules
        .iter()
        .flat_map(|r| r.values.iter().map(|d| d.source.as_str()))
        .collect();
    assert_eq!(values, ["red", "blue"]);
    for invalid in [
        "(display:grid) or (display:flex) and (color:red)",
        "(unknown:value)",
        "not (display:grid) or (display:block)",
    ] {
        assert!(parse(&format!("@supports {invalid} {{ .x {{ color:red }} }}"), 0).is_err());
    }
}

#[test]
fn selector_query_uses_the_real_matching_grammar() {
    let css = "@supports selector(:has(*)) {.x{color:green}}
             @supports selector(:unknown-widget) {.x{color:red}}
             @supports not selector(:unknown-widget) {.x{color:blue}}";
    let rules = parse(css, 0).unwrap();
    assert_eq!(
        rules
            .iter()
            .flat_map(|r| r.values.iter().map(|d| d.source.as_str()))
            .collect::<Vec<_>>(),
        ["green", "blue"]
    );
}

#[test]
fn size_and_system_font_queries_distinguish_known_fallbacks() {
    for (test, expected) in [
        ("inline-size:1rem", true),
        ("flex-flow:inherit", true),
        ("place-items:safe center unsafe end", true),
        ("place-content:space-between safe center", true),
        ("place-content:safe space-between", false),
        ("place-self:inherit", true),
        ("justify-items:auto", false),
        ("align-self:safe end start", false),
        ("box-sizing:unset", true),
        ("min-inline-size:inherit", true),
        ("max-height:initial", true),
        ("width:unset", true),
        ("block-size:-1px", false),
        ("min-width:12%", true),
        ("max-height:none", true),
        ("max-block-size:stretch", false),
        ("width:3deg", false),
        ("font:menu", false),
        ("font:italic bold 12pt/150% Arial, sans-serif", true),
        ("font:italic italic 12px Arial", false),
        ("font:12px/1.5", false),
        ("font:inherit", true),
    ] {
        let css = format!(
            "@supports ({test}) {{ .yes {{ color:red }} }} @supports not ({test}) {{ .no {{ color:blue }} }}"
        );
        let rules = parse(&css, 0).unwrap();
        assert_eq!(rules.len(), 1);
        assert_eq!(
            rules[0].class,
            if expected { "yes" } else { "no" },
            "{test}"
        );
    }
}

#[test]
fn supports_atomic_and_flex_layout_values() {
    let rules = parse("@supports (flex-flow:wrap COLUMN) and (display:inline-grid) and (box-sizing:border-box) and (flex-direction:column-reverse) and (flex-wrap:wrap-reverse) {.a { color:red }}
    @supports (flex-flow:row column) or (flex-flow:nowrap wrap) or (flex-wrap:nowrap balance) or (box-sizing:padding-box) {.b {color:blue}}", 0).unwrap();
    assert_eq!(
        rules
            .iter()
            .flat_map(|r| &r.values)
            .map(|v| v.source.as_str())
            .collect::<Vec<_>>(),
        ["red"]
    );
}

#[test]
fn variant_queries_validate_the_same_slots_as_text_shaping() {
    let rules=parse("@supports (font-variant: tabular-nums common-ligatures) and (font-variant-east-asian: ruby jis04) { .x {color:red} }
        @supports (font-variant: ordinal normal) or (font-variant-numeric: lining-nums oldstyle-nums) { .x {color:blue} }",0).unwrap();
    assert_eq!(
        rules
            .iter()
            .flat_map(|r| &r.values)
            .map(|d| d.source.as_str())
            .collect::<Vec<_>>(),
        ["red"]
    );
}

#[test]
fn spacing_queries_validate_sides_signs_and_units() {
    let rules=parse("@supports (gap:normal 2rem) and (grid-row-gap:0) and (grid-column-gap:5%) and (padding-inline:1em 4pt) and (margin: auto -2px 0 3%) and (inset: auto -10vh) and (left:inherit) {.x{color:red}}
    @supports (gap:-1px) or (gap:1vw) or (column-gap:2px 3px) or (padding:1px -2%) or (padding-top:auto) or (margin-block:0 0 0) or (margin:initial 0) or (inset:1deg) {.x{color:blue}}
    @supports not (gap:normal auto) {.x{color:green}}",0).unwrap();
    assert_eq!(
        rules
            .iter()
            .flat_map(|r| &r.values)
            .map(|v| v.source.as_str())
            .collect::<Vec<_>>(),
        ["red", "green"]
    );
    assert!(parse("@supports (gap:calc(1px + 2px)) {.x{color:red}}", 0).is_err());
}
