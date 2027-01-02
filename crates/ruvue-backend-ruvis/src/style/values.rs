//! Resolve CSS tokens at compile time. Only verified numerical coefficients
//! are emitted for viewport-dependent layout.
use super::*;
use cssparser::{ParseError, Parser, Token};
type Parsed<T> = Result<T, ParseError<()>>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub(super) struct Length {
    pub px: f32,
    pub percent: f32,
    pub vw: f32,
    pub vh: f32,
}
impl Length {
    pub fn times(self, s: f32) -> Self {
        Self {
            px: self.px * s,
            percent: self.percent * s,
            vw: self.vw * s,
            vh: self.vh * s,
        }
    }
    pub fn plus(self, b: Self) -> Self {
        Self {
            px: self.px + b.px,
            percent: self.percent + b.percent,
            vw: self.vw + b.vw,
            vh: self.vh + b.vh,
        }
    }
    pub fn definite(self, basis: Option<Self>) -> Option<Self> {
        if self.percent == 0. {
            return Some(self);
        }
        let mut value = self.plus(basis?.times(self.percent));
        value.percent = 0.;
        Some(value)
    }
    pub fn emit(self) -> String {
        format!(
            "({:?}f32+_vp[0]*{:?}f32+_vp[1]*{:?}f32)",
            self.px, self.vw, self.vh
        )
    }
}

#[derive(Clone, Copy)]
enum Term {
    Number(f32),
    Time(f32),
    Angle(f32),
    Length(Length),
}
impl Term {
    fn scale(self, f: f32) -> Self {
        match self {
            Self::Number(n) => Self::Number(n * f),
            Self::Time(n) => Self::Time(n * f),
            Self::Angle(n) => Self::Angle(n * f),
            Self::Length(l) => Self::Length(l.times(f)),
        }
    }
    fn sum(self, r: Self) -> Option<Self> {
        match (self, r) {
            (Self::Number(a), Self::Number(b)) => Some(Self::Number(a + b)),
            (Self::Time(a), Self::Time(b)) => Some(Self::Time(a + b)),
            (Self::Angle(a), Self::Angle(b)) => Some(Self::Angle(a + b)),
            (Self::Length(a), Self::Length(b)) => Some(Self::Length(a.plus(b))),
            _ => None,
        }
    }
}
pub const STATIC_MATH_FUNCTIONS: &[&str] = &[
    "calc", "min", "max", "clamp", "abs", "sign", "sqrt", "pow", "hypot", "exp", "log", "sin",
    "cos", "tan", "asin", "acos", "atan", "atan2", "mod", "rem",
];

