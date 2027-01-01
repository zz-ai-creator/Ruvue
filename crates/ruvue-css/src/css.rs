//! CSS Syntax tokenization, stylesheet and declaration parsing are provided by cssparser.
use super::*;
use cssparser::{
    AtRuleParser, CowRcStr, DeclarationParser, ParseError, ParseErrorKind, Parser, ParserState,
    QualifiedRuleParser, RuleBodyItemParser, RuleBodyParser, StyleSheetParser, Token,
};

type Parsed<T> = std::result::Result<T, ParseError<Error>>;

#[derive(Default)]
pub struct Recovery {
    pub rules: usize,
    pub declarations: usize,
    pub first: Option<Error>,
    pub trace: Option<fn(&str, usize)>,
}
impl Recovery {
    fn record(&mut self, error: Error, stage: &'static str) {
        if let Some(trace) = self.trace {
            trace(stage, error.offset);
        }
        if matches!(stage, "declaration" | "animation") {
            self.declarations += 1
        } else {
            self.rules += 1
        }
        self.first.get_or_insert(error);
    }
}

struct Sheet<'a> {
    in_scope: bool,
    recovery: Option<&'a mut Recovery>,
    source: &'a str,
    animations: Vec<Keyframes>,
    base: usize,
    allow_media: bool,
    depth: usize,
}
type Selectors = Vec<(String, Option<usize>)>;
struct Properties<'a, 's> {
    base: usize,
    parent: Option<(&'a mut Sheet<'s>, &'a Selectors)>,
    nested: Vec<StyleRule>,
}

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
    frames: Vec<Keyframes>,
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
/// Leading statements whose order matters while resolving external styles.
#[derive(Debug)]
pub enum SheetPrefix {
    LayerOrder(Vec<StyleRule>),
    Import {
        path: String,
        layer: Option<Vec<String>>,
    },
}

/// Read one leading statement and its consumed byte count. Leave the first
/// ordinary rule (including a layer block) untouched for the sheet parser.
/// Resolve each import before reading the next statement to preserve errors.
pub fn sheet_prefix(text: &str, base: usize) -> Result<Option<(usize, SheetPrefix)>> {
    let mut p = Parser::new(text);
    match p.next() {
        Ok(Token::AtKeyword(k)) if k.eq_ignore_ascii_case("layer") => {
            while let Ok(t) = p.next() {
                if matches!(t, Token::Semicolon | Token::CurlyBracketBlock) {
                    break;
                }
            }
            let end = p.position().byte_index();
            if text[..end].ends_with(';') {
                return Ok(Some((
                    end,
                    SheetPrefix::LayerOrder(parse(&text[..end], base)?),
                )));
            }
            Ok(None)
        }
        Ok(Token::AtKeyword(k)) if k.eq_ignore_ascii_case("import") => {
            let bad = || {
                Error::new(
                    base,
                    "Expected @import with a quoted CSS path and a semicolon before rules",
                )
            };
            let path = p.expect_string_cloned().map_err(|_| bad())?;
            let layer = if p.try_parse(|p| p.expect_function_matching("layer")).is_ok() {
                Some(p.parse_nested_block(layer_name).map_err(|_| bad())?)
            } else {
                None
            };
            p.expect_semicolon().map_err(|_| bad())?;
            Ok(Some((
                p.position().byte_index(),
                SheetPrefix::Import {
                    path: path.to_string(),
                    layer,
                },
            )))
        }
        _ => Ok(None),
    }
}

pub fn parse(css: &str, base: usize) -> Result<Vec<StyleRule>> {
    let (mut rules, frames) = cached(css, base)?;
    bind_frames(&mut rules, &frames, None)?;
    Ok(rules)
}
fn cached(css: &str, base: usize) -> Result<(Vec<StyleRule>, Vec<Keyframes>)> {
    if css.trim().is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }
    CACHE.with_borrow_mut(|cache| {
        if let Some(i) = cache
            .recent
            .iter()
            .position(|e| e.base == base && e.source == css)
        {
            let entry = cache.recent.remove(i).unwrap();
            let rules = (entry.rules.clone(), entry.frames.clone());
            cache.recent.push_front(entry);
            cache.stats.hits += 1;
            return Ok(rules);
        }
        cache.stats.parses += 1;
        let (rules, frames) = collect_rules(css, base, None)?;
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
                frames: frames.clone(),
                declarations,
            });
            cache.declarations += declarations;
            cache.stats.source_bytes += css.len();
            cache.stats.entries = cache.recent.len();
        }
        Ok((rules, frames))
    })
}
/// Cache strict syntax only. A recovering parse belongs to the current source.
pub fn sheet(
    css: &str,
    base: usize,
    recovery: Option<&mut Recovery>,
) -> Result<(Vec<StyleRule>, Vec<Keyframes>)> {
    match (cached(css, base), recovery) {
        (Err(_), Some(report)) => collect_rules(css, base, Some(report)),
        (result, _) => result,
    }
}

