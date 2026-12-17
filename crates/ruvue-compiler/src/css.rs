//! CSS Syntax tokenization, stylesheet and declaration parsing are provided by cssparser.
use super::*;
use cssparser::{
    AtRuleParser, CowRcStr, DeclarationParser, ParseError, ParseErrorKind, Parser, ParserState,
    QualifiedRuleParser, RuleBodyItemParser, RuleBodyParser, StyleSheetParser, Token,
};

type Parsed<T> = std::result::Result<T, ParseError<Error>>;

struct Sheet {
    base: usize,
    allow_media: bool,
    frozen: bool,
}
struct Properties(usize, bool);

fn fail(error: ParseError<Error>, at: usize) -> Error {
    match error.kind {
        ParseErrorKind::Custom(e) => e,
        _ => Error::new(at, "Invalid CSS rule or declaration"),
    }
}
pub fn parse(css: &str, base: usize, frozen: bool) -> Result<Vec<StyleRule>> {
    let mut parser = Parser::new(css);
    let mut rules = vec![];
    let mut sheet = Sheet {
        base,
        allow_media: !frozen,
        frozen,
    };
    for rule in StyleSheetParser::new(&mut parser, &mut sheet) {
        rules.extend(rule.map_err(|(err, text, _)| {
            fail(err, base + (text.as_ptr() as usize - css.as_ptr() as usize))
        })?);
    }
    Ok(rules)
}
impl<'i> QualifiedRuleParser<'i> for Sheet {
    type Prelude = String;
    type QualifiedRule = Vec<StyleRule>;
    type Error = Error;
    fn parse_prelude(&mut self, p: &mut Parser<'i>) -> Parsed<String> {
        let mut class = String::new();
        loop {
            p.expect_delim('.')?;
            let ident = p.expect_ident_cloned()?;
            if ident.contains([' ', ':']) {
                return Err(ParseError::unexpected_token());
            }
            class.push_str(&ident);
            if let Ok(state) = p.try_parse(|p| {
                p.expect_colon()?;
                p.expect_ident_cloned()
            }) {
                if !(matches!(&*state, "hover" | "active" | "focus-visible" | "disabled")
                    || self.allow_media && matches!(&*state, "focus-within" | "focus"))
                {
                    return Err(ParseError::unexpected_token());
                }
                class.push(':');
                class.push_str(&state);
            }
            if self.allow_media && p.try_parse(|p| p.expect_colon()).is_ok() {
                p.expect_colon()?;
                p.expect_ident_matching("placeholder")?;
                class.push_str("::placeholder");
                break;
            }
            if !self.allow_media || p.is_exhausted() {
                break;
            }
            p.expect_whitespace()?;
            class.push(' ');
        }
        Ok(class)
    }
    fn parse_block(
        &mut self,
        class: String,
        start: &ParserState,
        p: &mut Parser<'i>,
    ) -> Parsed<Vec<StyleRule>> {
        let mut values = vec![];
        let byte = self.base + start.position().byte_index();
        let mut declarations = Properties(self.base, self.frozen);
        for decl in RuleBodyParser::new(p, &mut declarations) {
            values.extend(decl.map_err(|(err, _, _)| ParseError::custom(fail(err, byte)))?);
        }
        Ok(vec![StyleRule {
            class,
            byte,
            values,
            media: None,
        }])
    }
}
impl<'i> AtRuleParser<'i> for Sheet {
    type Prelude = (bool, u32);
    type AtRule = Vec<StyleRule>;
    type Error = Error;
    fn parse_prelude(&mut self, name: CowRcStr<'i>, p: &mut Parser<'i>) -> Parsed<Self::Prelude> {
        if !self.allow_media || name != "media" {
            return Err(ParseError::unexpected_token());
        }
        p.expect_parenthesis_block()?;
        p.parse_nested_block(|q| {
            let min = match &**q.expect_ident()? {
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
                } if *n >= 0 && unit.eq_ignore_ascii_case("px") => Ok((min, *n as u32)),
                _ => Err(ParseError::unexpected_token()),
            }
        })
    }
    fn parse_block(
        &mut self,
        media: Self::Prelude,
        start: &ParserState,
        p: &mut Parser<'i>,
    ) -> Parsed<Vec<StyleRule>> {
        let mut result = vec![];
        let mut nested = Sheet {
            base: self.base,
            allow_media: false,
            frozen: self.frozen,
        };
        for item in StyleSheetParser::new(p, &mut nested) {
            let mut rules = item.map_err(|(e, _, _)| {
                ParseError::custom(fail(e, self.base + start.position().byte_index()))
            })?;
            for r in &mut rules {
                r.media = Some(media)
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
        while !p.is_exhausted() {
            p.skip_whitespace();
            let pos = p.position();
            let token = p.next()?;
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
        declaration(&name, &parts, at, self.1).map_err(ParseError::custom)
    }
}
fn declaration(key: &str, parts: &[&str], at: usize, frozen: bool) -> Result<Vec<Declaration>> {
    let joined = parts.join(" ");
    let val = joined.as_str();
    let invalid = || Error::new(at, format!("Unsupported CSS declaration {key}: {val}"));
    if val.is_empty() {
        return Err(invalid());
    }
    let mut values = vec![];
    let mut push = |name: &str, value: &str| values.push(Declaration::new(name, value, at));
    if matches!(key, "grid-row" | "grid-column")
        && (frozen
            || parts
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
    fn delimiters_inside_tokens_do_not_split_rules_or_declarations() {
        let css =
            r#"/* α */ .card { font-family: "a; } /* b */"; /* ; */ color: rgb(1 2 3 / 50%); }"#;
        let rules = parse(css, 11, false).unwrap();
        assert_eq!(rules.len(), 1);
        let values = &rules[0].values;
        assert_eq!(values.len(), 2);
        assert_eq!(values[0].source, r#""a; } /* b */""#);
        assert_eq!(values[1].byte, 11 + css.find("color").unwrap());
        assert_eq!(values[1].source, "rgb(1 2 3 / 50%)");
    }

    #[test]
    fn media_is_limited_to_single_width_queries() {
        let css = "@media (max-width: 480px) { .card { width: 40vw } }";
        assert_eq!(parse(css, 0, false).unwrap()[0].media, Some((false, 480)));
        assert!(parse(css, 0, true).is_err());
        assert!(parse(&css.replace("480px", "30em"), 0, false).is_err());
        assert!(parse(&format!("@media (min-width: 1px) {{ {css} }}"), 0, false).is_err());
        assert!(parse(".card > .inner { color: red }", 0, false).is_err());
    }
}