// Only fold dimensions whose scale is known. Percentages can have a
// negative basis and viewport terms must survive until layout.
fn math(name: &str, args: &[Term]) -> Parsed<Term> {
    use Term::*;
    let invalid = ParseError::unexpected_token;
    let first = args.first().ok_or_else(invalid)?;
    let values = args
        .iter()
        .map(|arg| {
            let value = match *arg {
                Number(n) | Angle(n) | Time(n) => n,
                Length(l) if l.percent == 0. && l.vw == 0. && l.vh == 0. => l.px,
                _ => return Err(invalid()),
            };
            if !value.is_finite() || std::mem::discriminant(arg) != std::mem::discriminant(first) {
                return Err(invalid());
            }
            Ok(value)
        })
        .collect::<Parsed<Vec<_>>>()?;
    let make = match first {
        Number(_) => Number(1.),
        Angle(_) => Angle(1.),
        Time(_) => Time(1.),
        Length(_) => Length(super::values::Length {
            px: 1.,
            ..Default::default()
        }),
    };
    let numbers = matches!(args[0], Number(_));
    let (make, value) = match (name, values.as_slice()) {
        ("abs", &[x]) => (make, x.abs()),
        ("sign", &[x]) => (Number(1.), if x == 0. { x } else { x.signum() }),
        ("hypot", xs) => (make, xs.iter().copied().fold(0f32, f32::hypot)),
        ("rem", &[x, y]) => (make, x % y),
        ("mod", &[x, y]) => {
            let r = x % y;
            (
                make,
                if r == 0. {
                    0f32.copysign(y)
                } else if r.is_sign_negative() != y.is_sign_negative() {
                    r + y
                } else {
                    r
                },
            )
        }
        ("atan2", &[y, x]) => (Angle(1.), y.atan2(x).to_degrees()),
        ("asin" | "acos" | "atan", &[x]) if numbers => (
            Angle(1.),
            match name {
                "asin" => x.asin(),
                "acos" => x.acos(),
                _ => x.atan(),
            }
            .to_degrees(),
        ),
        ("sin" | "cos" | "tan", &[x]) if numbers || matches!(args[0], Angle(_)) => {
            if !numbers {
                match (name, x.abs() % 180.) {
                    ("tan", 90.) => return Err(invalid()),
                    ("cos", 90.) | ("sin" | "tan", 0.) => return Ok(Number(0.)),
                    _ => {}
                }
            }
            let r = if numbers {
                x as f64
            } else {
                ((x % 360.) as f64).to_radians()
            };
            (
                Number(1.),
                match name {
                    "sin" => r.sin(),
                    "cos" => r.cos(),
                    _ => r.tan(),
                } as f32,
            )
        }
        ("sqrt", &[x]) if numbers => (make, x.sqrt()),
        ("pow", &[x, y]) if numbers => (make, x.powf(y)),
        ("exp", &[x]) if numbers => (make, x.exp()),
        ("log", &[x]) if numbers => (make, x.ln()),
        ("log", &[x, y]) if numbers => (make, x.log(y)),
        _ => return Err(invalid()),
    };
    value
        .is_finite()
        .then(|| make.scale(value))
        .ok_or_else(invalid)
}