#[cfg(test)]
fn parse_rules(
    css: &str,
    base: usize,
    mut recovery: Option<&mut Recovery>,
) -> Result<Vec<StyleRule>> {
    let (mut rules, frames) = collect_rules(css, base, recovery.as_deref_mut())?;
    match recovery {
        Some(r) => bind_frames(&mut rules, &frames, Some(&mut |e| r.record(e, "animation")))?,
        None => bind_frames(&mut rules, &frames, None)?,
    }
    Ok(rules)
}
fn collect_rules(
    css: &str,
    base: usize,
    recovery: Option<&mut Recovery>,
) -> Result<(Vec<StyleRule>, Vec<Keyframes>)> {
    let mut parser = Parser::new(css);
    let mut rules = vec![];
    let mut sheet = Sheet {
        in_scope: false,
        recovery,
        source: css,
        animations: Default::default(),
        base,
        allow_media: true,
        depth: 0,
    };
    let mut iter = StyleSheetParser::new(&mut parser, &mut sheet);
    while let Some(rule) = iter.next() {
        match rule {
            Ok(items) => rules.extend(items),
            Err((err, text, _)) => {
                let error = fail(err, base + (text.as_ptr() as usize - css.as_ptr() as usize));
                if let Some(report) = iter.parser.recovery.as_deref_mut() {
                    report.record(error, "rule");
                } else {
                    return Err(error);
                }
            }
        }
    }
    Ok((rules, sheet.animations))
}
pub fn bind_frames(
    rules: &mut [StyleRule],
    frames: &[Keyframes],
    mut warn: Option<&mut dyn FnMut(Error)>,
) -> Result<()> {
    for rule in rules {
        let mut invalid = None;
        rule.values.retain_mut(|d| {
            if !matches!(d.name.as_str(), "animation" | "animation-name")
                || matches!(
                    d.source.trim().to_ascii_lowercase().as_str(),
                    "none" | "initial" | "unset" | "inherit" | "revert" | "revert-layer"
                )
            {
                return true;
            }
            let dynamic = d.source.contains("var(");
            let names: Vec<_> = d
                .source
                .split(|c: char| c.is_whitespace() || c == ',')
                .collect();
            let sets: Vec<_> = frames
                .iter()
                .filter(|set| dynamic || names.contains(&set.name.as_str()))
                .cloned()
                .collect();
            if !sets.is_empty() || dynamic {
                d.keyframes = Some(sets);
                return true;
            }
            let error = Error::new(d.byte, "Expected a keyframes name in the same style scope");
            if let Some(report) = warn.as_deref_mut() {
                report(error);
            } else {
                invalid.get_or_insert(error);
            }
            false
        });
        if let Some(err) = invalid {
            return Err(err);
        }
    }
    Ok(())
}
impl Sheet<'_> {
    fn selector(&self, p: &mut Parser<'_>, escapes: bool) -> Parsed<(String, Option<usize>)> {
        let mut class = String::new();
        loop {
            let sibling = if self.allow_media
                && let Ok((sources, op)) = p.try_parse(|q| -> Parsed<_> {
                    let sources = if let Ok(exclusion) = q.try_parse(negated_sibling_rank) {
                        vec![exclusion]
                    } else {
                        let RelativeCompound {
                            position,
                            mut alternatives,
                        } = relative_compound(q, true)?;
                        if let Some((axis, a, b)) = position {
                            let rank = format!("@rank({},{a},{b})", 5 + axis);
                            if alternatives.is_empty() {
                                alternatives.push(rank);
                            } else {
                                for source in &mut alternatives {
                                    source.push('&');
                                    source.push_str(&rank);
                                }
                            }
                        }
                        alternatives
                    };
                    let op = match q.next()? {
                        Token::Delim('+') => "prev",
                        Token::Delim('~') => "earlier",
                        _ => return Err(ParseError::unexpected_token()),
                    };
                    Ok((sources, op))
                }) {
                Some(format!(".{}", sibling_choices(op, sources)))
            } else {
                None
            };
            if escapes && sibling.is_none() {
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
            if self.allow_media
                && let Ok(side) = p.try_parse(generated_side)
            {
                class.push_str("@*");
                if let Some(condition) = sibling {
                    class.push_str(&condition);
                }
                class.push_str(side);
                break;
            }
            if self.allow_media && p.try_parse(placeholder).is_ok() {
                class.push_str("@*");
                if let Some(condition) = sibling {
                    class.push_str(&condition);
                }
                class.push_str("::placeholder");
                break;
            }
            let bare_state = self.allow_media && {
                let start = p.state();
                let found = p.try_parse(state_name).is_ok();
                p.reset(&start);
                found
            };
            if bare_state || p.try_parse(|p| p.expect_delim('*')).is_ok() {
                class.push_str("@*");
            } else if let Ok(atom) = p.try_parse(|q| -> Parsed<_> {
                match q.next()? {
                    Token::IDHash(id) => id_atom(id),
                    _ => Err(ParseError::unexpected_token()),
                }
            }) {
                class.push_str(&atom);
            } else if p.try_parse(|q| q.expect_square_bracket_block()).is_ok() {
                class.push_str(&p.parse_nested_block(attribute_atom)?);
            } else if p.try_parse(|q| q.expect_colon()).is_ok() {
                if self.in_scope && p.try_parse(|q| q.expect_ident_matching("scope")).is_ok() {
                    class.push_str("@scope");
                } else if p.try_parse(|q| q.expect_ident_matching("root")).is_ok() {
                    class.push_str("@root");
                } else {
                    class.push_str(&logical(p, 0, None, self.in_scope)?);
                }
            } else {
                let is_class = p.try_parse(|p| p.expect_delim('.')).is_ok();
                if !is_class {
                    class.push('@');
                }
                let ident = p.expect_ident_cloned()?;
                if ident.contains([' ', '>', '\u{1f}']) || (!is_class && ident.contains(':')) {
                    return Err(ParseError::unexpected_token());
                }
                // Keep escaped class colons distinct from pseudo-class separators in the IR.
                class.push_str(&ident.replace(':', "\u{1f}"));
            }
            while let Ok(atom) = p.try_parse(|q| attached_atom(q, None)) {
                class.push('.');
                class.push_str(&atom);
            }
            if let Some(condition) = sibling {
                class.push_str(&condition);
            }
            if self.allow_media
                && let Ok(side) = p.try_parse(generated_side)
            {
                class.push_str(side);
                break;
            }
            if let Ok(state) = p.try_parse(|p| {
                p.expect_colon()?;
                pseudo_name(p)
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
                // The state suffix is stored after the compound even when
                // attribute or class tests follow it in the source.
                while let Ok(atom) = p.try_parse(|q| attached_atom(q, None)) {
                    class.push('.');
                    class.push_str(&atom);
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
            }
            if self.allow_media
                && let Ok(side) = p.try_parse(generated_side)
            {
                class.push_str(side);
                break;
            }
            if p.try_parse(placeholder).is_ok() {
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
fn attached_atom(p: &mut Parser<'_>, parents: Option<&LogicalParents<'_>>) -> Parsed<String> {
    match p.next_including_whitespace_and_comments()? {
        Token::Delim('.') => {
            let atom = p.expect_ident_cloned()?;
            if atom.contains(['>', ' ', '\u{1f}']) {
                return Err(ParseError::unexpected_token());
            }
            Ok(atom.replace(':', "\u{1f}"))
        }
        Token::IDHash(id) => id_atom(id),
        Token::SquareBracketBlock => p.parse_nested_block(attribute_atom),
        Token::Colon => {
            // Keep the terminal state in suffix form (including keyboard
            // modality). Earlier states are ordinary conjunctive predicates.
            if let Ok(atom) = p.try_parse(|q| -> Parsed<_> {
                let name = state_ident(q)?;
                let end = q.state();
                match q.next_including_whitespace_and_comments()? {
                    Token::Colon => {
                        // Keep existing terminal exclusion guards compact. Other
                        // nested predicates still belong to this compound.
                        if parents.is_some()
                            && q.try_parse(|v| -> Parsed<_> {
                                v.expect_function_matching("not")?;
                                v.parse_nested_block(|args| args.parse_comma_separated(exclusion))?;
                                v.expect_exhausted()?;
                                Ok(())
                            })
                            .is_ok()
                        {
                            return Err(ParseError::unexpected_token());
                        }
                        // A later simple pseudo-class may itself be followed by
                        // another state. Keep every occurrence for specificity.
                        match q.next_including_whitespace_and_comments()? {
                            Token::Ident(_) => {}
                            Token::Function(f)
                                if parents.is_some()
                                    || !f.eq_ignore_ascii_case("input-modality") => {}
                            _ => return Err(ParseError::unexpected_token()),
                        }
                    }
                    Token::Delim('.') | Token::SquareBracketBlock if parents.is_some() => {}
                    _ => return Err(ParseError::unexpected_token()),
                }
                q.reset(&end);
                Ok(format!("@state({name})"))
            }) {
                return Ok(atom);
            }
            logical(p, 0, parents, false)
        }
        _ => Err(ParseError::unexpected_token()),
    }
}

// A compound inside a function uses '&' between atoms so the outer
// descendant and compound delimiters remain unambiguous.
fn relative_target(atoms: &str) -> String {
    atoms
        .split('&')
        .map(|atom| match atom {
            "@empty" => "@position(11,0,0)".to_owned(),
            "@valid" | "@invalid" | "@required" | "@optional" | "@checked" | "@indeterminate"
            | "@placeholder-shown" | "@hover" | "@active" | "@focus" | "@focus-visible"
            | "@focus-within" | "@disabled" => {
                format!("@self({atom})")
            }
            _ => atom.to_owned(),
        })
        .collect::<Vec<_>>()
        .join(".")
}
fn relative_atom(p: &mut Parser<'_>) -> Parsed<String> {
    p.skip_whitespace();
    let mut atoms = vec![];
    if let Ok(tag) = p.try_parse(simple_name) {
        atoms.push(format!("@{tag}"));
    } else if p.try_parse(|q| q.expect_delim('*')).is_ok() {
        atoms.push("@*".into());
    }
    while let Ok(atom) = p.try_parse(relative_predicate) {
        atoms.push(atom);
    }
    if atoms.is_empty() {
        return Err(ParseError::unexpected_token());
    }
    Ok(atoms.join("&"))
}
fn relative_predicate(q: &mut Parser<'_>) -> Parsed<String> {
    match q.next_including_whitespace_and_comments()? {
        Token::Delim('.') => simple_name(q),
        Token::IDHash(id) => id_atom(id),
        Token::SquareBracketBlock => q.parse_nested_block(attribute_atom),
        Token::Colon => {
            let name = pseudo_name(q)?;
            match name.as_str() {
                "popover-open" => return Ok("@[$popover=true]".into()),
                "modal" => return Ok("@[$modal=true]".into()),
                "open" => return Ok("@[$open=true]".into()),
                _ => {}
            }
            if !matches!(
                name.as_str(),
                "valid"
                    | "invalid"
                    | "required"
                    | "optional"
                    | "checked"
                    | "indeterminate"
                    | "empty"
                    | "placeholder-shown"
                    | "hover"
                    | "active"
                    | "focus"
                    | "focus-visible"
                    | "focus-within"
                    | "disabled"
            ) {
                return Err(ParseError::unexpected_token());
            }
            Ok(format!("@{name}"))
        }
        _ => Err(ParseError::unexpected_token()),
    }
}
// Unlike "of", a compound before or after the ordinal constrains the
// subject without filtering its siblings.
fn ordinal(q: &mut Parser<'_>) -> Parsed<(usize, i32, i32)> {
    if !matches!(q.next_including_whitespace_and_comments()?, Token::Colon) {
        return Err(ParseError::unexpected_token());
    }
    let (axis, a, b) = if let Ok(name) = q.try_parse(|v| v.expect_ident_cloned()) {
        match name.to_ascii_lowercase().as_ref() {
            "first-child" => (0, 0, 1),
            "last-child" => (1, 0, 1),
            "first-of-type" => (2, 0, 1),
            "last-of-type" => (3, 0, 1),
            "only-child" => (4, 0, 0),
            "only-of-type" => (5, 0, 0),
            _ => return Err(ParseError::unexpected_token()),
        }
    } else {
        let axis = match q.expect_function()?.to_ascii_lowercase().as_ref() {
            "nth-child" => 0,
            "nth-last-child" => 1,
            "nth-of-type" => 2,
            "nth-last-of-type" => 3,
            _ => return Err(ParseError::unexpected_token()),
        };
        let (a, b) = q.parse_nested_block(|v| Ok(cssparser::parse_nth(v)?))?;
        (axis, a, b)
    };
    Ok((axis, a, b))
}

// Keep exclusions separate from positive requirements. Each argument is a
// single test so its negation can be checked independently on the source.
fn relative_exclusion(q: &mut Parser<'_>) -> Parsed<String> {
    if !matches!(q.next_including_whitespace_and_comments()?, Token::Colon) {
        return Err(ParseError::unexpected_token());
    }
    q.expect_function_matching("not")?;
    let excluded = q.parse_nested_block(|args| {
        args.parse_comma_separated(|p| {
            if let Ok(tag) = p.try_parse(simple_name) {
                return Ok(format!("@{tag}"));
            }
            if p.try_parse(|q| q.expect_delim('.')).is_ok() {
                return simple_name(p);
            }
            p.skip_whitespace();
            let start = p.state();
            if matches!(p.next_including_whitespace_and_comments()?, Token::Colon) {
                p.reset(&start);
                let pred = relative_predicate(p)?;
                if pred.starts_with("@[") {
                    return Ok(pred);
                }
                return Ok(format!("@state({})", &pred[1..]));
            }
            p.reset(&start);
            p.expect_square_bracket_block()?;
            p.parse_nested_block(|attr| {
                let start = attr.state();
                let name = simple_name(attr)?.to_ascii_lowercase();
                if !matches!(
                    name.as_str(),
                    "type"
                        | "role"
                        | "dir"
                        | "lang"
                        | "id"
                        | "name"
                        | "for"
                        | "popover"
                        | "popovertarget"
                        | "aria-invalid"
                        | "aria-disabled"
                        | "aria-expanded"
                        | "aria-required"
                        | "aria-hidden"
                        | "aria-pressed"
                        | "aria-modal"
                ) {
                    return Err(ParseError::unexpected_token());
                }
                attr.reset(&start);
                attribute_atom(attr)
            })
        })
    })?;
    if excluded.len() > 64 {
        return Err(ParseError::unexpected_token());
    }
    Ok(format!("@not({})", excluded.join(",")))
}

struct RelativeCompound {
    position: Option<(usize, i32, i32)>,
    alternatives: Vec<String>,
}

fn relative_compound(q: &mut Parser<'_>, allow_position: bool) -> Parsed<RelativeCompound> {
    parse_compound(q, allow_position, false)
}
fn filtered_ordinal(q: &mut Parser<'_>) -> Parsed<String> {
    if !matches!(q.next_including_whitespace_and_comments()?, Token::Colon) {
        return Err(ParseError::unexpected_token());
    }
    let axis = match q.expect_function()?.to_ascii_lowercase().as_ref() {
        "nth-child" => 13,
        "nth-last-child" => 14,
        _ => return Err(ParseError::unexpected_token()),
    };
    q.parse_nested_block(|v| {
        let (a, b) = cssparser::parse_nth(v)?;
        v.expect_ident_matching("of")?;
        let filters = v
            .parse_comma_separated(|arg| relative_compound(arg, false))?
            .into_iter()
            .flat_map(|c| c.alternatives)
            .collect::<Vec<_>>();
        if filters.is_empty() || filters.len() > 64 {
            return Err(ParseError::unexpected_token());
        }
        Ok(format!("@rank({axis},{a},{b},{})", filters.join(",")))
    })
}
fn parse_compound(
    q: &mut Parser<'_>,
    allow_position: bool,
    mut filtered: bool,
) -> Parsed<RelativeCompound> {
    let mut ranked = false;
    q.skip_whitespace();
    let mut common = Vec::new();
    if let Ok(tag) = q.try_parse(simple_name) {
        common.push(format!("@{tag}"));
    } else if q.try_parse(|p| p.expect_delim('*')).is_ok() {
        common.push("@*".into());
    }
    let mut position = None;
    let mut alternatives = Vec::new();
    while !q.is_exhausted() {
        let start = q.state();
        let boundary = matches!(
            q.next_including_whitespace_and_comments()?,
            Token::WhiteSpace(_) | Token::Delim('>' | '+' | '~')
        );
        q.reset(&start);
        if boundary {
            break;
        }
        if let Ok(atom) = q.try_parse(relative_predicate) {
            common.push(atom);
            continue;
        }
        if filtered && let Ok(rank) = q.try_parse(filtered_ordinal) {
            common.push(rank);
            ranked = true;
            filtered = false;
            continue;
        }
        if position.is_none()
            && allow_position
            && !ranked
            && let Ok(rank) = q.try_parse(ordinal)
        {
            position = Some(rank);
            filtered = false;
            continue;
        }
        if let Ok(exclusion) = q.try_parse(relative_exclusion) {
            common.push(exclusion);
            continue;
        }
        // Distribute a single logical list over the compound. A second
        // list would need a bounded Cartesian product.
        if !alternatives.is_empty()
            || !matches!(q.next_including_whitespace_and_comments()?, Token::Colon)
        {
            return Err(ParseError::unexpected_token());
        }
        let zero = match q.expect_function()?.to_ascii_lowercase().as_ref() {
            "is" => false,
            "where" => true,
            _ => return Err(ParseError::unexpected_token()),
        };
        alternatives = q.parse_nested_block(|args| args.parse_comma_separated(relative_atom))?;
        if alternatives.len() > 64 {
            return Err(ParseError::unexpected_token());
        }
        if zero {
            for alt in &mut alternatives {
                *alt = alt
                    .split('&')
                    .map(|atom| format!("@where({atom})"))
                    .collect::<Vec<_>>()
                    .join("&");
            }
        }
    }
    if alternatives.is_empty() {
        if common.is_empty() && position.is_none() {
            return Err(ParseError::unexpected_token());
        }
        if !common.is_empty() {
            alternatives.push(common.join("&"));
        }
    } else if !common.is_empty() {
        let prefix = common.join("&");
        if prefix.len().saturating_mul(alternatives.len()) > 65536 {
            return Err(ParseError::unexpected_token());
        }
        for alt in &mut alternatives {
            *alt = format!("{prefix}&{alt}");
        }
    }
    Ok(RelativeCompound {
        position,
        alternatives,
    })
}

fn relative_subject(q: &mut Parser<'_>, op: &str) -> Parsed<String> {
    let path = matches!(op, "child" | "has");
    let first = parse_compound(q, path, path)?;
    if !q.is_exhausted() && first.alternatives.iter().any(|s| s.contains("@rank(")) {
        return Err(ParseError::unexpected_token());
    }
    if path && !q.is_exhausted() {
        // Each link gets one predicate slot. An unranked link uses all
        // sibling positions and contributes no ordinal specificity.
        let mut steps = vec![];
        let mut direct = op == "child";
        let mut current = first;
        loop {
            let base = if direct { 18 } else { 24 };
            let rank = if let Some((axis, a, b)) = current.position {
                format!("{},{a},{b}", base + axis)
            } else {
                format!("{base},*,0")
            };
            if current.alternatives.is_empty() {
                current.alternatives.push("@*".into());
            }
            steps.push(format!("{rank},{}", current.alternatives.join(",")));
            if q.is_exhausted() {
                break;
            }
            if steps.len() >= 10 {
                return Err(ParseError::unexpected_token());
            }
            let spaced = q.try_parse(|v| v.expect_whitespace().map(|_| ())).is_ok();
            direct = q.try_parse(|v| v.expect_delim('>')).is_ok();
            if !direct && !spaced {
                return Err(ParseError::unexpected_token());
            }
            current = relative_compound(q, true)?;
        }
        return Ok(format!("@chain({})", steps.join("/")));
    }
    let RelativeCompound {
        position,
        mut alternatives,
    } = first;
    if alternatives.is_empty() {
        if op == "child"
            && let Some((0, a, b)) = position
        {
            return Ok(format!("@position(12,{a},{b})"));
        }
        alternatives.push("@*".into());
    }
    if let Some((axis, a, b)) = position {
        let kind = if op == "child" { 18 } else { 24 } + axis;
        return Ok(format!(
            "@position({kind},{a},{b},{})",
            alternatives.join(",")
        ));
    }
    let branches = alternatives
        .iter()
        .map(|source| format!("@{op}({source})"))
        .collect::<Vec<_>>();
    if branches.len() == 1 {
        Ok(branches[0].clone())
    } else {
        Ok(format!("@is({})", branches.join(",")))
    }
}

// Keep the original :where wrapper for specificity. The runtime query
// only needs its single compound predicate.
// A negated compound must test the class and ordinal on one sibling.
// Keep the conjunction intact until the backend lowers the alternatives.
fn negated_sibling_rank(p: &mut Parser<'_>) -> Parsed<String> {
    p.expect_colon()?;
    p.expect_function_matching("not")?;
    p.parse_nested_block(|q| {
        q.skip_whitespace();
        let class = q
            .try_parse(|v| -> Parsed<String> {
                v.expect_delim('.')?;
                simple_name(v)
            })
            .ok();
        let (axis, a, b) = ordinal(q)?;
        if axis > 3 || a != 0 || b != 1 {
            return Err(ParseError::unexpected_token());
        }
        let prefix = class.map_or_else(String::new, |s| format!("{s}&"));
        Ok(format!("@not({prefix}@rank({},0,1))", 5 + axis))
    })
}

fn sibling_choices(op: &str, sources: Vec<String>) -> String {
    let mut branches = sources
        .into_iter()
        .map(|source| format!("@{op}({source})"))
        .collect::<Vec<_>>();
    if branches.len() == 1 {
        branches.pop().unwrap()
    } else {
        format!("@is({})", branches.join(","))
    }
}

// Separators inside a nested predicate belong to that predicate.
fn selector_parts(input: &str, delimiter: char) -> impl Iterator<Item = &str> {
    let mut depth = 0usize;
    input.split(move |c| {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
        depth == 0 && c == delimiter
    })
}

// Logical and nested selectors have already encoded the source compound.
// Distribute one simple list while keeping each alternative on one sibling.
fn sibling_condition(op: &str, atoms: &[String]) -> Parsed<String> {
    let mut common = Vec::new();
    let mut choices = None;
    for atom in atoms {
        if let Some((func, args)) = atom.split_once('(')
            && matches!(func, "@is" | "@where")
        {
            if choices.is_some() {
                return Err(ParseError::unexpected_token());
            }
            let args = args
                .strip_suffix(')')
                .ok_or_else(ParseError::unexpected_token)?;
            let mut alternatives = Vec::new();
            for branch in selector_parts(args, ',') {
                if alternatives.len() >= 64 {
                    return Err(ParseError::unexpected_token());
                }
                let mut parts = Vec::new();
                for part in selector_parts(branch, '&') {
                    let test = sibling_source(part)?;
                    if func == "@where" && test.contains('(') {
                        return Err(ParseError::unexpected_token());
                    }
                    parts.push(if func == "@where" {
                        format!("@where({test})")
                    } else {
                        test
                    });
                }
                alternatives.push(parts.join("&"));
            }
            choices = Some(alternatives);
        } else {
            common.push(sibling_source(atom)?);
        }
    }
    let base = common.join("&");
    let mut choices = choices.unwrap_or_else(|| vec![String::new()]);
    if base.len().saturating_mul(choices.len()) > 65536 {
        return Err(ParseError::unexpected_token());
    }
    if !base.is_empty() {
        for choice in &mut choices {
            *choice = if choice.is_empty() {
                base.clone()
            } else {
                format!("{base}&{choice}")
            };
        }
    }
    if choices.iter().any(|choice| {
        selector_parts(choice, '&')
            .filter(|part| part.starts_with("@has(") || part.starts_with("@child("))
            .count()
            > 1
    }) {
        return Err(ParseError::unexpected_token());
    }
    Ok(sibling_choices(op, choices))
}

fn sibling_source(atom: &str) -> Parsed<String> {
    if let Some(args) = atom.strip_prefix("@not(").and_then(|s| s.strip_suffix(')'))
        && args.split(',').all(|v| {
            v.starts_with("@[")
                && v.ends_with(']')
                && !v.contains('&')
                && !v.starts_with("@[disabled")
        })
    {
        return Ok(atom.to_owned());
    }
    if let Some(args) = atom
        .strip_prefix("@has(")
        .or_else(|| atom.strip_prefix("@child("))
        .and_then(|s| s.strip_suffix(')'))
        && selector_parts(args, ',').count() == 1
        && selector_parts(args, '&').all(|part| {
            !part.contains(['(', ')']) || part.starts_with("@not(") && part.ends_with(')')
        })
    {
        return Ok(atom.to_owned());
    }
    if atom == "@position(11,0,0)" {
        return Ok("@empty".into());
    }
    if let Some(name) = atom
        .strip_prefix("@state(")
        .and_then(|s| s.strip_suffix(')'))
    {
        if matches!(
            name,
            "hover" | "active" | "focus" | "focus-visible" | "focus-within" | "disabled"
        ) {
            return Ok(format!("@{name}"));
        }
    } else if let Some(name) = atom
        .strip_prefix("@self(")
        .and_then(|s| s.strip_suffix(')'))
    {
        return Ok(name.to_owned());
    } else if let Some(class) = atom
        .strip_prefix("@where(")
        .and_then(|s| s.strip_suffix(')'))
    {
        if !class.contains(['@', '&', ',', '\u{1f}']) {
            return Ok(atom.to_owned());
        }
    } else if !atom.contains(['(', ')', '&', ',', '/']) && atom != "@root" {
        return Ok(atom.to_owned());
    }
    Err(ParseError::unexpected_token())
}

fn logical_segment(segment: &str) -> Parsed<(String, &str)> {
    let edge = if segment.ends_with('>') { ">" } else { "" };
    let base = segment.trim_end_matches('>');
    let (compound, state) = base.split_once(':').unwrap_or((base, ""));
    if state.contains([':', '(']) || compound.is_empty() || compound.contains("@!") {
        return Err(ParseError::unexpected_token());
    }
    let mut atoms = compound.replace('.', "&");
    if !state.is_empty() {
        atoms.push_str(&format!("&@state({state})"));
    }
    Ok((atoms, edge))
}

// A nested & inside a logical branch contributes the whole parent's
// specificity. Keep its ancestry independent of the branch's own path.
struct LogicalParents<'a> {
    selectors: &'a Selectors,
    reference: std::cell::OnceCell<String>,
}
impl LogicalParents<'_> {
    fn reference(&self) -> Parsed<String> {
        if let Some(value) = self.reference.get() {
            return Ok(value.clone());
        }
        let Some((_, scope)) = self.selectors.first() else {
            return Err(ParseError::unexpected_token());
        };
        let mut size = 0;
        let mut alternatives = Vec::new();
        for (name, branch_scope) in self.selectors {
            size += name.len() + 1;
            if size > 4097 || branch_scope != scope {
                return Err(ParseError::unexpected_token());
            }
            alternatives.push(logical_parent(name)?);
        }
        let value = if alternatives.len() == 1 {
            alternatives.pop().unwrap()
        } else {
            format!("@is({})", alternatives.join(","))
        };
        Ok(self.reference.get_or_init(|| value).clone())
    }
}
fn logical_parent(name: &str) -> Parsed<String> {
    if name.contains("::") {
        return Err(ParseError::unexpected_token());
    }
    let mut path = name
        .split_whitespace()
        .map(|segment| {
            let (atoms, edge) = logical_segment(segment)?;
            Ok(format!("{atoms}{edge}"))
        })
        .collect::<Parsed<Vec<_>>>()?;
    let mut subject = path.pop().ok_or_else(ParseError::unexpected_token)?;
    if !path.is_empty() {
        subject.push_str(&format!("&@via({})", path.join("/")));
    }
    Ok(subject)
}
fn logical(
    p: &mut Parser<'_>,
    depth: usize,
    parents: Option<&LogicalParents<'_>>,
    in_scope: bool,
) -> Parsed<String> {
    if in_scope && p.try_parse(|q| q.expect_ident_matching("scope")).is_ok() {
        return Ok("@scope".into());
    }
    if depth >= 16 {
        return Err(ParseError::unexpected_token());
    }
    if depth > 0
        && let Ok(name) = p.try_parse(|q| -> Parsed<String> {
            let name = pseudo_name(q)?;
            if matches!(
                name.as_str(),
                "focus-visible"
                    | "focus"
                    | "focus-within"
                    | "hover"
                    | "active"
                    | "disabled"
                    | "first-child"
                    | "last-child"
                    | "first-of-type"
                    | "last-of-type"
            ) {
                Ok(name)
            } else {
                Err(ParseError::unexpected_token())
            }
        })
    {
        return Ok(format!("@state({name})"));
    }
    if p.try_parse(|q| q.expect_ident_matching("enabled")).is_ok() {
        return Ok("@[$enabled]".into());
    }
    if p.try_parse(|q| q.expect_ident_matching("any-link")).is_ok() {
        return Ok("@[$link]".into());
    }
    for (name, predicate) in [
        (
            "read-write",
            "@is(@[$editor]&@where(@[$enabled]&@not(@[readonly])))",
        ),
        (
            "read-only",
            "@not(@[$editor]&@where(@[$enabled]&@not(@[readonly])))",
        ),
        ("popover-open", "@[$popover=true]"),
        ("modal", "@[$modal=true]"),
    ] {
        if p.try_parse(|q| q.expect_ident_matching(name)).is_ok() {
            return Ok(predicate.into());
        }
    }
    if p.try_parse(|q| q.expect_ident_matching("open")).is_ok() {
        // Internal predicate uses the same variant and relation machinery as
        // boolean attributes, but is not an author-supplied ARIA attribute.
        return Ok("@[$open=true]".into());
    }
    if p.try_parse(|q| {
        let name = pseudo_name(q)?;
        if name == "placeholder-shown" {
            Ok(())
        } else {
            Err(ParseError::unexpected_token())
        }
    })
    .is_ok()
    {
        return Ok("@self(@placeholder-shown)".into());
    }
    for name in [
        "checked",
        "indeterminate",
        "valid",
        "invalid",
        "required",
        "optional",
    ] {
        if p.try_parse(|q| q.expect_ident_matching(name)).is_ok() {
            return Ok(format!("@self(@{name})"));
        }
    }
    for (name, kind) in [("only-child", 9), ("only-of-type", 10), ("empty", 11)] {
        if p.try_parse(|q| q.expect_ident_matching(name)).is_ok() {
            return Ok(format!("@position({kind},0,0)"));
        }
    }
    let func = p.expect_function()?.to_ascii_lowercase();
    if func == "lang" {
        return p.parse_nested_block(|q| {
            let ranges = q.parse_comma_separated(|item| {
                let range = item.expect_ident_or_string()?.to_ascii_lowercase();
                if range != "*"
                    && range.split('-').any(|s| {
                        s.is_empty() || s.len() > 8 || !s.bytes().all(|b| b.is_ascii_alphanumeric())
                    })
                {
                    return Err(ParseError::unexpected_token());
                }
                Ok(range)
            })?;
            Ok(format!("@lang({})", ranges.join("|")))
        });
    }
    if func == "dir" {
        return p.parse_nested_block(|q| {
            let value = q.expect_ident()?.to_ascii_lowercase();
            if !matches!(value.as_str(), "ltr" | "rtl") {
                return Err(ParseError::unexpected_token());
            }
            Ok(format!("@dir({value})"))
        });
    }
    if let Some(kind) = [
        "nth-child",
        "nth-last-child",
        "nth-of-type",
        "nth-last-of-type",
    ]
    .iter()
    .position(|name| func == *name)
    {
        return p.parse_nested_block(|q| {
            let (a, b) = cssparser::parse_nth(q)?;
            if q.is_exhausted() {
                return Ok(format!("@position({},{a},{b})", kind + 5));
            }
            if kind > 1 {
                return Err(ParseError::unexpected_token());
            }
            q.expect_ident_matching("of")?;
            let filters = q
                .parse_comma_separated(|arg| relative_compound(arg, false))?
                .into_iter()
                .flat_map(|c| c.alternatives)
                .collect::<Vec<_>>();
            if filters.len() > 64 {
                return Err(ParseError::unexpected_token());
            }
            Ok(format!(
                "@position({},{a},{b},{})",
                13 + kind,
                filters.join(",")
            ))
        });
    }
    if func == "has" {
        let choices = p.parse_nested_block(|args| {
            args.parse_comma_separated(|arg| {
                let op = if arg.try_parse(|q| q.expect_delim('>')).is_ok() {
                    "child"
                } else if arg.try_parse(|q| q.expect_delim('+')).is_ok() {
                    "next"
                } else if arg.try_parse(|q| q.expect_delim('~')).is_ok() {
                    "later"
                } else {
                    "has"
                };
                relative_subject(arg, op)
            })
        })?;
        // OR branches share :is() specificity and predicate invalidation.
        return Ok(if choices.len() == 1 {
            choices.into_iter().next().unwrap()
        } else {
            format!("@is({})", choices.join(","))
        });
    }
    if !matches!(&*func, "is" | "where" | "not") {
        return Err(ParseError::unexpected_token());
    }
    let choices = p.parse_nested_block(|args| {
        args.parse_comma_separated(|arg| {
            // A logical branch has its own ancestor chain. It can overlap the
            // outer selector, so concatenating the two paths would be incorrect.
            let mut path = Vec::new();
            let mut sibling = None;
            loop {
                arg.skip_whitespace();
                let mut atoms = Vec::new();
                if arg.try_parse(|q| q.expect_delim('&')).is_ok() {
                    atoms.push(
                        parents
                            .ok_or_else(ParseError::unexpected_token)?
                            .reference()?,
                    );
                } else if let Ok(tag) = arg.try_parse(simple_name) {
                    atoms.push(format!("@{tag}"));
                } else if arg.try_parse(|q| q.expect_delim('*')).is_ok() {
                    atoms.push("@*".into());
                }
                while let Ok(atom) = arg.try_parse(|q| -> Parsed<_> {
                    match q.next_including_whitespace_and_comments()?.clone() {
                        Token::Delim('.') => {
                            let name = q.expect_ident_cloned()?;
                            if !name
                                .chars()
                                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':'))
                            {
                                return Err(ParseError::unexpected_token());
                            }
                            Ok(name.replace(':', "\u{1f}"))
                        }
                        Token::IDHash(id) => id_atom(&id),
                        Token::SquareBracketBlock => q.parse_nested_block(attribute_atom),
                        Token::Colon
                            if q.try_parse(|q| q.expect_ident_matching("root")).is_ok() =>
                        {
                            Ok("@root".into())
                        }
                        Token::Colon => logical(q, depth + 1, parents, in_scope),
                        _ => Err(ParseError::unexpected_token()),
                    }
                }) {
                    atoms.push(atom);
                }
                if atoms.is_empty() {
                    return Err(ParseError::unexpected_token());
                }
                if let Some(condition) = sibling.take() {
                    atoms.push(condition);
                }
                if path.is_empty()
                    && let Ok(op) = arg.try_parse(|q| -> Parsed<_> {
                        match q.next()? {
                            Token::Delim('+') => Ok("prev"),
                            Token::Delim('~') => Ok("earlier"),
                            _ => Err(ParseError::unexpected_token()),
                        }
                    })
                {
                    sibling = Some(sibling_condition(op, &atoms)?);
                    continue;
                }
                if arg.is_exhausted() {
                    if !path.is_empty() {
                        atoms.push(format!("@via({})", path.join("/")));
                    }
                    return Ok(atoms.join("&"));
                }
                let direct = arg.try_parse(|q| q.expect_delim('>')).is_ok();
                if !direct {
                    arg.expect_whitespace()?;
                }
                let mut part = atoms.join("&");
                if direct {
                    part.push('>');
                }
                path.push(part);
            }
        })
    })?;
    Ok(format!("@{func}({})", choices.join(",")))
}
// Use attribute matching but retain the ID specificity component. The
// internal flag cannot be authored as an attribute selector modifier.
fn id_atom(id: &str) -> Parsed<String> {
    if id.is_empty()
        || !id
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))
    {
        return Err(ParseError::unexpected_token());
    }
    Ok(format!("@[id={id};#]"))
}
fn attribute_atom(p: &mut Parser<'_>) -> Parsed<String> {
    let name = simple_name(p)?;
    if p.is_exhausted() {
        return Ok(format!("@[{name}]"));
    }
    let op = match p.next()? {
        Token::Delim('=') => "=",
        Token::IncludeMatch => "~=",
        Token::DashMatch => "|=",
        Token::PrefixMatch => "^=",
        Token::SuffixMatch => "$=",
        Token::SubstringMatch => "*=",
        _ => return Err(ParseError::unexpected_token()),
    };
    let value = p.expect_ident_or_string()?.to_string();
    if !value
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
    {
        return Err(ParseError::unexpected_token());
    }
    let flag = if p.is_exhausted() {
        ""
    } else {
        match p.expect_ident_cloned()?.to_ascii_lowercase().as_ref() {
            "i" => ";i",
            "s" => ";s",
            _ => return Err(ParseError::unexpected_token()),
        }
    };
    Ok(format!("@[{name}{op}{value}{flag}]"))
}
fn simple_name(p: &mut Parser<'_>) -> Parsed<String> {
    let name = p.expect_ident_cloned()?;
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
    {
        return Err(ParseError::unexpected_token());
    }
    Ok(name.to_string())
}

