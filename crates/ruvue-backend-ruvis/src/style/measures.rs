//! Lower scalar custom properties to checked arithmetic. Only the slot values
//! vary at mount time. Selectors, units and property precedence stay here.
use super::{Declaration, Error, Registrations, Style, UiNode, values};
use CssStep::*;
use cssparser::{ParseError, Parser, Token};
use ruvue_view::binary::scalar::{CssScalar, CssStep};
use std::collections::BTreeMap;

type Program = Vec<CssStep>;
type Parsed<T> = Result<T, ParseError<()>>;

pub(crate) fn custom_name(name: &str) -> bool {
    let mut input = Parser::new(name);
    name.starts_with("--")
        && name.len() > 2
        && input
            .expect_ident_cloned()
            .is_ok_and(|s| s.as_ref() == name)
        && input.is_exhausted()
}

struct Expression<'a> {
    style: &'a Style,
    font: Option<values::FontUnits>,
    steps: Program,
}

impl Expression<'_> {
    fn sum(&mut self, p: &mut Parser, depth: u8) -> Parsed<()> {
        self.product(p, depth)?;
        while !p.is_exhausted() {
            let op = match p.next()? {
                Token::Delim('+') => Add,
                Token::Delim('-') => Sub,
                _ => return Err(ParseError::unexpected_token()),
            };
            self.product(p, depth)?;
            self.steps.push(op);
        }
        Ok(())
    }

    fn product(&mut self, p: &mut Parser, depth: u8) -> Parsed<()> {
        self.term(p, depth)?;
        loop {
            let op = if p.try_parse(|q| q.expect_delim('*')).is_ok() {
                Mul
            } else if p.try_parse(|q| q.expect_delim('/')).is_ok() {
                Div
            } else {
                return Ok(());
            };
            self.term(p, depth)?;
            self.steps.push(op);
        }
    }

    fn term(&mut self, p: &mut Parser, depth: u8) -> Parsed<()> {
        if depth > 32 || self.steps.len() > 256 {
            return Err(ParseError::unexpected_token());
        }
        let start = p.position();
        match p.next()? {
            Token::ParenthesisBlock if depth != 0 => {
                p.parse_nested_block(|q| self.sum(q, depth + 1))
            }
            Token::Function(name) if name.eq_ignore_ascii_case("calc") => {
                p.parse_nested_block(|q| self.sum(q, depth + 1))
            }
            Token::Function(name) if name.eq_ignore_ascii_case("var") => {
                p.parse_nested_block(|q| {
                    let key = q.expect_ident_cloned()?;
                    if !custom_name(&key) {
                        return Err(ParseError::unexpected_token());
                    }
                    if let Some(ops) = self.style.variables.get(key.as_ref()) {
                        self.steps.extend_from_slice(ops);
                    }
                    if let Some(raw) = self.style.tokens.get(key.as_ref()) {
                        let value = self.constant(raw)?;
                        self.steps.push(Literal(value));
                        if self.style.variables.contains_key(key.as_ref()) {
                            self.steps.push(Fallback);
                        }
                        if !q.is_exhausted() {
                            q.expect_comma()?;
                            while q.next().is_ok() {}
                        }
                    } else if !q.is_exhausted() {
                        q.expect_comma()?;
                        self.term(q, depth + 1)?;
                        if self.style.variables.contains_key(key.as_ref()) {
                            self.steps.push(Fallback);
                        }
                    } else if !self.style.variables.contains_key(key.as_ref()) {
                        self.steps.push(Literal(CssScalar::Missing));
                    }
                    Ok(())
                })
            }
            Token::Function(name)
                if ["min", "max", "clamp"]
                    .iter()
                    .any(|a| name.eq_ignore_ascii_case(a)) =>
            {
                let name = name.to_ascii_lowercase();
                p.parse_nested_block(|q| {
                    let mut count = 0;
                    q.parse_comma_separated(|arg| {
                        self.sum(arg, depth + 1)?;
                        if count > 0 && name != "clamp" {
                            self.steps.push(if name == "min" { Min } else { Max });
                        }
                        count += 1;
                        Ok(())
                    })?;
                    if name == "clamp" {
                        if count != 3 {
                            return Err(ParseError::unexpected_token());
                        }
                        self.steps.extend([Min, Max]);
                    }
                    Ok(())
                })
            }
            Token::Dimension { .. } | Token::Percentage { .. } | Token::Number { .. } => {
                let value = self.constant(p.slice_from(start).trim())?;
                self.steps.push(Literal(value));
                Ok(())
            }
            _ => Err(ParseError::unexpected_token()),
        }
    }

    fn constant(&self, raw: &str) -> Parsed<CssScalar> {
        let value = values::resolve(raw, &self.style.tokens, self.font)
            .ok_or_else(ParseError::unexpected_token)?;
        match CssScalar::parse(&value) {
            CssScalar::Missing | CssScalar::Invalid => Err(ParseError::unexpected_token()),
            value => Ok(value),
        }
    }
}