fn term(p: &mut Parser, depth: u8) -> Parsed<Term> {
    use Term::*;
    if depth > 32 {
        return Err(ParseError::unexpected_token());
    }
    let mut l = super::values::Length::default();
    match p.next()? {
        Token::Ident(n) if depth > 0 && n.eq_ignore_ascii_case("pi") => {
            return Ok(Number(std::f32::consts::PI));
        }
        Token::Ident(n) if depth > 0 && n.eq_ignore_ascii_case("e") => {
            return Ok(Number(std::f32::consts::E));
        }
        Token::Number { value, .. } => return Ok(Number(*value)),
        Token::Percentage { unit_value, .. } => l.percent = *unit_value,
        Token::Dimension { value, unit, .. } => match &**unit {
            "ms" => return Ok(Time(*value)),
            "s" => return Ok(Time(*value * 1000.)),
            "deg" => return Ok(Angle(*value)),
            "turn" => return Ok(Angle(*value * 360.)),
            "grad" => return Ok(Angle(*value * 0.9)),
            "rad" => return Ok(Angle(value.to_degrees())),
            "px" => l.px = *value,
            "vw" => l.vw = *value / 100.,
            "vh" => l.vh = *value / 100.,
            _ => return Err(ParseError::unexpected_token()),
        },
        Token::Function(n)
            if ["min", "max", "clamp"]
                .iter()
                .any(|k| n.eq_ignore_ascii_case(k)) =>
        {
            let kind = n.to_ascii_lowercase();
            return p.parse_nested_block(|q| {
                let args = q.parse_comma_separated(|arg| sum(arg, depth + 1))?;
                let invalid = ParseError::unexpected_token;
                let choose = |a: Term, b: Term, min: bool| {
                    let (x, y) = match (a, b) {
                        (Number(x), Number(y)) | (Time(x), Time(y)) | (Angle(x), Angle(y)) => {
                            (x, y)
                        }
                        (Length(x), Length(y))
                            if x.vw == y.vw && x.vh == y.vh && x.percent == y.percent =>
                        {
                            (x.px, y.px)
                        }
                        _ => return Err(invalid()),
                    };
                    if !x.is_finite() || !y.is_finite() {
                        return Err(invalid());
                    }
                    Ok(if (x < y) == min { a } else { b })
                };
                if kind == "clamp" {
                    let [lo, val, hi] = args.as_slice() else {
                        return Err(invalid());
                    };
                    choose(*lo, choose(*val, *hi, true)?, false)
                } else {
                    let mut args = args.into_iter();
                    let first = args.next().ok_or_else(invalid)?;
                    args.try_fold(first, |a, b| choose(a, b, kind == "min"))
                }
            });
        }
        Token::ParenthesisBlock => return p.parse_nested_block(|q| sum(q, depth + 1)),
        Token::Function(n) if n.eq_ignore_ascii_case("calc") => {
            return p.parse_nested_block(|q| sum(q, depth + 1));
        }
        Token::Function(n) if STATIC_MATH_FUNCTIONS.contains(&n.to_ascii_lowercase().as_str()) => {
            let name = n.to_ascii_lowercase();
            return p.parse_nested_block(|q| {
                let args = q.parse_comma_separated(|arg| sum(arg, depth + 1))?;
                math(&name, &args)
            });
        }
        _ => return Err(ParseError::unexpected_token()),
    }
    Ok(Length(l))
}
fn product(p: &mut Parser, depth: u8) -> Parsed<Term> {
    let mut a = term(p, depth)?;
    loop {
        let mul = p.try_parse(|q| q.expect_delim('*')).is_ok();
        if !mul && p.try_parse(|q| q.expect_delim('/')).is_err() {
            break;
        }
        a = match (a, term(p, depth)?, mul) {
            (a, Term::Number(b), true) => a.scale(b),
            (Term::Number(b), a, true) => a.scale(b),
            (a, Term::Number(b), false) if b != 0. => a.scale(1. / b),
            _ => return Err(ParseError::unexpected_token()),
        };
    }
    Ok(a)
}
fn sum(p: &mut Parser, depth: u8) -> Parsed<Term> {
    let mut value = product(p, depth)?;
    while !p.is_exhausted() {
        let sign = match p.next()? {
            Token::Delim('+') => 1.,
            Token::Delim('-') => -1.,
            _ => return Err(ParseError::unexpected_token()),
        };
        value = value
            .sum(product(p, depth)?.scale(sign))
            .ok_or_else(ParseError::unexpected_token)?;
    }
    Ok(value)
}
pub(super) fn length_percentage(p: &mut Parser) -> Parsed<[f32; 2]> {
    match term(p, 0)? {
        Term::Length(l) if l.vw == 0. && l.vh == 0. => Ok([l.px, l.percent]),
        Term::Number(0.) => Ok([0.; 2]),
        _ => Err(ParseError::unexpected_token()),
    }
}

fn numeric(s: &str) -> Option<Term> {
    let mut p = Parser::new(s);
    let result = term(&mut p, 0).ok()?;
    p.expect_exhausted().ok()?;
    match result {
        Term::Number(n) | Term::Time(n) | Term::Angle(n) if n.is_finite() => Some(result),
        Term::Length(l) if [l.px, l.percent, l.vw, l.vh].iter().all(|v| v.is_finite()) => {
            Some(result)
        }
        _ => None,
    }
}
pub(super) fn incompatible_length(s: &str) -> bool {
    matches!(numeric(s), Some(Term::Angle(_) | Term::Time(_)))
        || matches!(numeric(s), Some(Term::Number(n)) if n != 0.)
}

pub fn measure(s: &str) -> Option<Length> {
    match numeric(s)? {
        Term::Length(l) => Some(l),
        Term::Number(0.) => Some(Length::default()),
        _ => None,
    }
}