fn state_name(p: &mut Parser<'_>) -> Parsed<String> {
    p.expect_colon()?;
    state_ident(p)
}
fn pseudo_name(p: &mut Parser<'_>) -> Parsed<String> {
    let name = simple_name(p)?.to_ascii_lowercase();
    Ok(match name.as_str() {
        "-moz-focusring" => "focus-visible".into(),
        "-moz-placeholder" | "-ms-input-placeholder" => "placeholder-shown".into(),
        _ => name,
    })
}

fn state_ident(p: &mut Parser<'_>) -> Parsed<String> {
    let name = pseudo_name(p)?;
    if !matches!(
        name.as_str(),
        "hover"
            | "active"
            | "disabled"
            | "focus"
            | "focus-visible"
            | "focus-within"
            | "first-child"
            | "last-child"
            | "first-of-type"
            | "last-of-type"
    ) {
        return Err(ParseError::unexpected_token());
    }
    Ok(name)
}

impl<'i> QualifiedRuleParser<'i> for Sheet<'_> {
    type Prelude = Selectors;
    type QualifiedRule = Vec<StyleRule>;
    type Error = Error;
    fn parse_prelude(&mut self, p: &mut Parser<'i>) -> Parsed<Self::Prelude> {
        // A terminal :is() after a single class. Only alternatives with equal
        // specificity are expanded, so branch order cannot change the cascade.
        if let Ok(branches) = p.try_parse(|q| -> Parsed<Selectors> {
            q.expect_delim('.')?;
            let base = simple_name(q)?;
            q.expect_colon()?;
            q.expect_function_matching("is")?;
            let items = q.parse_nested_block(|args| {
                args.parse_comma_separated(|item| {
                    let suffix = if item.try_parse(|v| v.expect_delim('.')).is_ok() {
                        format!(".{}", simple_name(item)?)
                    } else if item.try_parse(|v| v.expect_square_bracket_block()).is_ok() {
                        item.parse_nested_block(|v| {
                            let attr = simple_name(v)?;
                            if v.is_exhausted() {
                                return Ok(format!(".@[{attr}]"));
                            }
                            v.expect_delim('=')?;
                            Ok(format!(".@[{attr}={}]", simple_name(v)?))
                        })?
                    } else {
                        format!(":{}", state_name(item)?)
                    };
                    Ok((format!("{base}{suffix}"), None))
                })
            })?;
            q.expect_exhausted()?;
            Ok(items)
        }) {
            return Ok(branches);
        }
        if self.recovery.is_none() {
            return p.parse_comma_separated(|selector| self.selector(selector, true));
        }
        let branches = p.parse_comma_separated(|selector| {
            let at = self.base + selector.position().byte_index();
            match selector.parse_entirely(|q| self.selector(q, true)) {
                Ok(branch) => Ok(Some(branch)),
                Err(err) => {
                    self.recovery
                        .as_deref_mut()
                        .unwrap()
                        .record(fail(err, at), "selector");
                    while selector.next().is_ok() {}
                    Ok(None)
                }
            }
        })?;
        Ok(branches.into_iter().flatten().collect())
    }
    fn parse_block(
        &mut self,
        selectors: Self::Prelude,
        start: &ParserState,
        p: &mut Parser<'i>,
    ) -> Parsed<Vec<StyleRule>> {
        // All selector branches were already diagnosed. Nested declarations
        // without an applicable parent cannot contribute to the cascade.
        if selectors.is_empty() {
            while p.next().is_ok() {}
            return Ok(vec![]);
        }
        let mut values = vec![];
        let byte = self.base + start.position().byte_index();
        let base = self.base;
        let source = self.source;
        let mut declarations = Properties {
            base,
            parent: Some((self, &selectors)),
            nested: vec![],
        };
        let mut rules = vec![];
        let mut iter = RuleBodyParser::new(p, &mut declarations);
        while let Some(decl) = iter.next() {
            // Nested rules participate at their own source position. Do not
            // move earlier outer declarations past a conditional block.
            if !iter.parser.nested.is_empty() {
                if !values.is_empty() {
                    append_rules(
                        &mut rules,
                        selectors.clone(),
                        std::mem::take(&mut values),
                        byte,
                    );
                }
                rules.append(&mut iter.parser.nested);
            }
            match decl {
                Ok(items) => values.extend(items),
                Err((err, text, _)) => {
                    let error = fail(
                        err,
                        base + (text.as_ptr() as usize - source.as_ptr() as usize),
                    );
                    if let Some(report) = iter
                        .parser
                        .parent
                        .as_mut()
                        .unwrap()
                        .0
                        .recovery
                        .as_deref_mut()
                    {
                        report.record(error, "declaration");
                    } else {
                        return Err(ParseError::custom(error));
                    }
                }
            }
        }
        if !values.is_empty() || rules.is_empty() {
            append_rules(&mut rules, selectors, values, byte);
        }
        Ok(rules)
    }
}

fn append_rules(
    rules: &mut Vec<StyleRule>,
    selectors: Selectors,
    mut values: Vec<Declaration>,
    byte: usize,
) {
    rules.reserve(selectors.len());
    let mut selectors = selectors.into_iter().peekable();
    while let Some((class, local_prefix)) = selectors.next() {
        rules.push(StyleRule {
            font_face: None,
            starting: false,
            css_scope: None,
            scope_boundary: None,
            class,
            local_prefix,
            layer: vec![],
            layer_rank: 0,
            default_rule: false,
            css_warnings: None,
            component_source: None,
            declaration_base: 0,
            byte,
            values: if selectors.peek().is_some() {
                values.clone()
            } else {
                std::mem::take(&mut values)
            },
            media: None,
            media_upper: None,
            reduced_motion: None,
            prefers_dark: None,
            landscape: None,
            viewport_ranges: Default::default(),
            scope: Some(0),
            origin: None,
        });
    }
}
// A typed initial value must be independent of layout and inherited variables.
// Keep the supported grammar identical for registrations and computed tokens.
pub(super) fn typed_scalar(syntax: &str, raw: &str) -> Option<String> {
    let mut p = Parser::new(raw);
    let value = match (syntax, p.next().ok()?) {
        ("<number>", Token::Number { value, .. }) if value.is_finite() => value.to_string(),
        ("<percentage>", Token::Percentage { unit_value, .. }) if unit_value.is_finite() => {
            raw.trim().to_string()
        }
        ("<angle>", Token::Dimension { value, unit, .. }) => {
            let degrees = match unit.to_ascii_lowercase().as_str() {
                "deg" => *value,
                "rad" => value.to_degrees(),
                "turn" => value * 360.,
                "grad" => value * 0.9,
                _ => return None,
            };
            if !degrees.is_finite() {
                return None;
            }
            format!("{degrees}deg")
        }
        _ => return None,
    };
    p.is_exhausted().then_some(value)
}
fn property_registration(p: &mut Parser<'_>) -> Parsed<PropertyRegistration> {
    let (mut syntax, mut inherits, mut initial) = (None, None, None);
    while !p.is_exhausted() {
        if p.try_parse(|p| p.expect_semicolon()).is_ok() {
            continue;
        }
        let key = p.expect_ident_cloned()?;
        p.expect_colon()?;
        match key.to_ascii_lowercase().as_str() {
            "syntax" => syntax = Some(p.expect_string_cloned()?.to_string()),
            "inherits" => {
                inherits = Some(
                    match p.expect_ident_cloned()?.to_ascii_lowercase().as_str() {
                        "true" => true,
                        "false" => false,
                        _ => return Err(ParseError::unexpected_token()),
                    },
                )
            }
            "initial-value" => {
                p.skip_whitespace();
                let start = p.position();
                p.next()?;
                initial = Some(p.slice_from(start).to_string());
            }
            _ => return Err(ParseError::unexpected_token()),
        }
        if !p.is_exhausted() {
            p.expect_semicolon()?;
        }
    }
    let syntax = syntax.ok_or_else(ParseError::unexpected_token)?;
    let initial = typed_scalar(&syntax, &initial.ok_or_else(ParseError::unexpected_token)?)
        .ok_or_else(ParseError::unexpected_token)?;
    Ok(PropertyRegistration {
        syntax,
        initial,
        inherits: inherits.ok_or_else(ParseError::unexpected_token)?,
    })
}

// Boundary rules use the normal selector and state machinery. Keeping them
// ahead of the body makes their state available on the root itself.
fn scope_boundaries(out: &mut Vec<StyleRule>, bounds: &CssScope, byte: usize) {
    for (index, class) in std::iter::once(&bounds.root)
        .chain(bounds.limit.iter())
        .enumerate()
    {
        let mut rule = marker(vec![], byte);
        rule.scope = Some(0);
        rule.class = class.clone();
        rule.scope_boundary = Some(index == 0);
        rule.css_scope = Some(bounds.clone());
        out.push(rule);
    }
}

fn mark_starting(rule: &mut StyleRule) -> Parsed<()> {
    if rule.starting
        || rule.values.iter().any(|d| {
            !matches!(
                d.name.as_str(),
                "opacity" | "scale" | "rotate" | "translate" | "transform"
            )
        })
    {
        return Err(ParseError::unexpected_token());
    }
    rule.starting = true;
    Ok(())
}
fn font_rule(p: &mut Parser<'_>) -> Parsed<FontRule> {
    let mut family = None;
    let mut urls = Vec::new();
    let mut weight = (400, 400);
    while !p.is_exhausted() {
        if p.try_parse(|q| q.expect_semicolon()).is_ok() {
            continue;
        }
        let key = p.expect_ident_cloned()?;
        p.expect_colon()?;
        match key.to_ascii_lowercase().as_str() {
            "font-family" => family = Some(p.expect_ident_or_string()?.to_string()),
            "src" => {
                urls.clear();
                let mut count = 0;
                loop {
                    count += 1;
                    let url = p.expect_url()?.to_string();
                    if url.is_empty() || count > 8 {
                        return Err(ParseError::unexpected_token());
                    }
                    let supported = if p
                        .try_parse(|q| q.expect_function_matching("format"))
                        .is_ok()
                    {
                        p.parse_nested_block(|q| -> Parsed<bool> {
                            Ok(matches!(
                                q.expect_ident_or_string()?.to_ascii_lowercase().as_str(),
                                "truetype" | "opentype"
                            ))
                        })?
                    } else {
                        true
                    };
                    if supported {
                        urls.push(url)
                    }
                    if p.try_parse(|q| q.expect_comma()).is_err() {
                        break;
                    }
                }
            }
            "font-weight" => {
                fn value(p: &mut Parser<'_>) -> Parsed<u16> {
                    if p.try_parse(|q| q.expect_ident_matching("normal")).is_ok() {
                        return Ok(400);
                    }
                    if p.try_parse(|q| q.expect_ident_matching("bold")).is_ok() {
                        return Ok(700);
                    }
                    match p.expect_integer()? {
                        v @ 1..=1000 => Ok(v as u16),
                        _ => Err(ParseError::unexpected_token()),
                    }
                }
                let a = value(p)?;
                let z = p.try_parse(value).unwrap_or(a);
                weight = (a.min(z), a.max(z));
            }
            "font-style" => p.expect_ident_matching("normal")?,
            "font-display" => p.expect_ident_matching("swap")?,
            _ => return Err(ParseError::unexpected_token()),
        }
        if !p.is_exhausted() {
            p.expect_semicolon()?
        }
    }
    Ok(FontRule {
        family: family.ok_or_else(ParseError::unexpected_token)?,
        urls: (!urls.is_empty())
            .then_some(urls)
            .ok_or_else(ParseError::unexpected_token)?,
        weight,
    })
}

enum Group {
    FontFace,
    Starting,
    Query(Vec<Conditions>),
    Keyframes(String),
    Property(String),
    Scope(CssScope),

