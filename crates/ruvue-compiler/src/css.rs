//! CSS Syntax tokenization, stylesheet and declaration parsing are provided by cssparser.
use super::*;
use cssparser::{
    AtRuleParser, CowRcStr, DeclarationParser, ParseError, ParseErrorKind, Parser, ParserState,
    QualifiedRuleParser, RuleBodyItemParser, RuleBodyParser, StyleSheetParser, Token,
};

type Parsed<T> = std::result::Result<T, ParseError<Error>>;

struct Sheet {
    animations: std::collections::HashMap<String, Vec<(u8, String, String)>>,
    base: usize,
    allow_media: bool,
    depth: usize,
}
struct Properties(usize);

fn fail(error: ParseError<Error>, at: usize) -> Error {
    match error.kind {
        ParseErrorKind::Custom(e) => e,
        _ => Error::new(at, "Invalid CSS rule or declaration"),
    }
}
// Cache syntax only. Imports, ownership and file reads are deliberately resolved
// on every build, including when an editor preserves timestamps or file lengths.
#[derive(Clone, Copy, Debug, Default)]
pub struct CacheStats {
    pub parses: usize,
    pub hits: usize,
    pub source_bytes: usize,
    pub entries: usize,
}
struct Cached {
    source: String,
    base: usize,
    rules: Vec<StyleRule>,
    declarations: usize,
}
#[derive(Default)]
struct Cache {
    recent: std::collections::VecDeque<Cached>,
    stats: CacheStats,
    declarations: usize,
}
thread_local! {static CACHE: std::cell::RefCell<Cache> = std::cell::RefCell::default();}
pub fn cache_stats() -> CacheStats {
    CACHE.with_borrow(|c| c.stats)
}
pub fn parse(css: &str, base: usize) -> Result<Vec<StyleRule>> {
    if css.trim().is_empty() {
        return Ok(Vec::new());
    }
    CACHE.with_borrow_mut(|cache| {
        if let Some(i) = cache
            .recent
            .iter()
            .position(|e| e.base == base && e.source == css)
        {
            let entry = cache.recent.remove(i).unwrap();
            let rules = entry.rules.clone();
            cache.recent.push_front(entry);
            cache.stats.hits += 1;
            return Ok(rules);
        }
        cache.stats.parses += 1;
        let rules = parse_rules(css, base)?;
        let declarations = rules.iter().map(|r| 1 + r.values.len()).sum::<usize>();
        const MAX_BYTES: usize = 1024 * 1024;
        const MAX_ITEMS: usize = 8192;
        if css.len() <= MAX_BYTES && declarations <= MAX_ITEMS {
            while cache.recent.len() >= 128
                || cache.stats.source_bytes + css.len() > MAX_BYTES
                || cache.declarations + declarations > MAX_ITEMS
            {
                let old = cache.recent.pop_back().unwrap();
                cache.stats.source_bytes -= old.source.len();
                cache.declarations -= old.declarations;
            }
            cache.recent.push_front(Cached {
                source: css.to_string(),
                base,
                rules: rules.clone(),
                declarations,
            });
            cache.declarations += declarations;
            cache.stats.source_bytes += css.len();
            cache.stats.entries = cache.recent.len();
        }
        Ok(rules)
    })
}
fn parse_rules(css: &str, base: usize) -> Result<Vec<StyleRule>> {
    let mut parser = Parser::new(css);
    let mut rules = vec![];
    let mut sheet = Sheet {
        animations: Default::default(),
        base,
        allow_media: true,
        depth: 0,
    };
    for rule in StyleSheetParser::new(&mut parser, &mut sheet) {
        rules.extend(rule.map_err(|(err, text, _)| {
            fail(err, base + (text.as_ptr() as usize - css.as_ptr() as usize))
        })?);
    }
    for d in rules.iter_mut().flat_map(|r| &mut r.values) {
        if d.name == "animation" && d.source != "none" {
            let name = d.source.split_whitespace().next().unwrap_or_default();
            d.keyframes = Some(
                sheet
                    .animations
                    .get(name)
                    .ok_or_else(|| {
                        Error::new(d.byte, "Expected a keyframes name in the same stylesheet")
                    })?
                    .clone(),
            );
        }
    }
    Ok(rules)
}
impl Sheet {
    fn selector(&self, p: &mut Parser<'_>, escapes: bool) -> Parsed<(String, Option<usize>)> {
        let mut class = String::new();
        loop {
            if escapes {
                for name in ["global", "deep"] {
                    if p.try_parse(|q| {
                        q.expect_colon()?;
                        q.expect_function_matching(name)
                    })
                    .is_err()
                    {
                        continue;
                    }
                    if name == "global" && !class.is_empty() {
                        return Err(ParseError::unexpected_token());
                    }
                    if name == "deep" && class.is_empty() {
                        class.push_str("@scope ")
                    }
                    let count = class.split_whitespace().count();
                    let (inner, _) = p.parse_nested_block(|q| self.selector(q, false))?;
                    p.expect_exhausted()?;
                    class.push_str(&inner);
                    return Ok((class, Some(count)));
                }
            }
            if p.try_parse(|p| p.expect_colon()).is_ok() {
                p.expect_ident_matching("root")?;
                class.push_str("@root");
                if p.is_exhausted() {
                    break;
                }
                if self.allow_media && p.try_parse(|p| p.expect_delim('>')).is_ok() {
                    class.push('>');
                } else {
                    p.expect_whitespace()?;
                }
                class.push(' ');
                continue;
            }
            if p.try_parse(|p| p.expect_delim('.')).is_err() {
                class.push('@');
            }
            let ident = p.expect_ident_cloned()?;
            if ident.contains([' ', ':', '>']) {
                return Err(ParseError::unexpected_token());
            }
            class.push_str(&ident);
            while p
                .try_parse(|p| {
                    let t = p.next_including_whitespace_and_comments()?;
                    if matches!(t, Token::Delim('.')) {
                        Ok(())
                    } else {
                        Err(ParseError::<Error>::unexpected_token())
                    }
                })
                .is_ok()
            {
                class.push('.');
                let atom = p.expect_ident_cloned()?;
                if atom.contains('>') {
                    return Err(ParseError::unexpected_token());
                }
                class.push_str(&atom);
            }
            if let Ok(state) = p.try_parse(|p| {
                p.expect_colon()?;
                p.expect_ident_cloned()
            }) {
                if !(matches!(&*state, "hover" | "active" | "focus-visible" | "disabled")
                    || self.allow_media
                        && matches!(
                            &*state,
                            "focus-within"
                                | "focus"
                                | "first-child"
                                | "last-child"
                                | "first-of-type"
                                | "last-of-type"
                        ))
                {
                    return Err(ParseError::unexpected_token());
                }
                class.push(':');
                class.push_str(&state);
                if self.allow_media
                    && matches!(&*state, "focus" | "focus-visible" | "focus-within")
                    && p.try_parse(|p| {
                        p.expect_colon()?;
                        p.expect_function_matching("input-modality")
                    })
                    .is_ok()
                {
                    p.parse_nested_block(|arg| {
                        arg.expect_ident_matching("keyboard")?;
                        Ok(())
                    })?;
                    class.push_str(":input-modality(keyboard)");
                }
            } else if self.allow_media
                && p.try_parse(|p| {
                    p.expect_colon()?;
                    p.expect_function_matching("nth-child")
                })
                .is_ok()
            {
                p.parse_nested_block(|arg| match arg.expect_integer()? {
                    2 => Ok(()),
                    _ => Err(ParseError::unexpected_token()),
                })?;
                class.push_str(":nth-child(2)");
            }
            if p.try_parse(|p| {
                p.expect_colon()?;
                p.expect_colon()
            })
            .is_ok()
            {
                p.expect_ident_matching("placeholder")?;
                class.push_str("::placeholder");
                break;
            }
            if p.is_exhausted() {
                break;
            }
            // Keep a direct-child edge on the preceding compound. Whitespace
            // alone denotes a descendant and keeps the existing IR spelling.
            if self.allow_media && p.try_parse(|p| p.expect_delim('>')).is_ok() {
                class.push('>');
            } else if p.try_parse(|p| p.expect_whitespace().map(|_| ())).is_err() {
                // An attached :deep() still introduces a strict descendant.
                let state = p.state();
                p.expect_colon()?;
                p.expect_function_matching("deep")?;
                p.reset(&state);
            }
            class.push(' ');
        }
        Ok((class, None))
    }
}
impl<'i> QualifiedRuleParser<'i> for Sheet {
    type Prelude = Vec<(String, Option<usize>)>;
    type QualifiedRule = Vec<StyleRule>;
    type Error = Error;
    fn parse_prelude(&mut self, p: &mut Parser<'i>) -> Parsed<Self::Prelude> {
        p.parse_comma_separated(|selector| self.selector(selector, true))
    }
    fn parse_block(
        &mut self,
        selectors: Self::Prelude,
        start: &ParserState,
        p: &mut Parser<'i>,
    ) -> Parsed<Vec<StyleRule>> {
        let mut values = vec![];
        let byte = self.base + start.position().byte_index();
        let mut declarations = Properties(self.base);
        for decl in RuleBodyParser::new(p, &mut declarations) {
            values.extend(decl.map_err(|(err, _, _)| ParseError::custom(fail(err, byte)))?);
        }
        // Preserve the source position while matching and ranking each branch
        // independently. A non-matching branch cannot raise specificity.
        let mut rules = Vec::with_capacity(selectors.len());
        let mut selectors = selectors.into_iter().peekable();
        while let Some((class, local_prefix)) = selectors.next() {
            rules.push(StyleRule {
                class,
                local_prefix,
                layer: vec![],
                layer_rank: 0,
                default_rule: false,
                byte,
                values: if selectors.peek().is_some() {
                    values.clone()
                } else {
                    std::mem::take(&mut values)
                },
                media: None,
                reduced_motion: None,
                scope: Some(0),
                origin: None,
            });
        }
        Ok(rules)
    }
}
enum Group {
    Motion(bool),
    Keyframes(String),
    Media(bool, u32),
    Layers(Vec<Vec<String>>),
}
pub(super) fn layer_name(q: &mut Parser<'_>) -> Parsed<Vec<String>> {
    let mut path = vec![];
    loop {
        let part = q.expect_ident_cloned()?.to_string();
        if matches!(
            part.to_ascii_lowercase().as_str(),
            "initial" | "inherit" | "unset" | "revert" | "revert-layer" | "default"
        ) {
            return Err(ParseError::unexpected_token());
        }
        if path.len() >= 32 {
            return Err(ParseError::unexpected_token());
        }
        path.push(part);
        if q.is_exhausted() {
            break;
        }
        q.expect_delim('.')?;
    }
    Ok(path)
}
pub(super) fn marker(layer: Vec<String>, byte: usize) -> StyleRule {
    StyleRule {
        layer,
        byte,
        layer_rank: 0,
        class: String::new(),
        scope: None,
        local_prefix: None,
        origin: None,
        media: None,
        reduced_motion: None,
        default_rule: false,
        values: vec![],
    }
}
impl<'i> AtRuleParser<'i> for Sheet {
    type Prelude = Group;
    type AtRule = Vec<StyleRule>;
    type Error = Error;
    fn parse_prelude(&mut self, name: CowRcStr<'i>, p: &mut Parser<'i>) -> Parsed<Self::Prelude> {
        if self.depth >= 32 {
            return Err(ParseError::unexpected_token());
        }
        if name.eq_ignore_ascii_case("layer") {
            let names = p.parse_comma_separated(layer_name)?;
            return Ok(Group::Layers(names));
        }
        if self.depth == 0 && name.eq_ignore_ascii_case("keyframes") {
            return Ok(Group::Keyframes(p.expect_ident_cloned()?.to_string()));
        }
        if !self.allow_media || name != "media" {
            return Err(ParseError::unexpected_token());
        }
        p.expect_parenthesis_block()?;
        p.parse_nested_block(|q| {
            let min = match &**q.expect_ident()? {
                "prefers-reduced-motion" => {
                    q.expect_colon()?;
                    return match &**q.expect_ident()? {
                        "reduce" => Ok(Group::Motion(true)),
                        "no-preference" => Ok(Group::Motion(false)),
                        _ => Err(ParseError::unexpected_token()),
                    };
                }
                "min-width" => true,
                "max-width" => false,
                _ => return Err(ParseError::unexpected_token()),
            };
            q.expect_colon()?;
            match q.next()? {
                Token::Dimension {
                    int_value: Some(n),
                    unit,
                    ..
                } if *n >= 0 && unit.eq_ignore_ascii_case("px") => Ok(Group::Media(min, *n as u32)),
                _ => Err(ParseError::unexpected_token()),
            }
        })
    }
    fn rule_without_block(
        &mut self,
        group: Group,
        start: &ParserState,
    ) -> std::result::Result<Vec<StyleRule>, ()> {
        let Group::Layers(names) = group else {
            return Err(());
        };
        Ok(names
            .into_iter()
            .map(|n| marker(n, self.base + start.position().byte_index()))
            .collect())
    }
    fn parse_block(
        &mut self,
        media: Self::Prelude,
        start: &ParserState,
        p: &mut Parser<'i>,
    ) -> Parsed<Vec<StyleRule>> {
        let mut result = vec![];
        if let Group::Keyframes(name) = &media {
            let mut frames = vec![];
            while !p.is_exhausted() {
                let at = match p.next()? {
                    Token::Ident(s) if *s == "from" => 0,
                    Token::Ident(s) if *s == "to" => 100,
                    Token::Percentage { unit_value, .. } if [0., 0.5, 1.].contains(unit_value) => {
                        (*unit_value * 100.) as u8
                    }
                    _ => return Err(ParseError::unexpected_token()),
                };
                p.expect_curly_bracket_block()?;
                let d = p.parse_nested_block(|q| {
                    let mut props = Properties(self.base);
                    let mut body = RuleBodyParser::new(q, &mut props);
                    let Some(Ok(mut values)) = body.next() else {
                        return Err(ParseError::unexpected_token());
                    };
                    if body.next().is_some() || values.len() != 1 || values[0].important {
                        return Err(ParseError::unexpected_token());
                    }
                    Ok(values.remove(0))
                })?;
                frames.push((at, d.name, d.source));
            }
            frames.sort_by_key(|f| f.0);
            self.animations.insert(name.clone(), frames);
            return Ok(result);
        }
        let mut nested = Sheet {
            animations: Default::default(),
            base: self.base,
            allow_media: self.allow_media && matches!(media, Group::Layers(_)),
            depth: self.depth + 1,
        };
        if let Group::Layers(names) = &media {
            if names.len() != 1 {
                return Err(ParseError::unexpected_token());
            }
            result.push(marker(
                names[0].clone(),
                self.base + start.position().byte_index(),
            ));
        }
        for item in StyleSheetParser::new(p, &mut nested) {
            let mut rules = item.map_err(|(e, _, _)| {
                ParseError::custom(fail(e, self.base + start.position().byte_index()))
            })?;
            for r in &mut rules {
                match &media {
                    Group::Motion(reduce) => r.reduced_motion = Some(*reduce),
                    Group::Keyframes(_) => unreachable!(),
                    Group::Media(min, n) => r.media = Some((*min, *n)),
                    Group::Layers(names) => {
                        r.layer.splice(0..0, names[0].clone());
                    }
                }
            }
            result.extend(rules);
        }
        Ok(result)
    }
}
impl<'i> AtRuleParser<'i> for Properties {
    type Prelude = ();
    type AtRule = Vec<Declaration>;
    type Error = Error;
}
impl<'i> QualifiedRuleParser<'i> for Properties {
    type Prelude = ();
    type QualifiedRule = Vec<Declaration>;
    type Error = Error;
}
impl<'i> RuleBodyItemParser<'i, Vec<Declaration>, Error> for Properties {
    fn parse_declarations(&self) -> bool {
        true
    }
    fn parse_qualified(&self) -> bool {
        false
    }
}
impl<'i> DeclarationParser<'i> for Properties {
    type Declaration = Vec<Declaration>;
    type Error = Error;
    fn parse_value(
        &mut self,
        name: CowRcStr<'i>,
        p: &mut Parser<'i>,
        start: &ParserState,
    ) -> Parsed<Vec<Declaration>> {
        let at = self.0 + start.position().byte_index();
        let mut parts = vec![];
        let mut important = false;
        while !p.is_exhausted() {
            p.skip_whitespace();
            let pos = p.position();
            let token = p.next()?;
            if matches!(token, Token::Delim('!')) {
                p.expect_ident_matching("important")?;
                p.expect_exhausted()?;
                important = true;
                break;
            }
            if token.is_parse_error() {
                return Err(ParseError::unexpected_token());
            }
            if matches!(
                token,
                Token::Function(_) | Token::ParenthesisBlock | Token::SquareBracketBlock
            ) {
                p.parse_nested_block(|q| {
                    while q.next().is_ok() {}
                    Ok(())
                })?;
            }
            parts.push(p.slice_from(pos).trim());
        }
        let mut out = declaration(&name, &parts, at).map_err(ParseError::custom)?;
        for d in &mut out {
            d.important = important
        }
        Ok(out)
    }
}
fn declaration(key: &str, parts: &[&str], at: usize) -> Result<Vec<Declaration>> {
    let joined = parts.join(" ");
    let val = joined.as_str();
    let invalid = || Error::new(at, format!("Unsupported CSS declaration {key}: {val}"));
    if val.is_empty() {
        return Err(invalid());
    }
    let mut values = vec![];
    let mut push = |name: &str, value: &str| values.push(Declaration::new(name, value, at));
    if matches!(key, "grid-row" | "grid-column")
        && (parts
            .iter()
            .all(|x| matches!(*x, "/" | "span") || x.parse::<u16>().is_ok())
            && parts[0] != "span")
    {
        let mut input = Parser::new(val);
        let positive = |p: &mut Parser<'_>| {
            u16::try_from(p.expect_integer().ok()?)
                .ok()
                .filter(|n| *n > 0)
        };
        let start = positive(&mut input).ok_or_else(invalid)?;
        let span = if input.is_exhausted() {
            1
        } else {
            input.expect_delim('/').map_err(|_| invalid())?;
            let relative = input.try_parse(|p| p.expect_ident_matching("span")).is_ok();
            let n = positive(&mut input).ok_or_else(invalid)?;
            input.expect_exhausted().map_err(|_| invalid())?;
            if relative {
                n
            } else {
                n.checked_sub(start)
                    .filter(|s| *s > 0)
                    .ok_or_else(invalid)?
            }
        };
        (start - 1).checked_add(span).ok_or_else(invalid)?;
        let mut d = Declaration::new(key, val, at);
        d.domain = Domain::Grid;
        d.value = Measure::GridPlacement { start, span };
        values.push(d);
        return Ok(values);
    }

    match (key, parts) {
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

    Ok(values)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selector_lists_keep_branches_and_declaration_locations() {
        let css = ":root, .panel button:hover, /* , */ input::placeholder { color: var(--a, red) }";
        let rules = parse(css, 9).unwrap();
        assert_eq!(
            rules.iter().map(|r| r.class.as_str()).collect::<Vec<_>>(),
            ["@root", "panel @button:hover", "@input::placeholder"]
        );
        for rule in rules {
            assert_eq!(rule.byte, 9);
            assert_eq!(rule.values[0].byte, 9 + css.find("color").unwrap());
            assert_eq!(rule.values[0].source, "var(--a, red)");
        }
        let media = parse("@media (min-width: 1px) { .a, .b { width: 1px } }", 0).unwrap();
        assert_eq!(media.len(), 2);
        assert!(media.iter().all(|rule| rule.media == Some((true, 1))));
    }

    #[test]
    fn invalid_selector_list_branches_reject_the_entire_rule() {
        for list in [
            ", .a",
            ".a,",
            ".a, , .b",
            ".a, .b > > .c",
            ".a, .b >",
            ".a, .b + .c",
            ".a, .b:unknown",
        ] {
            assert!(
                parse(&format!("{list} {{ color: red }}"), 0).is_err(),
                "{list}"
            );
        }
    }

    #[test]
    fn delimiters_inside_tokens_do_not_split_rules_or_declarations() {
        let css =
            r#"/* α */ .card { font-family: "a; } /* b */"; /* ; */ color: rgb(1 2 3 / 50%); }"#;
        let rules = parse(css, 11).unwrap();
        assert_eq!(rules.len(), 1);
        let values = &rules[0].values;
        assert_eq!(values.len(), 2);
        assert_eq!(values[0].source, r#""a; } /* b */""#);
        assert_eq!(values[1].byte, 11 + css.find("color").unwrap());
        assert_eq!(values[1].source, "rgb(1 2 3 / 50%)");
    }

    #[test]
    fn media_accepts_single_width_or_motion_queries() {
        let rule = parse(
            "@media (prefers-reduced-motion: reduce) { .a { opacity: 1 } }",
            0,
        )
        .unwrap();
        assert_eq!(rule[0].reduced_motion, Some(true));
        assert!(
            parse(
                "@media (prefers-reduced-motion: fast) { .a { opacity: 1 } }",
                0
            )
            .is_err()
        );
        let css = "@media (max-width: 480px) { .card { width: 40vw } }";
        assert_eq!(parse(css, 0).unwrap()[0].media, Some((false, 480)));
        assert!(parse(&css.replace("480px", "30em"), 0).is_err());
        assert!(parse(&format!("@media (min-width: 1px) {{ {css} }}"), 0).is_err());
        assert!(parse(".card + .inner { color: red }", 0).is_err());
        for selector in [
            ".card > .inner",
            ".card>.inner",
            ".card> .inner",
            ".card >.inner",
        ] {
            let rules = parse(&format!("{selector} {{ color: red }}"), 0).unwrap();
            assert_eq!(rules[0].class, "card> inner");
        }
    }
}

#[cfg(test)]
mod cache_tests {
    use super::*;
    #[test]
    fn repeated_edits_cannot_grow_the_parse_cache_without_bound() {
        for n in 0..300 {
            parse(&format!(".item {{ width:{n}px }}"), 0).unwrap();
        }
        let stats = cache_stats();
        assert_eq!(stats.entries, 128);
        assert!(stats.source_bytes <= 1024 * 1024);
        let mut rules = parse(".sample {height:10px}", 10).unwrap();
        rules[0].scope = Some(8);
        assert_eq!(
            parse(".sample {height:10px}", 10).unwrap()[0].scope,
            Some(0)
        );
        assert_eq!(parse(".sample {height:10px}", 21).unwrap()[0].byte, 21);
    }
}