// Keep differing affine terms separate until the containing block and
// viewport are known. Nested comparisons that already folded are ordinary lengths.
pub(super) fn comparison(s: &str) -> Option<(u8, Vec<Length>)> {
    let mut p = Parser::new(s);
    let op = match p.expect_function().ok()?.to_ascii_lowercase().as_str() {
        "min" => 0,
        "max" => 1,
        "clamp" => 2,
        _ => return None,
    };
    let args = p
        .parse_nested_block(|q| {
            q.parse_comma_separated(|arg| {
                let Term::Length(l) = sum(arg, 1)? else {
                    return Err(ParseError::unexpected_token());
                };
                Ok(l)
            })
        })
        .ok()?;
    p.expect_exhausted().ok()?;
    if !(1..=64).contains(&args.len())
        || op == 2 && args.len() != 3
        || args
            .iter()
            .any(|l| [l.px, l.percent, l.vw, l.vh].iter().any(|n| !n.is_finite()))
    {
        return None;
    }
    Some((op, args))
}

pub(super) fn comparison_formula(op: u8, args: &[Length]) -> String {
    let mut parts = args.iter().copied().map(Length::emit);
    let first = parts.next().unwrap();
    let formula = if op == 2 {
        let mid = parts.next().unwrap();
        let hi = parts.next().unwrap();
        format!("{first}.max({mid}.min({hi}))")
    } else {
        let method = if op == 0 { "min" } else { "max" };
        parts.fold(first, |prev, next| format!("{prev}.{method}({next})"))
    };
    format!("length({formula}.max(0.))")
}