    Layers(Vec<Vec<String>>),
}
pub fn layer_name(q: &mut Parser<'_>) -> Parsed<Vec<String>> {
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
pub fn marker(layer: Vec<String>, byte: usize) -> StyleRule {
    StyleRule {
        font_face: None,
        starting: false,
        css_scope: None,
        scope_boundary: None,
        layer,
        byte,
        layer_rank: 0,
        class: String::new(),
        scope: None,
        local_prefix: None,
        origin: None,
        media: None,
        media_upper: None,
        reduced_motion: None,
        prefers_dark: None,
        landscape: None,
        viewport_ranges: Default::default(),
        default_rule: false,
        css_warnings: None,
        component_source: None,
        declaration_base: 0,
        values: vec![],
    }
}
#[derive(Default)]
struct Conditions {
    lower: Option<f32>,
    upper: Option<f32>,
    landscape: Option<bool>,
    viewport_ranges: crate::ViewportRanges,
    reduced: Option<bool>,
    dark: Option<bool>,
    impossible: bool,
}
impl Conditions {
    fn constrain(&mut self, min: bool, x: f32) {
        if min {
            self.lower = Some(self.lower.map_or(x, |v| v.max(x)));
        } else {
            self.upper = Some(self.upper.map_or(x, |v| v.min(x)));
        }
    }
    fn motion(&mut self, reduced: bool) {
        self.impossible |= self
            .reduced
            .replace(reduced)
            .is_some_and(|old| old != reduced);
    }
    fn apply(
        &self,
        media: &mut Option<(bool, f32)>,
        upper: &mut Option<f32>,
        motion: &mut Option<bool>,
        dark: &mut Option<bool>,
        landscape: &mut Option<bool>,
        ranges: &mut crate::ViewportRanges,
    ) -> bool {
        let mut merged = Self { ..*self };
        if let Some((min, n)) = *media {
            merged.constrain(min, n);
        }
        if let Some(n) = *upper {
            merged.constrain(false, n);
        }
        if let Some(v) = *motion {
            merged.motion(v);
        }
        if merged.impossible || merged.lower.zip(merged.upper).is_some_and(|(l, h)| l > h) {
            return false;
        }
        if dark.zip(merged.dark).is_some_and(|(a, b)| a != b) {
            return false;
        }
        if landscape.zip(merged.landscape).is_some_and(|(a, b)| a != b) {
            return false;
        }
        for (bounds, extra) in ranges.0.iter_mut().zip(merged.viewport_ranges.0) {
            for (i, x) in extra.into_iter().enumerate() {
                if let Some(x) = x {
                    bounds[i] = Some(
                        bounds[i].map_or(x, |old| if i == 0 { old.max(x) } else { old.min(x) }),
                    );
                }
            }
            if matches!(*bounds,[Some(lo),Some(hi)] if lo>hi) {
                return false;
            }
        }
        *landscape = merged.landscape.or(*landscape);
        *dark = merged.dark.or(*dark);
        *motion = merged.reduced;
        *media = merged
            .lower
            .map(|n| (true, n))
            .or_else(|| merged.upper.map(|n| (false, n)));
        *upper = merged.lower.and(merged.upper);
        true
    }
}
mod supports;

/// Parse supported box alignment values. A safety modifier belongs to the
/// following position, so each axis may consume one or two keywords.
pub fn parse_alignment(property: &str, value: &str) -> Option<(String, String)> {
    let (axis, kind) = property.split_once('-')?;
    if !matches!(axis, "align" | "justify" | "place")
        || !matches!(kind, "items" | "self" | "content")
    {
        return None;
    }
    let lower = value.to_ascii_lowercase();
    let mut words = lower.split_ascii_whitespace().peekable();
    let position = |words: &mut std::iter::Peekable<std::str::SplitAsciiWhitespace<'_>>| {
        let first = words.next()?;
        let modified = matches!(first, "safe" | "unsafe");
        let word = if modified { words.next()? } else { first };
        let positional = matches!(word, "start" | "end" | "center" | "flex-start" | "flex-end")
            || kind != "content" && matches!(word, "self-start" | "self-end");
        let other = matches!(word, "normal" | "stretch")
            || kind == "self" && word == "auto"
            || kind != "content" && word == "baseline"
            || kind == "content"
                && matches!(word, "space-between" | "space-around" | "space-evenly");
        if !positional && (modified || !other) {
            return None;
        }
        Some(if first == "safe" {
            format!("safe {word}")
        } else {
            word.to_owned()
        })
    };
    let first = position(&mut words)?;
    let second = if axis == "place" && words.peek().is_some() {
        position(&mut words)?
    } else {
        first.clone()
    };
    words.next().is_none().then_some((first, second))
}

/// Expand the two axes for both feature queries and computed declarations.
pub fn parse_flex_flow(value: &str) -> Option<(&'static str, &'static str)> {
    let (mut direction, mut wrap) = (None, None);
    for word in value.split_ascii_whitespace() {
        let (slot, keyword) = match word.to_ascii_lowercase().as_str() {
            "row" => (&mut direction, "row"),
            "row-reverse" => (&mut direction, "row-reverse"),
            "column" => (&mut direction, "column"),
            "column-reverse" => (&mut direction, "column-reverse"),
            "wrap" => (&mut wrap, "wrap"),
            "nowrap" => (&mut wrap, "nowrap"),
            "wrap-reverse" => (&mut wrap, "wrap-reverse"),
            _ => return None,
        };
        if slot.replace(keyword).is_some() {
            return None;
        }
    }
    (direction.is_some() || wrap.is_some())
        .then_some((direction.unwrap_or("row"), wrap.unwrap_or("nowrap")))
}
fn apply_queries(queries: &[Conditions], rules: &mut Vec<StyleRule>) -> Parsed<()> {
    if let [query] = queries {
        rules.retain_mut(|r| {
            query.apply(
                &mut r.media,
                &mut r.media_upper,
                &mut r.reduced_motion,
                &mut r.prefers_dark,
                &mut r.landscape,
                &mut r.viewport_ranges,
            )
        });
        return Ok(());
    }
    if rules.len().saturating_mul(queries.len()) > 65536 {
        return Err(ParseError::unexpected_token());
    }
    let original = std::mem::take(rules);
    for rule in original {
        for query in queries {
            let mut r = rule.clone();
            if query.apply(
                &mut r.media,
                &mut r.media_upper,
                &mut r.reduced_motion,
                &mut r.prefers_dark,
                &mut r.landscape,
                &mut r.viewport_ranges,
            ) {
                rules.push(r);
            }
        }
    }
    Ok(())
}
mod media_logic;
use media_logic::media_query;
fn media_atom(q: &mut Parser<'_>, conditions: &mut Conditions) -> Parsed<()> {
    for name in ["width", "height", "aspect-ratio", "resolution"] {
        if let Ok(range) = q.try_parse(|q| viewport_range(q, name)) {
            conditions.impossible |= range.impossible;
            let (lo, hi) = match name {
                "width" => (&mut conditions.lower, &mut conditions.upper),
                _ => {
                    let [lo, hi] = &mut conditions.viewport_ranges.0[match name {
                        "height" => 0,
                        "aspect-ratio" => 1,
                        _ => 2,
                    }];
                    (lo, hi)
                }
            };
            if let Some(x) = range.lower {
                *lo = Some(lo.map_or(x, |v| v.max(x)))
            }
            if let Some(x) = range.upper {
                *hi = Some(hi.map_or(x, |v| v.min(x)))
            }
            return Ok(());
        }
    }
    let name = q.expect_ident_cloned()?;
    if name.eq_ignore_ascii_case("orientation") {
        q.expect_colon()?;
        let landscape = match q.expect_ident_cloned()?.to_ascii_lowercase().as_ref() {
            "landscape" => true,
            "portrait" => false,
            _ => return Err(ParseError::unexpected_token()),
        };
        conditions.impossible |= conditions
            .landscape
            .replace(landscape)
            .is_some_and(|v| v != landscape);
        return Ok(());
    }
    if name.eq_ignore_ascii_case("prefers-color-scheme") {
        q.expect_colon()?;
        let value = q.expect_ident_cloned()?;
        let dark = value.eq_ignore_ascii_case("dark");
        if !dark && !value.eq_ignore_ascii_case("light") {
            return Err(ParseError::unexpected_token());
        }
        conditions.impossible |= conditions.dark.replace(dark).is_some_and(|old| old != dark);
        return Ok(());
    }
    if name.eq_ignore_ascii_case("prefers-reduced-motion") {
        q.expect_colon()?;
        let v = q.expect_ident_cloned()?;
        if v.eq_ignore_ascii_case("reduce") {
            conditions.motion(true);
        } else if v.eq_ignore_ascii_case("no-preference") {
            conditions.motion(false);
        } else {
            return Err(ParseError::unexpected_token());
        }
        return Ok(());
    }
    Err(ParseError::unexpected_token())
}
fn viewport_range(q: &mut Parser<'_>, name: &str) -> Parsed<Conditions> {
    let mut result = Conditions::default();
    let value = |p: &mut Parser<'_>| -> Parsed<f32> {
        if name == "resolution" {
            let Token::Dimension { value, unit, .. } = p.next()? else {
                return Err(ParseError::unexpected_token());
            };
            let scale = match unit.to_ascii_lowercase().as_str() {
                "x" | "dppx" => *value,
                "dpi" => *value / 96.,
                "dpcm" => (*value as f64 * 2.54 / 96.) as f32,
                _ => return Err(ParseError::unexpected_token()),
            };
            return if scale.is_finite() && scale >= 0. {
                Ok(scale)
            } else {
                Err(ParseError::unexpected_token())
            };
        }
        if name != "aspect-ratio" {
            return media_width(p);
        }
        let n = p.expect_number()?;
        let d = if p.try_parse(|p| p.expect_delim('/')).is_ok() {
            p.expect_number()?
        } else {
            1.
        };
        let ratio = n / d;
        if n < 0. || d <= 0. || !d.is_finite() || !ratio.is_finite() {
            return Err(ParseError::unexpected_token());
        }
        Ok(ratio)
    };
    if let Ok(left) = q.try_parse(value) {
        let (op, inclusive) = media_operator(q)?;
        q.expect_ident_matching(name)?;
        range_bound(&mut result, op, inclusive, left, true);
        if !q.is_exhausted() {
            let (right, inclusive) = media_operator(q)?;
            if op == '=' || op != right {
                return Err(ParseError::unexpected_token());
            }
            range_bound(&mut result, op, inclusive, value(q)?, false);
        }
    } else {
        let feature = q.expect_ident_cloned()?.to_ascii_lowercase();
        if feature == name {
            let (op, inclusive) = if q.try_parse(|p| p.expect_colon()).is_ok() {
                ('=', true)
            } else {
                media_operator(q)?
            };
            range_bound(&mut result, op, inclusive, value(q)?, false);
        } else {
            let min = feature.strip_prefix("min-") == Some(name);
            if !min && feature.strip_prefix("max-") != Some(name) {
                return Err(ParseError::unexpected_token());
            }
            q.expect_colon()?;
            result.constrain(min, value(q)?);
        }
    }
    q.expect_exhausted()?;
    Ok(result)
}
fn media_operator(q: &mut Parser<'_>) -> Parsed<(char, bool)> {
    let Token::Delim(op @ ('<' | '>' | '=')) = *q.next()? else {
        return Err(ParseError::unexpected_token());
    };
    Ok((
        op,
        op == '=' || q.try_parse(|q| q.expect_delim('=')).is_ok(),
    ))
}

// The viewport and both host breakpoint tables use f32. Adjacent representable
// values express open ends without an arbitrary pixel tolerance.
fn range_bound(c: &mut Conditions, op: char, inclusive: bool, value: f32, reversed: bool) {
    if op == '=' {
        c.constrain(true, value);
        c.constrain(false, value);
        return;
    }
    let min = (op == '>') != reversed;
    if !inclusive && !min && value == 0. {
        c.impossible = true;
        return;
    }
    c.constrain(
        min,
        if inclusive {
            value
        } else if min {
            value.next_up()
        } else {
            value.next_down()
        },
    );
}

fn media_width(q: &mut Parser<'_>) -> Parsed<f32> {
    if let Ok(n) = q.try_parse(|q| q.expect_number()) {
        return if n == 0. {
            Ok(0.)
        } else {
            Err(ParseError::unexpected_token())
        };
    }
    let Token::Dimension { value, unit, .. } = q.next()? else {
        return Err(ParseError::unexpected_token());
    };
    // Media queries use the initial font size, independent of the root cascade.
    let px = if unit.eq_ignore_ascii_case("px") {
        *value
    } else if unit.eq_ignore_ascii_case("rem") || unit.eq_ignore_ascii_case("em") {
        value * 16.
    } else {
        return Err(ParseError::unexpected_token());
    };
    if !(0.0..u32::MAX as f32).contains(&px) {
        return Err(ParseError::unexpected_token());
    }
    Ok(px)
}

impl<'i> AtRuleParser<'i> for Sheet<'_> {
    type Prelude = Group;
    type AtRule = Vec<StyleRule>;
    type Error = Error;
    fn parse_prelude(&mut self, name: CowRcStr<'i>, p: &mut Parser<'i>) -> Parsed<Self::Prelude> {
        if self.depth >= 32 {
            return Err(ParseError::unexpected_token());
        }
        if self.depth == 0 && name.eq_ignore_ascii_case("font-face") {
            p.expect_exhausted()?;
            return Ok(Group::FontFace);
        }
        if name.eq_ignore_ascii_case("starting-style") {
            p.expect_exhausted()?;
            return Ok(Group::Starting);
        }
        if name.eq_ignore_ascii_case("layer") {
            let names = p.parse_comma_separated(layer_name)?;
            return Ok(Group::Layers(names));
        }
        if name.eq_ignore_ascii_case("scope") && !self.in_scope {
            let boundary = |p: &mut Parser<'_>| -> Parsed<String> {
                p.expect_parenthesis_block()?;
                p.parse_nested_block(|q| {
                    let (class, escape) = self.selector(q, false)?;
                    if escape.is_some() || class.contains("::") || class.contains(' ') {
                        return Err(ParseError::unexpected_token());
                    }
                    Ok(class)
                })
            };
            let root = boundary(p)?;
            let limit = if p.is_exhausted() {
                None
            } else {
                p.expect_ident_matching("to")?;
                Some(boundary(p)?)
            };
            return Ok(Group::Scope(CssScope { root, limit }));
        }
        if name.eq_ignore_ascii_case("property") {
            let id = p.expect_ident_cloned()?;
            if id.starts_with("--") && id.len() > 2 {
                return Ok(Group::Property(id.to_string()));
            }
            return Err(ParseError::unexpected_token());
        }
        if name.eq_ignore_ascii_case("keyframes") {
            return Ok(Group::Keyframes(p.expect_ident_cloned()?.to_string()));
        }
        if name.eq_ignore_ascii_case("supports") {
            return supports::query(p);
        }
        if !self.allow_media || !name.eq_ignore_ascii_case("media") {
            return Err(ParseError::unexpected_token());
        }
        media_query(p)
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
        if matches!(&media, Group::Query(query) if query.iter().all(|q|q.impossible)) {
            while p.next().is_ok() {}
            return Ok(result);
        }
        if matches!(media, Group::FontFace) {
            let byte = self.base + start.position().byte_index();
            let mut rule = marker(vec![], byte);
            rule.font_face=Some(Box::new(font_rule(p).map_err(|_|ParseError::custom(Error::new(byte,"Expected @font-face with font-family, 1–8 URL candidates (TTF/OTF), normal style, integer weights 1–1000 and optional font-display:swap")))?));
            return Ok(vec![rule]);
        }
        if let Group::Property(name) = &media {
            let byte = self.base + start.position().byte_index();
            let registration = property_registration(p)?;
            let mut d = Declaration::new(name, &registration.initial, byte);
            d.registration = Some(registration);
            let mut rule = marker(vec![], byte);
            rule.class = "@*".into();
            rule.values.push(d);
            return Ok(vec![rule]);
        }
        if let Group::Keyframes(name) = &media {
            let mut frames = vec![];
            while !p.is_exhausted() {
                let mut offsets = vec![];
                loop {
                    p.skip_whitespace();
                    let pos = p.position();
                    offsets.push(match p.next()? {
                        Token::Ident(s) if s.eq_ignore_ascii_case("from") => 0.,
                        Token::Ident(s) if s.eq_ignore_ascii_case("to") => 1.,
                        Token::Percentage { .. } => p
                            .slice_from(pos)
                            .strip_suffix('%')
                            .and_then(|n| n.parse::<f64>().ok())
                            .filter(|n| (0.0..=100.).contains(n))
                            .map(|n| n / 100.)
                            .ok_or_else(ParseError::unexpected_token)?,
                        _ => return Err(ParseError::unexpected_token()),
                    });
                    if p.try_parse(|p| p.expect_comma()).is_err() {
                        break;
                    }
                }
                p.expect_curly_bracket_block()?;
                p.parse_nested_block(|q| {
                    let mut props = Properties {
                        base: self.base,
                        parent: None,
                        nested: vec![],
                    };
                    for item in RuleBodyParser::new(q, &mut props) {
                        for d in item.map_err(|(err, _, _)| err)? {
                            if d.important {
                                continue;
                            }
                            for &offset in &offsets {
                                frames.push(FrameDeclaration {
                                    offset,
                                    byte: d.byte,
                                    name: d.name.clone(),
                                    source: d.source.clone(),
                                });
                            }
                        }
                    }
                    Ok(())
                })?;
            }
            frames.sort_by(|a, b| a.offset.total_cmp(&b.offset));
            self.animations.push(Keyframes {
                origin: None,
                recover: false,
                declaration_base: 0,
                name: name.clone(),
                frames,
                media: None,
                media_upper: None,
                reduced_motion: None,
                prefers_dark: None,
                landscape: None,
                viewport_ranges: Default::default(),
                layer: vec![],
                byte: self.base + start.position().byte_index(),
            });
            return Ok(result);
        }
        let mut nested = Sheet {
            in_scope: self.in_scope || matches!(media, Group::Scope(_)),
            source: self.source,
            recovery: self.recovery.as_deref_mut(),
            animations: Default::default(),
            base: self.base,
            allow_media: self.allow_media,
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
        if let Group::Scope(bounds) = &media {
            scope_boundaries(
                &mut result,
                bounds,
                self.base + start.position().byte_index(),
            );
        }
        let mut iter = StyleSheetParser::new(p, &mut nested);
        while let Some(item) = iter.next() {
            let mut rules = match item {
                Ok(items) => items,
                Err((err, text, _)) => {
                    let error = fail(
                        err,
                        self.base + (text.as_ptr() as usize - self.source.as_ptr() as usize),
                    );
                    if let Some(report) = iter.parser.recovery.as_deref_mut() {
                        report.record(error, "rule");
                        continue;
                    }
                    return Err(ParseError::custom(error));
                }
            };
            if let Group::Query(query) = &media {
                apply_queries(query, &mut rules)?;
            }
            for r in &mut rules {
                match &media {
                    Group::Starting => mark_starting(r)?,
                    Group::Query(_) => {}
                    Group::Scope(bounds) => {
                        if r.css_scope.is_some()
                            || r.values.iter().any(|d| d.registration.is_some())
                        {
                            return Err(ParseError::unexpected_token());
                        }
                        r.css_scope = Some(bounds.clone());
                    }
                    Group::FontFace | Group::Keyframes(_) | Group::Property(_) => unreachable!(),

                    Group::Layers(names) => {
                        r.layer.splice(0..0, names[0].clone());
                    }
                }
            }
            result.extend(rules);
        }
        for mut set in nested.animations {
            match &media {
                Group::Query(queries) => {
                    if queries.len().saturating_add(self.animations.len()) > 65536 {
                        return Err(ParseError::unexpected_token());
                    }
                    for query in queries {
                        let mut copy = set.clone();
                        if query.apply(
                            &mut copy.media,
                            &mut copy.media_upper,
                            &mut copy.reduced_motion,
                            &mut copy.prefers_dark,
                            &mut copy.landscape,
                            &mut copy.viewport_ranges,
                        ) {
                            self.animations.push(copy);
                        }
                    }
                    continue;
                }

                Group::Starting | Group::Scope(_) => return Err(ParseError::unexpected_token()),
                Group::Layers(names) => {
                    set.layer.splice(0..0, names[0].clone());
                }
                Group::FontFace | Group::Keyframes(_) | Group::Property(_) => unreachable!(),
            }
            self.animations.push(set);
        }
        Ok(result)
    }
}
impl Properties<'_, '_> {
    fn nested_rules(
        &mut self,
        selectors: Selectors,
        start: &ParserState,
        p: &mut Parser<'_>,
    ) -> Parsed<Vec<StyleRule>> {
        let (sheet, _) = self
            .parent
            .as_mut()
            .ok_or_else(ParseError::unexpected_token)?;
        if sheet.depth >= 32 {
            return Err(ParseError::unexpected_token());
        }
        sheet.depth += 1;
        let result = QualifiedRuleParser::parse_block(*sheet, selectors, start, p);
        sheet.depth -= 1;
        result
    }
}
// Each alternative must independently require a positive hover state.
// Functional negation and structural filters cannot prove device capability.
fn requires_hover(selector: &str) -> bool {
    fn positive(atom: &str, relative: bool) -> bool {
        if atom == "@state(hover)" || (relative && atom == "@hover") {
            return true;
        }
        let Some((op, args)) = atom.strip_suffix(')').and_then(|x| x.split_once('(')) else {
            return false;
        };
        let relative = match op {
            "@where" | "@is" => relative,
            "@child" | "@has" | "@prev" | "@earlier" | "@next" | "@later" => true,
            _ => return false,
        };
        selector_parts(args, ',')
            .all(|branch| selector_parts(branch, '&').any(|item| positive(item, relative)))
    }
    selector.split_whitespace().any(|part| {
        let part = part.trim_end_matches('>');
        part.ends_with(":hover") || selector_parts(part, '.').any(|atom| positive(atom, false))
    })
}
enum NestedGroup {
    Starting,
    Scope,
    Layer(Vec<String>),
    Hover,
    Query(Group),
}