impl Style {
    pub(super) fn inherit_variables(&mut self, parent: &Self) {
        self.variables.clone_from(&parent.variables);
        for op in self.variables.values_mut().flatten() {
            if let Read(depth, _) = op {
                *depth += 1;
            }
        }
    }

    fn expression(
        &self,
        d: &Declaration,
        font: Option<values::FontUnits>,
    ) -> Result<Program, Error> {
        let mut p = Parser::new(&d.source);
        let mut expr = Expression {
            style: self,
            font,
            steps: Vec::new(),
        };
        if expr.term(&mut p, 0).is_err() || !p.is_exhausted() || expr.steps.len() > 256 {
            return Err((
                d.byte,
                format!("Expected a scalar CSS variable expression for {}", d.name),
            ));
        }
        Ok(expr.steps)
    }

    pub(super) fn bind_variables(
        &mut self,
        node: &UiNode,
        declarations: &[&Declaration],
        registrations: &Registrations,
    ) -> Result<(), Error> {
        let mut bindings = node
            .attributes
            .iter()
            .filter(|a| a.name == "$custom")
            .peekable();
        if self.variables.is_empty() && bindings.peek().is_none() {
            return Ok(());
        }
        let local: BTreeMap<_, _> = declarations
            .iter()
            .copied()
            .filter(|d| d.name.starts_with("--"))
            .map(|d| (d.name.as_str(), d))
            .collect();
        for (&key, d) in &local {
            if !matches!(
                d.source.trim().to_ascii_lowercase().as_str(),
                "inherit" | "unset"
            ) {
                self.variables.remove(key);
            }
        }
        for a in bindings {
            let key = a.value.as_str();
            if local.get(key).is_some_and(|d| d.important) {
                continue;
            }
            let index = a
                .spelling
                .parse()
                .map_err(|_| (node.byte, "Invalid CSS binding slot".to_owned()))?;
            let ops = self.variables.entry(key.to_owned()).or_default();
            ops.insert(0, Read(0, index));
            if ops.len() > 1 {
                ops.push(Fallback);
            }
        }
        if let Some(key) = self
            .variables
            .keys()
            .find(|name| registrations.contains_key(name.as_str()))
        {
            return Err((
                node.byte,
                format!("Cannot bind registered custom property {key}"),
            ));
        }
        // Resolve aliases in dependency order, in the declaring element's
        // environment. A later child override cannot rebind an inherited alias.
        let mut remaining = BTreeMap::new();
        for d in local.values() {
            let mut names = Vec::new();
            if values::token_reads(&d.source, &mut names) && !names.is_empty() {
                remaining.insert(d.name.as_str(), (*d, names));
            }
        }
        while !remaining.is_empty() {
            let Some(key) = remaining.iter().find_map(|(&key, (_, refs))| {
                refs.iter()
                    .all(|name| !remaining.contains_key(name.as_str()))
                    .then_some(key)
            }) else {
                if remaining
                    .values()
                    .any(|(_, refs)| refs.iter().any(|k| self.variables.contains_key(k)))
                {
                    return Err((node.byte, "Cyclic bound CSS variables".into()));
                }
                break;
            };
            let (d, refs) = remaining.remove(key).unwrap();
            if refs.iter().any(|k| self.variables.contains_key(k)) {
                let code = self.expression(d, None)?;
                let ops = self.variables.entry(d.name.clone()).or_default();
                let empty = ops.is_empty();
                ops.extend(code);
                if !empty {
                    ops.push(Fallback);
                }
                if ops.len() > 256 {
                    return Err((d.byte, "Too many CSS variable operations".into()));
                }
            }
        }
        Ok(())
    }

    pub(super) fn bind_measure(
        &mut self,
        d: &Declaration,
        active: &[&str],
        font: values::FontUnits,
    ) -> Result<bool, Error> {
        if self.variables.is_empty() {
            return Ok(false);
        }
        let mut refs = Vec::new();
        let uses = values::token_reads(&d.source, &mut refs)
            && refs.iter().any(|k| self.variables.contains_key(k));
        if !uses && self.measures.is_empty() {
            return Ok(false);
        }
        let fields = if active.is_empty() {
            self.box_fields(&d.name)
        } else {
            active.to_vec()
        };
        self.measures
            .retain(|(name, _)| !fields.contains(&name.as_str()));
        if !uses {
            return Ok(false);
        }
        let code = self.expression(d, Some(font))?;
        for name in fields {
            if !ruvue_view::binary::scalar::CSS_MEASURES.contains(&name) {
                return Err((d.byte, format!("Unsupported bound CSS measure {}", d.name)));
            }
            self.measures.push((name.into(), code.clone()));
        }
        Ok(true)
    }
}