// Preserve each token's original spelling except the functions and dimensions
// that Ruvue can evaluate before the native scene exists.
#[derive(Clone, Copy)]
pub(super) struct FontUnits {
    pub rem: f32,
    pub em: f32,
    pub font_percentage: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum ResolutionError {
    MissingVariable,
    InvalidExpression,
}

fn expand(
    p: &mut Parser,
    tokens: &BTreeMap<String, String>,
    stack: &mut Vec<String>,
    units: Option<FontUnits>,
    depth: u8,
    reason: &mut ResolutionError,
) -> Parsed<String> {
    if depth > 32 {
        return Err(ParseError::unexpected_token());
    }
    let mut out = String::new();
    loop {
        let start = p.position();
        let Ok(token) = p.next_including_whitespace_and_comments() else {
            break;
        };
        match token {
            Token::SquareBracketBlock => {
                p.parse_nested_block(|q| {
                    while q.next().is_ok() {}
                    Ok(())
                })?;
                out.push_str(p.slice_from(start));
            }
            Token::Comment(_) => out.push(' '),
            Token::Dimension { value, unit, .. }
                if units.is_some()
                    && (unit.eq_ignore_ascii_case("rem") || unit.eq_ignore_ascii_case("em")) =>
            {
                let font = units.unwrap();
                let basis = if unit.eq_ignore_ascii_case("em") {
                    font.em
                } else {
                    font.rem
                };
                out.push_str(&format!("{}px", value * basis))
            }
            Token::Dimension { value, unit, .. } if units.is_some() => {
                let (factor, suffix) = match unit.to_ascii_lowercase().as_str() {
                    "px" => (1., "px"),
                    "ms" => (1., "ms"),
                    "s" => (1., "s"),
                    "in" => (96., "px"),
                    "cm" => (96. / 2.54, "px"),
                    "mm" => (96. / 25.4, "px"),
                    "q" => (96. / 101.6, "px"),
                    "pc" => (16., "px"),
                    "pt" => (96. / 72., "px"),
                    "turn" => (360., "deg"),
                    "grad" => (0.9, "deg"),
                    "rad" => (180. / std::f32::consts::PI, "deg"),
                    "deg" => (1., "deg"),
                    _ => {
                        out.push_str(p.slice_from(start));
                        continue;
                    }
                };
                let n = value * factor;
                if !n.is_finite() {
                    return Err(ParseError::unexpected_token());
                }
                out.push_str(&format!("{n}{suffix}"));
            }
            Token::Percentage { unit_value, .. } if units.is_some_and(|f| f.font_percentage) => {
                out.push_str(&format!("{}px", unit_value * units.unwrap().em))
            }
            Token::Function(name) if name.eq_ignore_ascii_case("var") => {
                let value = p.parse_nested_block(|q| {
                    let key = q.expect_ident_cloned()?.to_string();
                    if !key.starts_with("--") || stack.contains(&key) {
                        return Err(ParseError::unexpected_token());
                    }
                    if let Some(raw) = tokens.get(&key) {
                        if !q.is_exhausted() {
                            q.expect_comma()?;
                            while q.next().is_ok() {}
                        }
                        stack.push(key);
                        let r = expand(
                            &mut Parser::new(raw),
                            tokens,
                            stack,
                            units,
                            depth + 1,
                            reason,
                        );
                        stack.pop();
                        r
                    } else {
                        if q.is_exhausted() {
                            *reason = ResolutionError::MissingVariable;
                            return Err(ParseError::unexpected_token());
                        }
                        q.expect_comma()?;
                        expand(q, tokens, stack, units, depth + 1, reason)
                    }
                })?;
                out.push_str(value.trim());
            }
            // Preserve the type of the depth argument before folding e.g. calc(0%) to 0px.
            Token::Function(n) if units.is_some() && n.eq_ignore_ascii_case("translate3d") => {
                let args =
                    p.parse_nested_block(|q| expand(q, tokens, stack, None, depth + 1, reason))?;
                if super::branches(&args, ',')
                    .nth(2)
                    .is_some_and(|z| z.contains('%'))
                {
                    return Err(ParseError::unexpected_token());
                }
                let resolved = expand(
                    &mut Parser::new(&args),
                    tokens,
                    stack,
                    units,
                    depth + 1,
                    reason,
                )?;
                out.push_str("translate3d(");
                out.push_str(&resolved);
                out.push(')');
            }
            Token::Function(_) | Token::ParenthesisBlock => {
                let name = match token {
                    Token::Function(n) => n.to_string(),
                    _ => String::new(),
                };
                let inner =
                    p.parse_nested_block(|q| expand(q, tokens, stack, units, depth + 1, reason))?;
                let raw = format!("{name}({inner})");
                let lower = name.to_ascii_lowercase();
                if units.is_some() && STATIC_MATH_FUNCTIONS.contains(&lower.as_str()) {
                    let parsed = numeric(&raw);
                    if parsed.is_none() && comparison(&raw).is_some() {
                        out.push_str(&raw);
                    } else {
                        match parsed.ok_or_else(ParseError::unexpected_token)? {
                            Term::Number(n) => out.push_str(&n.to_string()),
                            Term::Time(n) => out.push_str(&format!("{n}ms")),
                            Term::Angle(n) => out.push_str(&format!("{n}deg")),
                            Term::Length(l) if l.percent == 0. && l.vw == 0. && l.vh == 0. => {
                                out.push_str(&format!("{}px", l.px))
                            }
                            Term::Length(l) if l.px == 0. && l.vw == 0. && l.vh == 0. => {
                                out.push_str(&format!("{}%", l.percent * 100.))
                            }
                            _ => out.push_str(&raw),
                        }
                    }
                } else if units.is_some() && matches!(name.as_str(), "rgb" | "rgba") {
                    let (rgb, a) = color(&raw).ok_or_else(ParseError::unexpected_token)?;
                    out.push_str(&format!("#{rgb:06x}{a:02x}"))
                } else {
                    out.push_str(&raw)
                }
            }
            _ if token.is_parse_error() => return Err(ParseError::unexpected_token()),
            _ => out.push_str(p.slice_from(start)),
        }
        if out.len() > 65536 {
            return Err(ParseError::unexpected_token());
        }
    }
    Ok(out)
}
fn edges(p: &mut Parser<'_>, names: &mut Vec<String>, depth: usize) -> Parsed<()> {
    if depth > 64 {
        return Err(ParseError::unexpected_token());
    }
    while let Ok(t) = p.next() {
        if matches!(
            t,
            Token::Function(_) | Token::ParenthesisBlock | Token::SquareBracketBlock
        ) {
            let var = matches!(t,Token::Function(k) if k.eq_ignore_ascii_case("var"));
            p.parse_nested_block(|q| {
                if var {
                    names.push(q.expect_ident_cloned()?.to_string());
                }
                edges(q, names, depth + 1)
            })?;
        }
    }
    Ok(())
}

pub(crate) fn token_reads(value: &str, names: &mut Vec<String>) -> bool {
    !value.contains('(') || edges(&mut Parser::new(value), names, 0).is_ok()
}

// References in an unused fallback also participate in CSS cycle detection.
// Resolve dependencies first so a dependent can fall back from an invalid token.
fn percentage_math(p: &mut Parser<'_>, depth: u8) -> Parsed<()> {
    if depth > 64 {
        return Err(ParseError::unexpected_token());
    }
    while !p.is_exhausted() {
        match p.next()? {
            Token::Dimension { .. } => return Err(ParseError::unexpected_token()),
            Token::Function(_) | Token::ParenthesisBlock => {
                p.parse_nested_block(|q| percentage_math(q, depth + 1))?
            }
            _ => {}
        }
    }
    Ok(())
}

pub(super) fn compute_tokens(
    tokens: &mut BTreeMap<String, String>,
    locals: &[&str],
    registrations: &Registrations<'_>,
    defaults: &BTreeMap<&str, &String>,
) {
    use std::collections::BTreeSet;
    fn visit(
        name: &str,
        tokens: &mut BTreeMap<String, String>,
        pending: &mut BTreeSet<&str>,
        stack: &mut Vec<String>,
        registrations: &Registrations<'_>,
        defaults: &BTreeMap<&str, &String>,
    ) {
        if let Some(start) = stack.iter().position(|k| k == name) {
            for key in &stack[start..] {
                tokens.remove(key);
            }
            return;
        }
        if !pending.remove(name) {
            return;
        }
        if let Some(value) = tokens.get(name).filter(|v| v.contains('(')) {
            let mut refs = Vec::new();
            if stack.len() >= 64 || edges(&mut Parser::new(value), &mut refs, 0).is_err() {
                tokens.remove(name);
            } else {
                stack.push(name.to_string());
                for key in refs {
                    visit(&key, tokens, pending, stack, registrations, defaults)
                }
                stack.pop();
                if let Some(value) = tokens.get(name).and_then(|raw| resolve(raw, tokens, None)) {
                    tokens.insert(name.into(), value);
                } else {
                    tokens.remove(name);
                }
            }
        }
        if let Some(reg) = registrations.get(name) {
            let computed = tokens
                .get(name)
                .and_then(|raw| {
                    reg.compute(raw)
                        .or_else(|| match (reg.syntax.as_str(), numeric(raw)?) {
                            ("<number>", Term::Number(n)) => Some(n.to_string()),
                            ("<angle>", Term::Angle(n)) => Some(format!("{n}deg")),
                            ("<percentage>", Term::Length(l))
                                if raw.contains('%')
                                    && percentage_math(&mut Parser::new(raw), 0).is_ok()
                                    && l.px == 0.
                                    && l.vw == 0.
                                    && l.vh == 0. =>
                            {
                                Some(format!("{}%", l.percent * 100.))
                            }
                            _ => None,
                        })
                })
                .unwrap_or_else(|| defaults[name].clone());
            tokens.insert(name.to_owned(), computed);
        }
    }
    let mut pending = locals.iter().copied().collect();
    for key in locals {
        visit(
            key,
            tokens,
            &mut pending,
            &mut Vec::new(),
            registrations,
            defaults,
        )
    }
}

pub fn resolve(
    raw: &str,
    tokens: &BTreeMap<String, String>,
    units: Option<FontUnits>,
) -> Option<String> {
    resolve_checked(raw, tokens, units).ok()
}

pub(super) fn resolve_checked(
    raw: &str,
    tokens: &BTreeMap<String, String>,
    units: Option<FontUnits>,
) -> Result<String, ResolutionError> {
    let mut reason = ResolutionError::InvalidExpression;
    expand(
        &mut Parser::new(raw),
        tokens,
        &mut vec![],
        units,
        0,
        &mut reason,
    )
    .map_err(|_| reason)
}

#[test]
fn distinguish_missing_tokens_from_invalid_math_and_unused_fallbacks() {
    let tokens = BTreeMap::from([("--ok".into(), "8px".into())]);
    let eval = |raw| {
        resolve_checked(
            raw,
            &tokens,
            Some(FontUnits {
                rem: 16.,
                em: 16.,
                font_percentage: false,
            }),
        )
    };
    assert_eq!(eval("var(--ok,var(--missing))").as_deref(), Ok("8px"));
    assert_eq!(eval("var(--missing,var(--ok))").as_deref(), Ok("8px"));
    assert_eq!(eval("var(--missing,)").as_deref(), Ok(""));
    assert_eq!(
        eval("calc(2px + var(--absent))"),
        Err(ResolutionError::MissingVariable)
    );
    assert_eq!(
        eval("calc(var(--ok) + 1)"),
        Err(ResolutionError::InvalidExpression)
    );
    assert_eq!(eval("var(name)"), Err(ResolutionError::InvalidExpression));
}

#[test]
fn substituted_motion_preserves_dimensions_and_rejects_incompatible_sums() {
    let tokens = BTreeMap::from([
        ("--delay".into(), "0.25s".into()),
        ("--turn".into(), "0.5turn".into()),
    ]);
    let units = Some(FontUnits {
        rem: 16.,
        em: 16.,
        font_percentage: false,
    });
    let eval = |value| resolve(value, &tokens, units);
    assert_eq!(
        eval("opacity clamp(50ms, calc(var(--delay) / 2), 2s) ease").as_deref(),
        Some("opacity 125ms ease")
    );
    assert_eq!(
        eval("rotate(calc(var(--turn) - 45deg))").as_deref(),
        Some("rotate(135deg)")
    );
    assert!(eval("calc(1ms + 2deg)").is_none());
    assert!(eval("min(20px,1s)").is_none());
}

#[test]
fn fold_dimensioned_math_after_variable_resolution() {
    let tokens = BTreeMap::from([("--step".into(), "2em".into())]);
    let eval = |raw| {
        resolve(
            raw,
            &tokens,
            Some(FontUnits {
                rem: 16.,
                em: 12.,
                font_percentage: false,
            }),
        )
    };
    for (raw, expected) in [
        ("hypot(var(--step), 10px)", "26px"),
        ("abs(-2s)", "2000ms"),
        ("mod(-7px, 3px)", "2px"),
        ("rem(-7px, 3px)", "-1px"),
        ("mod(7deg,-3deg)", "-2deg"),
        ("sign(-45deg)", "-1"),
        ("atan2(1px,1px)", "45deg"),
        ("acos(0)", "90deg"),
        ("asin(1)", "90deg"),
        ("atan(1)", "45deg"),
        ("calc(SIN(pi / 2) * 8px + cos(0deg) * 2px)", "10px"),
        ("tan(45deg)", "1"),
        ("pow(2,3)", "8"),
        ("exp(0)", "1"),
        ("sqrt(16)", "4"),
        ("log(8,2)", "3"),
        ("log(1)", "0"),
    ] {
        assert_eq!(eval(raw).as_deref(), Some(expected), "{raw}");
    }
    let logarithm = eval("log(e)").unwrap().parse::<f32>().unwrap();
    assert!((logarithm - 1.).abs() <= f32::EPSILON);
    for raw in [
        "abs(1vw - 2px)",
        "sign(20%)",
        "mod(2s,1px)",
        "sqrt(-1)",
        "asin(2)",
        "pow(1px,2)",
        "log(10,1)",
        "rem(4,0)",
        "sin(1ms)",
        "tan(90deg)",
        "hypot()",
        "atan2(3deg,1)",
    ] {
        assert!(eval(raw).is_none(), "{raw}");
    }
}