impl<'i> AtRuleParser<'i> for Properties<'_, '_> {
    type Prelude = NestedGroup;
    type AtRule = Vec<Declaration>;
    type Error = Error;
    fn parse_prelude(&mut self, name: CowRcStr<'i>, p: &mut Parser<'i>) -> Parsed<Self::Prelude> {
        if name.eq_ignore_ascii_case("starting-style") {
            p.expect_exhausted()?;
            return Ok(NestedGroup::Starting);
        }

        if name.eq_ignore_ascii_case("scope")
            && self
                .parent
                .as_ref()
                .is_some_and(|(sheet, _)| !sheet.in_scope)
        {
            p.expect_parenthesis_block()?;
            p.parse_nested_block(|q| -> Parsed<()> {
                q.expect_delim('&')?;
                Ok(())
            })?;
            return Ok(NestedGroup::Scope);
        }
        if name.eq_ignore_ascii_case("layer") {
            return layer_name(p).map(NestedGroup::Layer);
        }
        if name.eq_ignore_ascii_case("supports") {
            return supports::query(p).map(NestedGroup::Query);
        }
        if !name.eq_ignore_ascii_case("media") {
            return Err(ParseError::unexpected_token());
        }
        if p.try_parse(|p| -> Parsed<()> {
            p.expect_parenthesis_block()?;
            p.parse_nested_block(|q| {
                q.expect_ident_matching("hover")?;
                q.expect_colon()?;
                q.expect_ident_matching("hover")?;
                Ok(())
            })
        })
        .is_ok()
        {
            return Ok(NestedGroup::Hover);
        }
        if !self
            .parent
            .as_ref()
            .is_some_and(|(sheet, _)| sheet.allow_media)
        {
            return Err(ParseError::unexpected_token());
        }
        media_query(p).map(NestedGroup::Query)
    }
    fn parse_block(
        &mut self,
        group: Self::Prelude,
        start: &ParserState,
        p: &mut Parser<'i>,
    ) -> Parsed<Self::AtRule> {
        let selectors = self
            .parent
            .as_ref()
            .ok_or_else(ParseError::unexpected_token)?
            .1
            .clone();
        if matches!(&group, NestedGroup::Query(Group::Query(query)) if query.iter().all(|q|q.impossible))
        {
            while p.next().is_ok() {}
            return Ok(vec![]);
        }
        if matches!(group, NestedGroup::Scope) {
            let [(root, None)] = selectors.as_slice() else {
                return Err(ParseError::unexpected_token());
            };
            if root.contains("::") {
                return Err(ParseError::unexpected_token());
            }
            let bounds = CssScope {
                root: root.clone(),
                limit: None,
            };
            self.parent.as_mut().unwrap().0.in_scope = true;
            let result = self.nested_rules(vec![("@scope-self".into(), None)], start, p);
            self.parent.as_mut().unwrap().0.in_scope = false;
            let mut scoped = result?;
            scope_boundaries(
                &mut self.nested,
                &bounds,
                self.base + start.position().byte_index(),
            );
            for rule in &mut scoped {
                rule.css_scope = Some(bounds.clone());
            }
            self.nested.extend(scoped);
            return Ok(vec![]);
        }
        let mut rules = self.nested_rules(selectors, start, p)?;
        match group {
            NestedGroup::Starting => {
                for r in &mut rules {
                    mark_starting(r)?;
                }
            }
            NestedGroup::Scope => unreachable!(),
            NestedGroup::Layer(layer) => {
                self.nested.push(marker(
                    layer.clone(),
                    self.base + start.position().byte_index(),
                ));
                for rule in &mut rules {
                    rule.layer.splice(0..0, layer.clone());
                }
            }
            NestedGroup::Hover => {
                // A hover event itself supplies evidence only for a matching hover
                // state. Do not activate unrelated declarations on all devices.
                if rules.iter().any(|rule| !requires_hover(&rule.class)) {
                    return Err(ParseError::unexpected_token());
                }
            }
            NestedGroup::Query(Group::Query(query)) => {
                apply_queries(&query, &mut rules)?;
            }
            NestedGroup::Query(_) => unreachable!(),
        }
        self.nested.extend(rules);
        Ok(vec![])
    }
}
// Attribute exclusions use a compact token in the existing compound IR.
// A presence test may exclude a list of exact values for the same attribute.
fn exclusion(p: &mut Parser<'_>) -> Parsed<String> {
    if p.try_parse(|p| p.expect_delim('.')).is_ok() {
        return simple_name(p);
    }
    p.expect_square_bracket_block()?;
    let (key, value) = p.parse_nested_block(|q| {
        let key = simple_name(q)?;
        if q.is_exhausted() {
            return Ok((key, None));
        }
        q.expect_delim('=')?;
        Ok((key, Some(simple_name(q)?)))
    })?;
    if let Some(value) = value {
        return Ok(format!("[{key}={value}]"));
    }
    if p.is_exhausted() {
        return Ok(format!("[{key}]"));
    }
    p.expect_colon()?;
    p.expect_function_matching("not")?;
    let values = p.parse_nested_block(|q| {
        q.parse_comma_separated(|arg| {
            arg.expect_square_bracket_block()?;
            arg.parse_nested_block(|v| {
                v.expect_ident_matching(&key)?;
                v.expect_delim('=')?;
                let value = v.expect_ident_or_string()?;
                if !value
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
                {
                    return Err(ParseError::unexpected_token());
                }
                Ok(value.to_string())
            })
        })
    })?;
    Ok(format!("[{key}!={}]", values.join("|")))
}

fn generated_side(p: &mut Parser<'_>) -> Parsed<&'static str> {
    p.expect_colon()?;
    let double = p.try_parse(|q| q.expect_colon()).is_ok();
    let side = p.expect_ident_cloned()?;
    if side.eq_ignore_ascii_case("before") {
        Ok("::before")
    } else if side.eq_ignore_ascii_case("after") {
        Ok("::after")
    } else if double && side.eq_ignore_ascii_case("details-content") {
        Ok("::details-content")
    } else if double && side.eq_ignore_ascii_case("-webkit-progress-bar") {
        Ok("::-webkit-progress-bar")
    } else if double && side.eq_ignore_ascii_case("-webkit-progress-value") {
        Ok("::-webkit-progress-value")
    } else if double && side.eq_ignore_ascii_case("-moz-progress-bar") {
        Ok("::-moz-progress-bar")
    } else if double && side.eq_ignore_ascii_case("-ms-fill") {
        Ok("::-ms-fill")
    } else if double && side.eq_ignore_ascii_case("-webkit-scrollbar") {
        Ok("::-webkit-scrollbar")
    } else if double
        && (side.eq_ignore_ascii_case("picker-icon") || side.eq_ignore_ascii_case("-ms-expand"))
    {
        Ok("::picker-icon")
    } else {
        Err(ParseError::unexpected_token())
    }
}

fn placeholder(p: &mut Parser<'_>) -> Parsed<()> {
    p.expect_colon()?;
    p.expect_colon()?;
    // Only pseudo-elements address the hint ink. Legacy single-colon
    // selectors match a control state and must not enter this cascade.
    let name = p.expect_ident_cloned()?;
    match name.to_ascii_lowercase().as_str() {
        "placeholder"
        | "-webkit-input-placeholder"
        | "-moz-placeholder"
        | "-ms-input-placeholder" => Ok(()),
        _ => Err(ParseError::unexpected_token()),
    }
}

// A nesting reference inside :has() describes the source, not the subject.
// A complex parent is anchored at the document root. For arbitrary subjects
// the parent's leading ancestor could be outside the relative search tree.
fn nested_has(p: &mut Parser<'_>, parents: &Selectors, zero: bool) -> Parsed<String> {
    let subject = if p
        .try_parse(|q| {
            q.expect_colon()?;
            q.expect_ident_matching("root")
        })
        .is_ok()
    {
        "@root".to_owned()
    } else {
        relative_target(&relative_atom(p)?)
    };
    p.expect_colon()?;
    p.expect_function_matching("has")?;
    let condition = p.parse_nested_block(|q| {
        let direct = q.try_parse(|v| v.expect_delim('>')).is_ok();
        q.expect_delim('&')?;
        let mut suffix = Vec::new();
        while let Ok(atom) = q.try_parse(relative_predicate) {
            suffix.push(atom);
        }
        let mut choices = Vec::new();
        let mut bytes = 0;
        for (parent, scope) in parents {
            if *scope != parents[0].1 || choices.len() >= 64 {
                return Err(ParseError::unexpected_token());
            }
            let value = nested_has_source(parent, &subject, direct, &suffix)?;
            bytes += value.len() + 1;
            if bytes > 4097 {
                return Err(ParseError::unexpected_token());
            }
            choices.push(value);
        }
        match choices.len() {
            0 => Err(ParseError::unexpected_token()),
            1 => Ok(choices.pop().unwrap()),
            _ => Ok(format!("@is({})", choices.join(","))),
        }
    })?;
    if zero {
        Ok(format!("@where({}&{condition})", subject.replace('.', "&")))
    } else {
        Ok(format!("{subject}.{condition}"))
    }
}

fn nested_has_source(
    parent: &str,
    subject: &str,
    direct: bool,
    suffix: &[String],
) -> Parsed<String> {
    let mut path = Vec::new();
    let mut child = direct;
    let mut parts = parent.split(' ').peekable();
    while let Some(part) = parts.next() {
        let base = part.trim_end_matches('>');
        let (compound, state) = base.split_once(':').unwrap_or((base, ""));
        let mut atoms = Vec::new();
        for atom in compound.split('.') {
            if atom.is_empty()
                || atom.starts_with("@!")
                || atom.starts_with("@has(")
                || atom.starts_with("@child(")
            {
                return Err(ParseError::unexpected_token());
            }
            if let Some(("@prev" | "@earlier", args)) = atom.split_once('(') {
                // A plain sibling query is ready before descendant propagation.
                // More complex sources would need another dependency stage.
                if parent.contains(' ')
                    || atoms
                        .iter()
                        .any(|a: &String| a.starts_with("@prev(") || a.starts_with("@earlier("))
                    || args
                        .strip_suffix(')')
                        .is_none_or(|s| s.is_empty() || s.contains(['(', ')', ',']))
                {
                    return Err(ParseError::unexpected_token());
                }
                atoms.push(atom.to_string());
            } else {
                atoms.push(sibling_source(atom)?);
            }
        }
        if !state.is_empty() {
            atoms.push(sibling_source(&format!("@state({state})"))?);
        }
        if parts.peek().is_none() {
            atoms.extend_from_slice(suffix);
            if path.is_empty() {
                let op = if child { "child" } else { "has" };
                return Ok(format!("@{op}({})", atoms.join("&")));
            }
        }
        if direct || subject != "@root" || path.len() >= 10 {
            return Err(ParseError::unexpected_token());
        }
        let kind = if child { 18 } else { 24 };
        path.push(format!("{kind},*,0,{}", atoms.join("&")));
        child = part.ends_with('>');
    }
    Ok(format!("@chain({})", path.join("/")))
}
fn nested_branch(p: &mut Parser<'_>, parents: &Selectors, sheet: &Sheet) -> Parsed<Selectors> {
    // An explicit prefix can constrain the nesting subject by ancestor
    // or sibling. Preserve the parent compound and its pseudo-state suffix.
    if let Ok((source, edge)) = p.try_parse(|q| -> Parsed<_> {
        let source = relative_atom(q)?;
        let spaced = q.try_parse(|v| v.expect_whitespace().map(|_| ())).is_ok();
        // Without whitespace the prefix constrains the nesting subject
        // itself. Test before expect_delim can skip any whitespace.
        if !spaced && q.try_parse(|v| v.expect_delim('&')).is_ok() {
            return Ok((source, "same"));
        }
        let edge = if q.try_parse(|v| v.expect_delim('+')).is_ok() {
            "prev"
        } else if q.try_parse(|v| v.expect_delim('~')).is_ok() {
            "earlier"
        } else if q.try_parse(|v| v.expect_delim('>')).is_ok() {
            "> "
        } else if spaced {
            " "
        } else {
            return Err(ParseError::unexpected_token());
        };
        q.expect_delim('&')?;
        Ok((source, edge))
    }) {
        if edge == "same" {
            let test = relative_target(&source);
            let prefixed = if parents.len() > 1 {
                let references = LogicalParents {
                    selectors: parents,
                    reference: Default::default(),
                };
                vec![(format!("{test}.{}", references.reference()?), parents[0].1)]
            } else {
                parents
                    .iter()
                    .map(|(name, scope)| {
                        if name.contains("::") {
                            return Err(ParseError::unexpected_token());
                        }
                        let start = name.rfind(' ').map_or(0, |i| i + 1);
                        let (path, last) = name.split_at(start);
                        Ok((format!("{path}{test}.{last}"), *scope))
                    })
                    .collect::<Parsed<Selectors>>()?
            };
            return nested_suffix(p, &prefixed, sheet);
        }
        let prefixed = parents
            .iter()
            .map(|(name, scope)| {
                if name.contains("::") {
                    return Err(ParseError::unexpected_token());
                }
                let class = if matches!(edge, "prev" | "earlier") {
                    if name.contains(' ') {
                        return Err(ParseError::unexpected_token());
                    }
                    let (base, state) = name.split_at(name.find(':').unwrap_or(name.len()));
                    format!("{base}.@{edge}({source}){state}")
                } else {
                    format!("{}{edge}{name}", relative_target(&source))
                };
                Ok((class, *scope))
            })
            .collect::<Parsed<Selectors>>()?;
        return nested_suffix(p, &prefixed, sheet);
    }
    if let Some((_, scope)) = parents.first() {
        if let Ok(subject) = p.try_parse(|q| nested_has(q, parents, false)) {
            return Ok(vec![(subject, *scope)]);
        }
        if let Ok(subject) = p.try_parse(|q| -> Parsed<_> {
            q.expect_colon()?;
            q.expect_function_matching("where")?;
            q.parse_nested_block(|v| nested_has(v, parents, true))
        }) {
            return Ok(vec![(subject, *scope)]);
        }
    }
    if let Ok(wrapped) = p.try_parse(|q| -> Parsed<Selectors> {
        q.expect_colon()?;
        q.expect_function_matching("where")?;
        q.parse_nested_block(|arg| {
            arg.expect_delim('&')?;
            nested_suffix(arg, parents, sheet)?
                .into_iter()
                .map(|(name, scope)| {
                    let path = name
                        .split(' ')
                        .map(|part| {
                            let (atoms, edge) = logical_segment(part)?;
                            Ok(format!("@where({atoms}){edge}"))
                        })
                        .collect::<Parsed<Vec<_>>>()?;
                    Ok((path.join(" "), scope))
                })
                .collect()
        })
    }) {
        return nested_suffix(p, &wrapped, sheet);
    }
    // An explicit & inside a leading logical function already supplies
    // the nesting context. Keep its alternative ancestor paths independent.
    if let Some((_, scope)) = parents.first()
        && let Ok(subject) = p.try_parse(|q| -> Parsed<_> {
            q.expect_colon()?;
            let refs = LogicalParents {
                selectors: parents,
                reference: Default::default(),
            };
            let subject = logical(q, 0, Some(&refs), sheet.in_scope)?;
            if refs.reference.get().is_none()
                || !subject.starts_with("@is(") && !subject.starts_with("@where(")
            {
                return Err(ParseError::unexpected_token());
            }
            Ok(subject)
        })
    {
        return nested_suffix(p, &vec![(subject, *scope)], sheet);
    }
    p.expect_delim('&')?;
    nested_suffix(p, parents, sheet)
}

fn nested_suffix(p: &mut Parser<'_>, parents: &Selectors, sheet: &Sheet) -> Parsed<Selectors> {
    if let Ok(side) = p.try_parse(|q| -> Parsed<_> {
        if q.try_parse(|v| v.expect_whitespace().map(|_| ())).is_ok() {
            return Err(ParseError::unexpected_token());
        }
        generated_side(q)
    }) {
        return parents
            .iter()
            .map(|(name, scope)| {
                if name.contains("::") {
                    return Err(ParseError::unexpected_token());
                }
                Ok((format!("{name}{side}"), *scope))
            })
            .collect();
    }
    if let Ok(spaced) = p.try_parse(|q| -> Parsed<bool> {
        let spaced = q.try_parse(|v| v.expect_whitespace().map(|_| ())).is_ok();
        placeholder(q)?;
        Ok(spaced)
    }) {
        let suffix = if spaced {
            " @*::placeholder"
        } else {
            "::placeholder"
        };
        return parents
            .iter()
            .map(|(name, scope)| {
                if name.contains("::") {
                    return Err(ParseError::unexpected_token());
                }
                Ok((format!("{name}{suffix}"), *scope))
            })
            .collect();
    }
    if p.is_exhausted() {
        return Ok(parents.clone());
    }
    if let Ok((op, extra)) = p.try_parse(|q| -> Parsed<_> {
        let extra = if q.try_parse(|v| v.expect_whitespace().map(|_| ())).is_ok() {
            None
        } else {
            q.try_parse(relative_atom).ok()
        };
        let op = match q.next()? {
            Token::Delim('+') => "prev",
            Token::Delim('~') => "earlier",
            _ => return Err(ParseError::unexpected_token()),
        };
        Ok((op, extra))
    }) {
        let (target, _) = sheet.selector(p, false)?;
        // A sibling predicate belongs to the first compound, before its
        // interaction state, generated side, or any descendant edge.
        let (subject, tail) = target.split_at(target.find([' ', ':', '>']).unwrap_or(target.len()));
        if subject.contains("@prev(") || subject.contains("@earlier(") {
            return Err(ParseError::unexpected_token());
        }
        return parents
            .iter()
            .map(|(name, scope)| {
                // Siblings have the same ancestors. Move the final compound
                // into the relation without changing the path to their parent.
                let (prefix, last) = name.split_at(name.rfind(' ').map_or(0, |i| i + 1));
                let (base, state) = last.split_once(':').unwrap_or((last, ""));
                if base.contains("@!") {
                    return Err(ParseError::unexpected_token());
                }
                let mut atoms = base.split('.').map(str::to_owned).collect::<Vec<_>>();
                if !state.is_empty() {
                    atoms.push(format!("@state({state})"));
                }
                if let Some(extra) = &extra {
                    atoms.extend(extra.split('&').map(str::to_owned));
                }
                // One-branch :is() is a compound. Its ancestor predicates also
                // hold for the target because both have the same parent.
                let mut tests = Vec::new();
                let mut paths = String::new();
                for atom in &atoms {
                    if let Some(args) = atom.strip_prefix("@is(").and_then(|v| v.strip_suffix(')'))
                        && selector_parts(args, ',').count() == 1
                    {
                        for part in selector_parts(args, '&') {
                            if part.starts_with("@via(") {
                                paths.push('.');
                                paths.push_str(part);
                            } else {
                                tests.push(part.to_string());
                            }
                        }
                    } else {
                        tests.push(atom.clone());
                    }
                }
                let condition = sibling_condition(op, &tests)?;
                Ok((
                    format!("{prefix}{subject}{paths}.{condition}{tail}"),
                    *scope,
                ))
            })
            .collect();
    }
    let child = p.try_parse(|q| q.expect_delim('>')).is_ok();
    if child || p.try_parse(|q| q.expect_whitespace().map(|_| ())).is_ok() {
        let (tail, _) = sheet.selector(p, false)?;
        let edge = if child { "> " } else { " " };
        return parents
            .iter()
            .map(|(name, scope)| {
                if name.contains("::") {
                    return Err(ParseError::unexpected_token());
                }
                Ok((format!("{name}{edge}{tail}"), *scope))
            })
            .collect();
    }
    let references = LogicalParents {
        selectors: parents,
        reference: Default::default(),
    };
    let mut compound = String::new();
    while let Ok(atom) = p.try_parse(|q| -> Parsed<_> {
        let atom = attached_atom(q, Some(&references))?;
        // Retain the compact terminal class exclusion form. In other
        // positions :not() is an ordinary compound predicate and can be
        // followed by another condition or a state on the same element.
        if q.is_exhausted()
            && atom
                .strip_prefix("@not(")
                .and_then(|a| a.strip_suffix(')'))
                .is_some_and(|a| !a.contains(['@', '&', '(', ')', '\u{1f}']))
        {
            return Err(ParseError::unexpected_token());
        }
        Ok(atom)
    }) {
        compound.push('.');
        compound.push_str(&atom);
    }
    let state = p.try_parse(state_name).ok();
    let guards = if p
        .try_parse(|q| {
            q.expect_colon()?;
            q.expect_function_matching("not")
        })
        .is_ok()
    {
        let items = p.parse_nested_block(|q| q.parse_comma_separated(exclusion))?;
        format!(".@!{}", items.join(","))
    } else {
        String::new()
    };
    if compound.is_empty() && state.is_none() && guards.is_empty() {
        return Err(ParseError::unexpected_token());
    }
    let tail = if p.is_exhausted() {
        String::new()
    } else if let Ok(side) = p.try_parse(generated_side) {
        side.to_string()
    } else if p
        .try_parse(|q| -> Parsed<()> {
            if q.try_parse(|v| v.expect_whitespace().map(|_| ())).is_ok() {
                return Err(ParseError::unexpected_token());
            }
            placeholder(q)
        })
        .is_ok()
    {
        "::placeholder".into()
    } else {
        let direct = p.try_parse(|q| q.expect_delim('>')).is_ok();
        if !direct {
            p.expect_whitespace()?;
        }
        let (rest, _) = sheet.selector(p, false)?;
        format!("{}{rest}", if direct { "> " } else { " " })
    };
    // Both occurrences of & have the specificity of the strongest parent,
    // even if only a weaker branch matches this element.
    let combined;
    let parents = if parents.len() > 1
        && let Some(group) = references.reference.get()
    {
        combined = vec![(group.clone(), parents[0].1)];
        &combined
    } else {
        parents
    };
    parents
        .iter()
        .map(|(name, scope)| {
            let last = name.rsplit(' ').next().unwrap_or_default();
            let (base, old) =
                name.split_at(name.len() - last.len() + last.find(':').unwrap_or(last.len()));
            if name.contains("::") || (old.contains('(') && state.is_some()) {
                return Err(ParseError::unexpected_token());
            }
            let suffix = state
                .as_ref()
                .map_or_else(|| old.to_string(), |s| format!(":{s}"));
            let prior = if !old.is_empty() && state.is_some() {
                format!(".@state({})", &old[1..])
            } else {
                String::new()
            };
            Ok((
                format!("{base}{prior}{compound}{guards}{suffix}{tail}"),
                *scope,
            ))
        })
        .collect()
}

impl<'i> QualifiedRuleParser<'i> for Properties<'_, '_> {
    type Prelude = (Selectors, Vec<Error>);
    type QualifiedRule = Vec<Declaration>;
    type Error = Error;
    fn parse_prelude(&mut self, p: &mut Parser<'i>) -> Parsed<Self::Prelude> {
        let (sheet, parents) = self
            .parent
            .as_mut()
            .ok_or_else(ParseError::unexpected_token)?;
        // cssparser may try a qualified prelude for a malformed declaration.
        // Only commit branch diagnostics once a block actually follows it.
        let mut issues = vec![];
        let mut total = 0;
        let groups = p.parse_comma_separated(|branch| {
            let at = self.base + branch.position().byte_index();
            if total + parents.len() > 4096 {
                return Err(ParseError::unexpected_token());
            }
            match branch.parse_entirely(|b| nested_branch(b, parents, sheet)) {
                Ok(items) => {
                    total += items.len();
                    Ok(items)
                }
                Err(err) => {
                    if sheet.recovery.is_none() {
                        return Err(err);
                    }
                    issues.push(fail(err, at));
                    while branch.next().is_ok() {}
                    Ok(vec![])
                }
            }
        })?;
        Ok((groups.into_iter().flatten().collect(), issues))
    }
    fn parse_block(
        &mut self,
        (selectors, issues): Self::Prelude,
        start: &ParserState,
        p: &mut Parser<'i>,
    ) -> Parsed<Vec<Declaration>> {
        if let Some((sheet, _)) = &mut self.parent
            && let Some(report) = sheet.recovery.as_deref_mut()
        {
            for issue in issues {
                report.record(issue, "nested-selector");
            }
        }
        let rules = self.nested_rules(selectors, start, p)?;
        self.nested.extend(rules);
        Ok(vec![])
    }
}
impl<'i> RuleBodyItemParser<'i, Vec<Declaration>, Error> for Properties<'_, '_> {
    fn parse_declarations(&self) -> bool {
        true
    }
    fn parse_qualified(&self) -> bool {
        self.parent.is_some()
    }
}
impl<'i> DeclarationParser<'i> for Properties<'_, '_> {
    type Declaration = Vec<Declaration>;
    type Error = Error;
    fn parse_value(
        &mut self,
        name: CowRcStr<'i>,
        p: &mut Parser<'i>,
        start: &ParserState,
    ) -> Parsed<Vec<Declaration>> {
        let at = self.base + start.position().byte_index();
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
// The layout backend currently has horizontal writing axes. Canonicalize
// before cascade so physical and logical constraints compete in source order.
fn physical_size(key: &str) -> &str {
    match key {
        "overflow-inline" => "overflow-x",
        "overflow-block" => "overflow-y",
        "inline-size" => "width",
        "block-size" => "height",
        "min-inline-size" => "min-width",
        "min-block-size" => "min-height",
        "max-inline-size" => "max-width",
        "max-block-size" => "max-height",
        _ => key,
    }
}
fn declaration(key: &str, parts: &[&str], at: usize) -> Result<Vec<Declaration>> {
    let canonical;
    let key = if key.starts_with("--") {
        key
    } else {
        canonical = key.to_ascii_lowercase();
        match physical_size(&canonical) {
            "grid-gap" => "gap",
            "grid-row-gap" => "row-gap",
            "grid-column-gap" => "column-gap",
            "-webkit-appearance" | "-moz-appearance" => "appearance",
            "-webkit-user-select" | "-moz-user-select" | "-ms-user-select" => "user-select",
            "-webkit-transform" => "transform",
            "-webkit-transform-origin" => "transform-origin",
            "-webkit-transition" => "transition",
            "-webkit-box-sizing" | "-moz-box-sizing" => "box-sizing",
            "-webkit-box-shadow" => "box-shadow",
            "-webkit-border-radius" => "border-radius",
            "-webkit-flex"
            | "-webkit-flex-direction"
            | "-webkit-flex-wrap"
            | "-webkit-flex-flow"
            | "-webkit-flex-grow"
            | "-webkit-flex-shrink"
            | "-webkit-flex-basis"
            | "-webkit-align-items"
            | "-webkit-align-content"
            | "-webkit-align-self"
            | "-webkit-justify-content"
            | "-webkit-order" => &canonical[8..],
            other => other,
        }
    };
    let joined = parts.join(" ");
    let val = joined.as_str();
    let invalid = || Error::new(at, format!("Unsupported CSS declaration {key}: {val}"));
    if val.is_empty() && !(key.starts_with("--") && key.len() > 2) {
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
                // Equal or reversed lines are valid CSS but cannot be
                // represented by the positive-span metadata.
                if n <= start {
                    push(key, val);
                    return Ok(values);
                }
                n - start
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
        // Split only proven literal pairs. Otherwise retain the entire
        // declaration so recovery cannot commit a valid prefix on its own.
        ("gap" | "padding", [_, _, ..])
            if !matches!(
                supports::spacing_query(key, &mut Parser::new(val)),
                Ok(Some(true))
            ) =>
        {
            push(key, val)
        }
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
    fn stylesheet_prefix_preserves_order_boundaries_and_offsets() {
        let order = "/* head */ @layer base, theme;";
        let import = r#" @IMPORT "a;b.css" layer(theme.actions);"#;
        let rest = "@layer base { .a { width: 1px } } @import 'late.css';";
        let text = format!("{order}{import}{rest}");
        let Some((a, SheetPrefix::LayerOrder(rules))) = sheet_prefix(&text, 31).unwrap() else {
            panic!("missing order");
        };
        assert_eq!(a, order.len());
        assert_eq!(rules[0].layer, ["base"]);
        assert_eq!(rules[1].layer, ["theme"]);
        let Some((b, SheetPrefix::Import { path, layer })) =
            sheet_prefix(&text[a..], 31 + a).unwrap()
        else {
            panic!("missing import");
        };
        assert_eq!(path, "a;b.css");
        assert_eq!(layer.unwrap(), ["theme", "actions"]);
        assert_eq!(&text[a + b..], rest);
        assert!(sheet_prefix(rest, 31 + a + b).unwrap().is_none());
        assert!(sheet_prefix("/* empty */", 31).unwrap().is_none());
        assert!(matches!(
            sheet_prefix("@import 'x';", 0).unwrap(),
            Some((12, SheetPrefix::Import { layer: None, .. }))
        ));
        for bad in [
            " @import url(x);",
            "@import 'x' layer(initial);",
            "@import 'x'",
        ] {
            let error = sheet_prefix(bad, 31 + a).unwrap_err();
            assert_eq!(error.offset, 31 + a);
            assert_eq!(
                error.message,
                "Expected @import with a quoted CSS path and a semicolon before rules"
            );
        }
    }

    #[test]
    fn interleaved_state_and_constraint_selectors() {
        let rules=parse("input:focus:invalid:focus, input:focus:not(:disabled):hover, input:focus:input-modality(keyboard) {color:red}",0).unwrap();
        assert_eq!(rules[0].class, "@input.@state(focus).@self(@invalid):focus");
        assert_eq!(
            rules[1].class,
            "@input.@state(focus).@not(@state(disabled)):hover"
        );
        assert_eq!(rules[2].class, "@input:focus:input-modality(keyboard)");
        assert!(parse("input:focus:unknown:focus {color:red}", 0).is_err());
    }
    #[test]
    fn motion_offsets_keep_order_locations_and_conditions() {
        let css = ".a { animation: 1s linear spin } @keyframes spin { 12.5%, to {rotate: 1turn; opacity: 1} from {opacity:0} 12.5% {opacity: .5} } @media (prefers-reduced-motion: reduce) { @keyframes spin {to {rotate: 0deg}} }";
        let rules = parse(css, 9).unwrap();
        let sets = rules[0].values[0].keyframes.as_ref().unwrap();
        assert_eq!(sets.len(), 2);
        assert_eq!(sets[1].reduced_motion, Some(true));
        let f = &sets[0].frames;
        assert_eq!(
            f.iter().map(|d| d.offset).collect::<Vec<_>>(),
            [0., 0.125, 0.125, 0.125, 1., 1.]
        );
        assert_eq!(f[1].byte, 9 + css.find("rotate:").unwrap());
        assert_eq!(f[3].source, ".5");
        for bad in ["-1%", "100.01%", "1px", "from,"] {
            assert!(parse(&format!("@keyframes bad {{ {bad} {{opacity: 1}} }}"), 0).is_err());
        }
    }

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
        assert!(media.iter().all(|rule| rule.media == Some((true, 1.0))));
    }

    #[test]
    fn invalid_selector_list_branches_reject_the_entire_rule() {
        for list in [
            ", .a",
            ".a,",
            ".a, , .b",
            ".a, .b > > .c",
            ".a, .b >",
            ".a, .b + + .c",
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
            r#"/* 伪 */ .card { font-family: "a; } /* b */"; /* ; */ color: rgb(1 2 3 / 50%); }"#;
        let rules = parse(css, 11).unwrap();
        assert_eq!(rules.len(), 1);
        let values = &rules[0].values;
        assert_eq!(values.len(), 2);
        assert_eq!(values[0].source, r#""a; } /* b */""#);
        assert_eq!(values[1].byte, 11 + css.find("color").unwrap());
        assert_eq!(values[1].source, "rgb(1 2 3 / 50%)");
    }

    #[test]
    fn media_lists_keep_screen_alternatives() {
        let rules = parse(
            "@media print, screen and (min-width:769px), (max-width:400px) {.a{color:red}}",
            0,
        )
        .unwrap();
        assert_eq!(rules.len(), 2);
        assert_eq!(rules[0].media, Some((true, 769.)));
        assert_eq!(rules[1].media, Some((false, 400.)));
        assert!(parse("@media print {.a{color:red}}", 0).unwrap().is_empty());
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
        assert_eq!(parse(css, 0).unwrap()[0].media, Some((false, 480.0)));
        assert_eq!(
            parse(&css.replace("480px", "30em"), 0).unwrap()[0].media,
            Some((false, 480.0))
        );
        for prefix in ["screen and ", "only screen and ", ""] {
            let sheet = format!("@media {prefix}(max-width:575.98px) {{ .a {{ width:1px }} }}");
            assert_eq!(parse(&sheet, 0).unwrap()[0].media, Some((false, 575.98)));
        }
        assert!(parse(&css.replace("480px", "30vh"), 0).is_err());
        let rules = parse(
            &format!("@media (min-width: 1px) and (prefers-reduced-motion: reduce) {{ {css} }}"),
            0,
        )
        .unwrap();
        assert_eq!(
            (
                rules[0].media,
                rules[0].media_upper,
                rules[0].reduced_motion
            ),
            (Some((true, 1.)), Some(480.), Some(true))
        );
        assert_eq!(
            parse(".card + .inner { color: red }", 0).unwrap()[0].class,
            "inner.@prev(card)"
        );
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

#[cfg(test)]
mod recovery_tests {
    use super::*;

    #[test]
    fn semantic_direction_requires_one_known_identifier() {
        let mut report = Recovery::default();
        let rules = parse_rules(
            ".a:dir(RTL),.b:dir(auto),.c:dir(ltr rtl),.d:dir(),.e:dir('rtl'){color:red}",
            0,
            Some(&mut report),
        )
        .unwrap();
        assert_eq!(report.rules, 4);
        assert_eq!(rules[0].class, "a.@dir(rtl)");
    }

    #[test]
    fn logical_paths_keep_inner_edges_local() {
        let mut report = Recovery::default();
        let css = ".menu :where(li:not(.title) > details > summary:not(.muted)),.menu :is(.a >),.menu :not(> .b),.menu :is(.a .b, .c) {color:red}";
        let rules = parse_rules(css, 0, Some(&mut report)).unwrap();
        assert_eq!(report.rules, 2);
        assert_eq!(
            rules.iter().map(|r| r.class.as_str()).collect::<Vec<_>>(),
            [
                "menu @where(@summary&@not(muted)&@via(@li&@not(title)>/@details>))",
                "menu @is(b&@via(a),c)",
            ]
        );
    }

    #[test]
    fn relative_exclusions_are_one_predicate() {
        let mut report = Recovery::default();
        let rules=parse_rules(".a:has(input:not([type=submit],[type=button]):focus,select:focus),.b:nth-child(2 of :not(button,input)),.c:has(:not(:checked,.dynamic)),.d:has(:not([disabled])),.e:has(:not(.dynamic:focus)),.f:has(:not(:unknown)) {color:red}",0,Some(&mut report)).unwrap();
        assert_eq!(report.rules, 3);
        assert_eq!(
            rules[0].class,
            "a.@is(@has(@input&@not(@[type=submit],@[type=button])&@focus),@has(@select&@focus))"
        );
        assert_eq!(rules[1].class, "b.@position(13,0,2,@not(@button,@input))");
        assert_eq!(rules[2].class, "c.@has(@not(@state(checked),dynamic))");
    }
    #[test]
    fn relative_compounds_keep_logical_state_and_scope() {
        let mut report = Recovery::default();
        let rules=parse_rules(".a:has(> :is(.x,.y):focus), .b:has(:last-child:where(.x,.y)), .c:nth-child(2 of input:is(.x,.y):checked), .bad:has(> .x > > :checked), .bad:has(> :is(.x,:unknown)), .bad:nth-child(2 of :first-child) { color:red }",0,Some(&mut report)).unwrap();
        assert_eq!(report.rules, 3);
        assert_eq!(
            rules.iter().map(|r| r.class.as_str()).collect::<Vec<_>>(),
            [
                "a.@is(@child(@focus&x),@child(@focus&y))",
                "b.@position(25,0,1,@where(x),@where(y))",
                "c.@position(13,0,2,@input&@checked&x,@input&@checked&y)"
            ]
        );
    }
    #[test]
    fn constraint_states_compose_without_assuming_user_interaction() {
        let mut report = Recovery::default();
        let rules=parse_rules("input:required:invalid, textarea:optional, .form:has(>input:valid), .x:has(:not(:invalid)), .bad:user-invalid {color:red}",0,Some(&mut report)).unwrap();
        assert_eq!(report.rules, 1);
        assert_eq!(
            rules.iter().map(|r| r.class.as_str()).collect::<Vec<_>>(),
            [
                "@input.@self(@required).@self(@invalid)",
                "@textarea.@self(@optional)",
                "form.@child(@input&@valid)",
                "x.@has(@not(@state(invalid)))"
            ]
        );
    }

    #[test]
    fn scoped_hover_requires_evidence_in_every_alternative() {
        let source = ".list{@scope(&){@media (hover:hover){& :where(:scope>.item:hover,:scope>:has(.item:hover)){color:red}}}}";
        let rules = parse_rules(source, 0, None).unwrap();
        assert!(
            rules
                .iter()
                .any(|r| r.css_scope.is_some() && !r.values.is_empty())
        );
        for branch in [".item", ":not(:hover)", ":has(.item)"] {
            assert!(parse_rules(&source.replace(":has(.item:hover)", branch), 0, None).is_err());
        }
    }

    #[test]
    fn nested_exclusions_do_not_consume_the_following_predicates() {
        let css = ".panel { &:not(.closed):has(>input:checked), &:not(input):empty, &:not(.disabled):focus {color:red} }";
        let mut report = Recovery::default();
        let rules = parse_rules(css, 0, Some(&mut report)).unwrap();
        assert_eq!(report.rules, 0);
        assert_eq!(
            rules.iter().map(|r| r.class.as_str()).collect::<Vec<_>>(),
            [
                "panel.@not(closed).@child(@input&@checked)",
                "panel.@not(@input).@position(11,0,0)",
                "panel.@not(disabled):focus",
            ]
        );
    }
    #[test]
    fn logical_subject_lists_keep_their_paths_and_require_a_nesting_reference() {
        let css = ".tree {
            :is(&,& :is(ul,menu)):has(>li>details[open]) { &>li { opacity:0 } }
            :where(&,& .inner) > button { height:30px }
            :is(.unrelated,.other) { width:10px }
        }";
        let mut report = Recovery::default();
        let rules = parse_rules(css, 0, Some(&mut report)).unwrap();
        assert_eq!(report.rules, 1);
        assert_eq!(
            rules
                .iter()
                .filter(|r| !r.values.is_empty())
                .map(|r| r.class.as_str())
                .collect::<Vec<_>>(),
            [
                "@is(tree,@is(@ul,@menu)&@via(tree)).@chain(18,*,0,@li/18,*,0,@details&@[open])> @li",
                "@where(tree,inner&@via(tree))> @button"
            ]
        );
    }

    #[test]
    fn logical_nesting_groups_both_references_for_maximum_specificity() {
        let rules = parse_rules(
            ".low,.high.other { &:not(&:active) {height:50px} }",
            0,
            None,
        )
        .unwrap();
        let classes = rules
            .iter()
            .filter(|r| !r.values.is_empty())
            .map(|r| r.class.as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            classes,
            ["@is(low,high&other).@not(@is(low,high&other)&@state(active))"]
        );
    }

    #[test]
    fn logical_nesting_keeps_parent_path_and_rejects_unbound_references() {
        let mut report = Recovery::default();
        let css = ".row { & > .item { &:not(&:active,&:last-of-type) {color:red} } } .outside:not(&:hover) {color:red}";
        let rules = parse_rules(css, 0, Some(&mut report)).unwrap();
        assert_eq!(report.rules, 1);
        let matched = rules
            .iter()
            .filter(|r| !r.values.is_empty())
            .collect::<Vec<_>>();
        assert_eq!(matched.len(), 1);
        assert_eq!(
            matched[0].class,
            "row> item.@not(item&@via(row>)&@state(active),item&@via(row>)&@state(last-of-type))"
        );
    }

    #[test]
    fn structural_logical_arguments_keep_their_position_queries() {
        let mut report = Recovery::default();
        let css = ".a:not(:empty), .b:where(:only-child), .c:is(:only-of-type), .d:not(:empty()) {color:red}";
        let rules = parse_rules(css, 0, Some(&mut report)).unwrap();
        assert_eq!(report.rules, 1);
        assert_eq!(
            rules.iter().map(|r| r.class.as_str()).collect::<Vec<_>>(),
            [
                "a.@not(@position(11,0,0))",
                "b.@where(@position(9,0,0))",
                "c.@is(@position(10,0,0))"
            ]
        );
    }

    #[test]
    fn projected_empty_conditions_reject_function_syntax() {
        let mut report = Recovery::default();
        let css = ".row:has(> .slot:empty), .row:has(.slot:not(:empty)), .row:has(.slot:empty()) {color:red}";
        let rules = parse_rules(css, 0, Some(&mut report)).unwrap();
        assert_eq!(report.rules, 1);
        assert_eq!(
            rules.iter().map(|r| r.class.as_str()).collect::<Vec<_>>(),
            [
                "row.@child(slot&@empty)",
                "row.@has(slot&@not(@state(empty)))"
            ]
        );
    }

    #[test]
    fn placeholder_visibility_is_separate_from_hint_paint() {
        let mut report = Recovery::default();
        let rules=parse_rules("input:placeholder-shown::placeholder, .group:has(> textarea:placeholder-shown), .field:not(:placeholder-shown), input:placeholder-shown() {color:red}",0,Some(&mut report)).unwrap();
        assert_eq!(report.rules, 1);
        assert_eq!(
            rules.iter().map(|r| r.class.as_str()).collect::<Vec<_>>(),
            [
                "@input.@self(@placeholder-shown)::placeholder",
                "group.@child(@textarea&@placeholder-shown)",
                "field.@not(@self(@placeholder-shown))",
            ]
        );
    }

    #[test]
    fn subject_ordinals_do_not_filter_the_counted_siblings() {
        let mut report = Recovery::default();
        let css = ".group { &:has(> .child:nth-child(2n+1)) > button, &:has(input:only-of-type), &:has(> .item :nth-child(2)), &:has(> .item >), &:has(>.x:nth-of-type(nope)) {color:red} }";
        let rules = parse_rules(css, 0, Some(&mut report)).unwrap();
        assert_eq!(report.rules, 2);
        let classes = rules
            .iter()
            .filter(|r| !r.values.is_empty())
            .map(|r| r.class.as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            classes,
            [
                "group.@position(18,2,1,child)> @button",
                "group.@position(29,0,0,@input)",
                "group.@chain(18,*,0,item/24,0,2,@*)"
            ]
        );
    }

    #[test]
    fn nested_references_keep_source_state_and_path() {
        let css = r#".toggle { :where(:root:has(&:checked)) {--lock: } .group:has(> &:focus) {color:red} }
        .panel > .toggle:checked { :root:has(&) {color:blue} }
        .toggle { :root:has(&:unknown) {color:green} }"#;
        let mut report = Recovery::default();
        let rules = parse_rules(css, 0, Some(&mut report)).unwrap();
        assert_eq!(report.rules, 1);
        assert_eq!(
            rules
                .iter()
                .filter(|r| !r.values.is_empty())
                .map(|r| r.class.as_str())
                .collect::<Vec<_>>(),
            [
                "@where(@root&@has(toggle&@checked))",
                "group.@child(toggle&@focus)",
                "@root.@chain(24,*,0,panel/18,*,0,toggle&@checked)"
            ]
        );
    }
    #[test]
    fn nested_relative_lists_preserve_sibling_edges_and_reject_recursive_dependencies() {
        let css = ".panel { &.open, .switch:checked ~ & { :root:has(&) {--flag: } } }
                   .a:has(.b) { :root:has(&) {color:red} }
                   .a:first-child + .b { :root:has(&) {color:blue} }";
        let mut report = Recovery::default();
        let rules = parse_rules(css, 0, Some(&mut report)).unwrap();
        assert_eq!(report.rules, 2);
        assert_eq!(
            rules
                .iter()
                .filter(|r| !r.values.is_empty())
                .map(|r| r.class.as_str())
                .collect::<Vec<_>>(),
            ["@root.@is(@has(panel&open),@has(panel&@earlier(switch&@checked)))"]
        );
    }
    #[test]
    fn nested_subjects_preserve_both_edges_and_the_state_target() {
        let css = ".a { [dir=rtl] &,[title] > &,.flag:checked + &, &:focus-visible ~ .panel .label, & > :first-child, & *:hover {color:red} }";
        let mut report = Recovery::default();
        let rules = parse_rules(css, 0, Some(&mut report)).unwrap();
        assert_eq!(report.rules, 0);
        let classes = rules
            .iter()
            .filter(|r| !r.values.is_empty())
            .map(|r| r.class.as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            classes,
            [
                "@[dir=rtl] a",
                "@[title]> a",
                "a.@prev(flag&@checked)",
                "panel.@earlier(a&@focus-visible) label",
                "a> @*:first-child",
                "a @*:hover"
            ]
        );
    }

    #[test]
    fn relative_filtered_rank_separates_subject_and_counted_siblings() {
        let rule = parse(
            ".x:has(>button:nth-child(2 of .member, input:checked):hover){color:red}",
            0,
        )
        .unwrap();
        assert_eq!(
            rule[0].class,
            "x.@child(@button&@rank(13,0,2,member,@input&@checked)&@hover)"
        );
        for query in [
            "button:nth-of-type(2 of .member)",
            "button:nth-child(1 of .a):nth-child(2)",
            "button:nth-child(1 of .a) .other",
            "button:nth-child(1 of )",
        ] {
            assert!(parse(&format!(".x:has({query}){{color:red}}"), 0).is_err());
        }
    }

    #[test]
    fn filtered_indices_and_relations_keep_invalid_branches_local() {
        let mut report = Recovery::default();
        let css = ".x:nth-child(2n+1 of [title], input:checked),.x:nth-last-child(-n+2 of .item),.x:nth-child(1 of),.x:nth-of-type(2 of .item),.x:has(~ .next, > .child),.x:has(+ ) {color:red}";
        let rules = parse_rules(css, 0, Some(&mut report)).unwrap();
        assert_eq!(report.rules, 3);
        assert_eq!(
            rules.iter().map(|r| r.class.as_str()).collect::<Vec<_>>(),
            [
                "x.@position(13,2,1,@[title],@input&@checked)",
                "x.@position(14,-1,2,item)",
                "x.@is(@later(next),@child(child))",
            ]
        );
        assert!(parse(css, 0).is_err());
    }

    #[test]
    fn recovery_is_local_and_preserves_offsets() {
        let css = "@unknown { .wrong { color: red } } @layer a { :host, .ok { broken; color: blue; animation: missing 1s } } .after { width: 8px }";
        assert!(parse(css, 7).is_err());
        let mut report = Recovery::default();
        let rules = parse_rules(css, 7, Some(&mut report)).unwrap();
        assert_eq!((report.rules, report.declarations), (2, 2));
        let ok = rules.iter().find(|r| r.class == "ok").unwrap();
        assert_eq!(ok.layer, ["a"]);
        assert_eq!(ok.values.len(), 1);
        assert_eq!(ok.values[0].byte, 7 + css.find("color: blue").unwrap());
        assert_eq!(rules.last().unwrap().class, "after");
        assert!(parse(css, 7).is_err());
    }

    #[test]
    fn nested_named_layers_keep_selector_and_cascade_path() {
        let rules = parse(
            "@layer outer { .a,.b { @layer x.y { color: red } width: 8px } }",
            0,
        )
        .unwrap();
        for class in ["a", "b"] {
            let mut matching = rules.iter().filter(|r| r.class == class);
            let inner = matching.next().unwrap();
            assert_eq!(inner.layer, ["outer", "x", "y"]);
            assert_eq!(inner.values[0].name, "color");
            let outer = matching.next().unwrap();
            assert_eq!(outer.layer, ["outer"]);
            assert_eq!(outer.values[0].name, "width");
        }
    }

    #[test]
    fn consecutive_states_keep_each_condition() {
        let rules=parse(".a:active:focus,.b:focus:hover:active {color:red} .c:focus { &:hover {color:blue} } .d { & :active:focus {color:red} }",0).unwrap();
        assert_eq!(
            rules.iter().map(|r| r.class.as_str()).collect::<Vec<_>>(),
            [
                "a.@state(active):focus",
                "b.@state(focus).@state(hover):active",
                "c.@state(focus):hover",
                "d @*.@state(active):focus"
            ]
        );
        assert!(parse(".a:active:unknown{color:red}", 0).is_err());
    }

    #[test]
    fn nested_states_preserve_guards_and_specificity() {
        let rules = parse(
            r#".button { @media (hover:hover) { &:hover { color: red } } }
            .button:is(.locked,:disabled,[disabled]) { &:not(.ghost,.link) { color: gray } }
            [data-theme="dark"] { padding-inline: 1rem; margin-block: 2px 3px }"#,
            0,
        )
        .unwrap();
        assert_eq!(rules[0].class, "button:hover");
        assert_eq!(rules[1].class, "button.locked.@!ghost,link");
        assert_eq!(rules[2].class, "button.@!ghost,link:disabled");
        assert_eq!(rules[3].class, "button.@[disabled].@!ghost,link");
        assert_eq!(rules[4].class, "@[data-theme=dark]");
        assert_eq!(
            rules[4]
                .values
                .iter()
                .map(|d| d.name.as_str())
                .collect::<Vec<_>>(),
            ["padding-inline", "margin-block"]
        );
        assert!(parse(".button { @media (hover:hover) { color: red } }", 0).is_err());
        assert!(
            parse(
                ".button { @media (hover:none) { &:hover { color: red } } }",
                0
            )
            .is_err()
        );
    }

    #[test]
    fn resolution_converts_units_and_intersects_ranges() {
        let rules = parse(
            "@media (96dpi < resolution <= 2x) {
            @media (resolution:1.25dppx) {.a{color:red}}
            @media (max-resolution:1x) {.never{color:red}}
            @media (min-resolution:50dpcm) {.b{color:blue}}
        }",
            0,
        )
        .unwrap();
        assert_eq!(rules.len(), 2);
        assert!(rules[0].viewport_ranges.matches([240., 1., 1.25]));
        assert!(!rules[0].viewport_ranges.matches([240., 1., 1.5]));
        assert!(!rules[1].viewport_ranges.matches([240., 1., 1.25]));
        assert!(rules[1].viewport_ranges.matches([240., 1., 2.]));
    }
    #[test]
    fn viewport_axes_intersect_and_reject_malformed_ranges() {
        let rules = parse(
            "@media (12em < height <= 240px) and (aspect-ratio:4/3){
            @media (min-height:241px){.impossible{color:black}}
            @media (max-aspect-ratio:1/1){.also-impossible{color:red}}
            .yes{color:blue}
        }",
            0,
        )
        .unwrap();
        assert_eq!(rules.len(), 1);
        let range = rules[0].viewport_ranges;
        assert!(range.matches([240., 4. / 3., 1.]));
        assert!(!range.matches([192., 4. / 3., 1.]));
        assert!(!range.matches([240., 1., 1.]));
        assert!(!range.matches([241., 4. / 3., 1.]));
        for condition in [
            "resolution:1",
            "resolution:-1dpi",
            "resolution:2px",
            "2x > resolution < 1x",
            "height:20%",
            "aspect-ratio:1/0",
            "aspect-ratio:-1/2",
            "height:3/2",
            "aspect-ratio:3px",
            "3/2 < aspect-ratio > 2",
            "min-height:10px junk",
        ] {
            assert!(
                parse(&format!("@media ({condition}){{.bad{{color:red}}}}"), 0).is_err(),
                "{condition}"
            );
        }
    }
    #[test]
    fn orientation_intersects_width_motion_and_nested_rules() {
        let rules = parse(
            "@media (orientation:landscape) and (width > 240px) {
            @media (orientation:portrait) {.never {color:blue}}
            @media (prefers-reduced-motion:reduce) {.panel {color:red}}
        }",
            0,
        )
        .unwrap();
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].landscape, Some(true));
        assert_eq!(rules[0].reduced_motion, Some(true));
        assert_eq!(rules[0].media, Some((true, 240f32.next_up())));
        assert!(parse("@media (orientation:horizontal) {.bad {color:red}}", 0).is_err());
    }

    #[test]
    fn media_ranges_preserve_strict_fractional_edges() {
        let rule = |query: &str| {
            parse(&format!("@media ({query}) {{.x {{color:red}}}}"), 0)
                .unwrap()
                .pop()
                .unwrap()
        };
        for query in ["20rem < width <= 640.5px", "640.5px >= width > 320px"] {
            let r = rule(query);
            assert_eq!(r.media, Some((true, 320f32.next_up())));
            assert_eq!(r.media_upper, Some(640.5));
        }
        for query in ["width:0", "0px = width", "width = 0"] {
            let r = rule(query);
            assert_eq!(r.media, Some((true, 0.)));
            assert_eq!(r.media_upper, Some(0.));
        }
        assert_eq!(
            rule("width < 40rem").media,
            Some((false, 640f32.next_down()))
        );
    }

    #[test]
    fn responsive_escaped_classes_keep_media_and_pseudo_state_separate() {
        let rules = parse(
            r"@layer utilities { @media (width >= 40rem) {
            .sm\:px-8 { padding-inline: 2rem }
            .sm\:hover\:blue:hover {color: blue}
        } } @media(width<=48em) { .x { color: red } }",
            0,
        )
        .unwrap();
        assert_eq!(rules[1].class, "sm\u{1f}px-8");
        assert_eq!(rules[1].media, Some((true, 640.0)));
        assert_eq!(rules[2].class, "sm\u{1f}hover\u{1f}blue:hover");
        assert_eq!(rules[3].media, Some((false, 768.0)));
        for condition in [
            "10px < width > 40rem",
            "10px = width = 20px",
            "width == 20px",
            "width >= -2em",
            "width >= -1.5px",
            "width >= 1vw",
        ] {
            assert!(parse(&format!("@media ({condition}) {{ .x {{color:red}} }}"), 0).is_err());
        }
    }

    #[test]
    fn nested_atoms_and_siblings_keep_their_subject() {
        let rules=parse(".bar { & {color:blue} &.selected[title] { color:red } &:checked { & + .next { color:green } } }",0).unwrap();
        let names = rules
            .iter()
            .filter(|r| !r.values.is_empty())
            .map(|r| r.class.as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            names,
            ["bar", "bar.selected.@[title]", "next.@prev(bar&@checked)"]
        );
    }
    #[test]
    fn placeholder_aliases_separate_owner_states_from_hint_paint() {
        let mut report = Recovery::default();
        let rules = parse_rules(
            "::-WEBKIT-input-placeholder {color:red}
             input::-moz-placeholder {color:red}
             .field:focus::-ms-input-placeholder {color:red}
             .field {
                 &:focus::-webkit-input-placeholder {color:red}
                 & ::-moz-placeholder {color:red}
             }
             .field:-moz-placeholder {color:red}
             .field:-ms-input-placeholder {color:red}
             .field::-bad-placeholder {color:red}",
            0,
            Some(&mut report),
        )
        .unwrap();
        assert_eq!(report.rules, 1);
        assert_eq!(
            rules
                .iter()
                .filter(|r| !r.values.is_empty())
                .map(|r| r.class.as_str())
                .collect::<Vec<_>>(),
            [
                "@*::placeholder",
                "@input::placeholder",
                "field:focus::placeholder",
                "field:focus::placeholder",
                "field @*::placeholder",
                "field.@self(@placeholder-shown)",
                "field.@self(@placeholder-shown)"
            ]
        );
    }
    #[test]
    fn placeholder_keeps_descendant_boundary() {
        let mut report = Recovery::default();
        let rules = parse_rules(
            "::placeholder {color:red} .editor { &::placeholder, & ::placeholder {color:blue} }",
            0,
            Some(&mut report),
        )
        .unwrap();
        assert_eq!(report.rules, 0);
        assert_eq!(
            rules
                .iter()
                .filter(|r| !r.values.is_empty())
                .map(|r| r.class.as_str())
                .collect::<Vec<_>>(),
            [
                "@*::placeholder",
                "editor::placeholder",
                "editor @*::placeholder"
            ]
        );
    }
    #[test]
    fn nested_positions_match_flat_selectors() {
        for formula in ["2", "odd", "-n+4", "2n + 1"] {
            let mut report = Recovery::default();
            let source = format!(
                ".item:nth-child({formula}) {{color:blue}} .item {{ &:nth-child({formula}) {{color:red}} }}"
            );
            let rules = parse_rules(&source, 0, Some(&mut report)).unwrap();
            let classes = rules
                .iter()
                .filter(|r| !r.values.is_empty())
                .map(|r| r.class.as_str())
                .collect::<Vec<_>>();
            assert_eq!(classes.len(), 2);
            assert_eq!(classes[0], classes[1]);
        }

        for state in ["first-child", "last-child", "first-of-type", "last-of-type"] {
            let nested = format!(".item {{ &:{state} {{color:red}} }}");
            let mut report = Recovery::default();
            let rules = parse_rules(&nested, 0, Some(&mut report)).unwrap();
            assert_eq!(
                rules.iter().find(|r| !r.values.is_empty()).unwrap().class,
                format!("item:{state}")
            );
        }
    }
    #[test]
    fn progress_parts_keep_the_owner_and_require_double_colons() {
        let mut report = Recovery::default();
        let rules=parse_rules("progress:-webkit-progress-value{color:red} progress::-webkit-progress-value{color:green} .bar{&::-webkit-progress-bar{background:blue}&::-moz-progress-bar{background:green}&::-MS-FILL{background:blue}&:-ms-fill{background:red}}",0,Some(&mut report)).unwrap();
        assert_eq!(
            rules
                .iter()
                .filter(|r| !r.values.is_empty())
                .map(|r| r.class.as_str())
                .collect::<Vec<_>>(),
            [
                "@progress::-webkit-progress-value",
                "bar::-webkit-progress-bar",
                "bar::-moz-progress-bar",
                "bar::-ms-fill"
            ]
        );
    }
    #[test]
    fn disclosure_content_requires_double_colon() {
        let mut report = Recovery::default();
        let rules = parse_rules(
            "details:details-content {color:red} details::details-content {color:blue}",
            0,
            Some(&mut report),
        )
        .unwrap();
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].class, "@details::details-content");
    }
    #[test]
    fn prefixes_and_siblings_retain_generated_sides_and_guards() {
        let mut report = Recovery::default();
        let rules=parse_rules(".box { [dir=rtl] &:before, .flag + &:focus-within::after, & + .item:not(:nth-child(2))::before, & ~ .next:focus > .child {color:red} } .box + .next:focus > .child {color:blue}",0,Some(&mut report)).unwrap();
        assert_eq!(report.rules, 0);
        assert_eq!(
            rules.iter().map(|r| r.class.as_str()).collect::<Vec<_>>(),
            [
                "@[dir=rtl] box::before",
                "box.@prev(flag):focus-within::after",
                "item.@not(@position(5,0,2)).@prev(box)::before",
                "next.@earlier(box):focus> child",
                "next.@prev(box):focus> child"
            ]
        );
    }

    #[test]
    fn sibling_lists_preserve_source_conjunction_and_target() {
        let mut report = Recovery::default();
        let rules=parse_rules(".group { &>input:is([type=checkbox],[type=radio]):checked~.title:after, &:where(input:is(.a,.b):checked~.body) {color:red} & input:is(:checked,:indeterminate) {&~.off {opacity:0}} } .bad:is(.a,:unknown) + .x {color:red}",0,Some(&mut report)).unwrap();
        assert_eq!(report.rules, 1);
        assert_eq!(
            rules
                .iter()
                .filter(|r| !r.values.is_empty())
                .map(|r| r.class.as_str())
                .collect::<Vec<_>>(),
            [
                "group> title.@is(@earlier(@input&@checked&@[type=checkbox]),@earlier(@input&@checked&@[type=radio]))::after",
                "group.@where(body&@is(@earlier(@input&@checked&a),@earlier(@input&@checked&b)))",
                "group off.@is(@earlier(@input&@checked),@earlier(@input&@indeterminate))"
            ]
        );
    }
    #[test]
    fn nested_sibling_prefix_and_zero_weight_are_independent() {
        let mut report = Recovery::default();
        let rules=parse_rules(".wrap { & > .toggle { &:checked + .next, :where(&:checked ~ .other) > .child, :where(&) {color:blue} } } .toggle { :where(&::before), :where(&:unknown) {color:red} }",0,Some(&mut report)).unwrap();
        assert_eq!(report.rules, 2);
        assert_eq!(
            rules
                .iter()
                .filter(|r| !r.values.is_empty())
                .map(|r| r.class.as_str())
                .collect::<Vec<_>>(),
            [
                "wrap> next.@prev(toggle&@checked)",
                "@where(wrap)> @where(other&@earlier(toggle&@checked))> child",
                "@where(wrap)> @where(toggle)"
            ]
        );
    }
    #[test]
    fn nested_edges_preserve_relation_and_focus_state() {
        let mut report = Recovery::default();
        let rules = parse_rules(
            ".container { & > .item, & .deep, &>*, &:focus-within, & + .next, & + + .bad {color:red} }",
            0,
            Some(&mut report),
        )
        .unwrap();
        assert_eq!(report.rules, 1);
        assert_eq!(
            rules.iter().map(|r| r.class.as_str()).collect::<Vec<_>>(),
            [
                "container> item",
                "container deep",
                "container> @*",
                "container:focus-within",
                "next.@prev(container)"
            ]
        );
    }

    #[test]
    fn attached_nesting_prefix_keeps_the_subject_and_its_ancestor_edges() {
        let css = ".box > .item {input& {width:12px} input & {width:13px} & input {width:14px}
            .active[title]&:focus {height:15px} }
            .item,.high.other {button& {width:21px}}";
        let rules = parse_rules(css, 0, None).unwrap();
        let classes = rules
            .iter()
            .filter(|r| !r.values.is_empty())
            .map(|r| r.class.as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            classes,
            [
                "box> @input.item",
                "@input box> item",
                "box> item @input",
                "box> active.@[title].item:focus",
                "@button.@is(item,high&other)"
            ]
        );
    }

    #[test]
    fn sibling_sources_keep_descendant_evidence_on_one_element() {
        let mut report = Recovery::default();
        let css = ".tab { &:is(.tabs > .tab) { &:is(label:has(:checked)) { & + .panel {display:block} } } }
                   .box:has(.x):has(.y) + .target {width:40px}";
        let rules = parse_rules(css, 0, Some(&mut report)).unwrap();
        let selectors = rules
            .iter()
            .filter(|r| !r.values.is_empty())
            .map(|r| r.class.as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            selectors,
            ["panel.@via(tabs>).@prev(tab&tab&@label&@has(@checked))"]
        );
        assert_eq!(report.rules, 1);
    }

    #[test]
    fn nested_focus_accepts_compound_exclusions_and_chained_states() {
        let mut report = Recovery::default();
        let rules = parse_rules(".item { &[tabindex]:focus:not(.closed,.item[open]) {width:10px} &:focus-within:not(.closed):hover {height:20px} &:active.foo[data-x] {color:red} &:focus:unknown {color:red} }",0,Some(&mut report)).unwrap();
        assert_eq!(report.rules, 1);
        assert_eq!(
            rules[0].class,
            "item.@[tabindex].@state(focus).@not(closed,item&@[open])"
        );
        assert_eq!(
            rules[1].class,
            "item.@state(focus-within).@not(closed):hover"
        );
        assert_eq!(rules[2].class, "item.@state(active).foo.@[data-x]");
    }

    #[test]
    fn focus_alias_only_normalizes_pseudo_names() {
        let mut report = Recovery::default();
        for selector in [
            ".Mixed:STATE",
            ".Mixed:has(> .Child:STATE)",
            ".Mixed:not(:STATE)",
            ".Mixed:STATE + .Next",
            ".Mixed:is(:STATE,.Other)",
        ] {
            let mut parse = |state: &str| {
                let css = selector.replace("STATE", state) + " {color:red}";
                let rules = parse_rules(&css, 0, Some(&mut report)).unwrap();
                assert!(!rules.is_empty(), "{css}");
                rules.into_iter().map(|r| r.class).collect::<Vec<_>>()
            };
            assert_eq!(parse("-MoZ-FocusRing"), parse("focus-visible"));
            assert_eq!(parse("FOCUS-VISIBLE"), parse("focus-visible"));
        }
        let rules = parse_rules(
            ".FOCUS-VISIBLE {color:blue} .x::-moz-focus-outer{color:red}",
            0,
            Some(&mut report),
        )
        .unwrap();
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].class, "FOCUS-VISIBLE");
    }

    #[test]
    fn guarded_active_and_relative_focus_list_keep_their_states() {
        let mut report = Recovery::default();
        let rules = parse_rules(r#".btn {
            &:active:not(.locked,[aria-pressed=true],[aria-current]:not([aria-current=false],[aria-current=""])) { color: blue }
            &:focus-visible, &:has(:focus-visible) { outline-width: 2px }
        }"#,0,Some(&mut report)).unwrap();
        assert_eq!(report.rules, 0);
        assert_eq!(rules.len(), 3);
        assert_eq!(rules[2].class, "btn.@has(@focus-visible)");
        assert_eq!(
            rules[0].class,
            "btn.@!locked,[aria-pressed=true],[aria-current!=false|]:active"
        );
        assert_eq!(rules[1].class, "btn:focus-visible");
    }

    #[test]
    fn font_face_descriptors_are_explicit() {
        let rules=parse(r#"@font-face{font-family:"Brand";src:url("item.ttf") format("truetype");font-weight:400;font-style:normal;font-display:swap}"#,0).unwrap();
        let range=parse("@font-face{font-family:A;font-weight:bold 100; src:url(a) format(woff2), url(b), url(c) format(opentype)}",0).unwrap();
        let face = range[0].font_face.as_ref().unwrap();
        assert_eq!(face.weight, (100, 700));
        assert_eq!(face.urls, ["b", "c"]);
        let font = rules[0].font_face.as_ref().unwrap();
        assert_eq!((&*font.family, &*font.urls[0]), ("Brand", "item.ttf"));
        for src in [
            "local(Arial)",
            "url(a),",
            "url(a);font-weight:0",
            "url(a);font-weight:1 500 900",
            "url(a),url(b),url(c),url(d),url(e),url(f),url(g),url(h),url(i)",
            "url(a) format(woff2)",
            "url(a);font-weight:1001",
            "url(a);font-display:block",
            "url(a);unicode-range:U+42",
        ] {
            assert!(
                parse(&format!("@font-face{{font-family:Brand;src:{src}}}"), 0).is_err(),
                "{src}"
            );
        }
        assert!(
            parse(
                "@media (min-width:100px){@font-face{font-family:Brand;src:url(a)}}",
                0
            )
            .is_err()
        );
    }
    #[test]
    fn conditional_declarations_preserve_order_and_scope() {
        let rules = parse(
            ".a,.b { padding: 1px; @media(width >= 23rem) {padding: 2px} padding: 3px; }",
            0,
        )
        .unwrap();
        assert_eq!(rules.len(), 6);
        for name in ["a", "b"] {
            let list: Vec<_> = rules
                .iter()
                .filter(|r| r.class == name)
                .map(|r| (r.values[0].source.as_str(), r.media))
                .collect();
            assert_eq!(
                list,
                [("1px", None), ("2px", Some((true, 368.0))), ("3px", None)]
            );
        }
        let nested = ".a { @media(width >= 20em) { @media(width <= 60em) { padding: 1px; } } }";
        let rules = parse(nested, 0).unwrap();
        let matched = rules.iter().find(|r| !r.values.is_empty()).unwrap();
        assert_eq!(
            (matched.media, matched.media_upper),
            (Some((true, 320.)), Some(960.))
        );
        assert!(
            parse(&nested.replace("60em", "10em"), 0)
                .unwrap()
                .iter()
                .all(|r| r.values.is_empty())
        );
        assert!(parse(&nested.replace("60em", "10vh"), 0).is_err());
    }
}
