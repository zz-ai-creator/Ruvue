//! Parser and dependency resolver for the native UI expression subset.
use super::{Error, Result, modules::Module, reactive::scalar};
use std::collections::BTreeMap;

/// Compare the input decimal with the exact integer represented by the target.
/// Going through f64 first would already lose information for large integers.
pub fn number(src: &str, ty: &str, at: usize) -> Result<String> {
    let err = |msg: &str| Error::new(at, format!("{msg} ({src} → {ty})"));
    if src.starts_with('+') {
        return Err(err("Unary plus is unsupported"));
    }
    if ty == "int" {
        return src
            .parse::<i32>()
            .map(|x| x.to_string())
            .map_err(|_| err("Expected a signed 32-bit integer without a fraction or overflow"));
    }
    let value = src.parse::<f32>().map_err(|_| err("Invalid number"))?;
    if !value.is_finite() {
        return Err(err("Floating-point overflow or non-finite value"));
    }
    let (mantissa, exp) = src
        .trim_start_matches('-')
        .split_once(['e', 'E'])
        .unwrap_or((src, "0"));
    let exp = exp
        .parse::<i32>()
        .map_err(|_| err("Exponent out of range"))?;
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = format!("{whole}{fraction}");
    let digits = digits.trim_start_matches('0');
    if digits.is_empty() {
        return Ok("0".into());
    }
    if value == 0.0 {
        return Err(err("Floating-point underflow"));
    }
    let significant = digits.trim_end_matches('0');
    let scale = i64::from(exp) - fraction.len() as i64 + (digits.len() - significant.len()) as i64;
    if scale >= 0 {
        let exact = format!("{:.0}", value.abs());
        if exact.len() as i64 != significant.len() as i64 + scale
            || exact.trim_end_matches('0') != significant
        {
            return Err(err(
                "Converting this integer to float would lose precision. Use int within its range or a string",
            ));
        }
        return Ok(format!("{value:.0}"));
    }
    if value.fract() == 0.0 {
        return Err(err(
            "Insufficient float precision to preserve the fractional part",
        ));
    }
    Ok(value.to_string())
}

#[derive(Debug)]
pub struct Expr {
    at: usize,
    kind: Kind,
}
#[derive(Debug)]
enum Kind {
    Value(String, String),
    Number(String),
    Ref(String),
    Arg(String),
    Call(String, Vec<Expr>),
    Unary(char, Box<Expr>),
    Binary(&'static str, Box<Expr>, Box<Expr>),
    Choice(Box<Expr>, Box<Expr>, Box<Expr>),
}
struct Parser<'a> {
    rest: &'a str,
    end: usize,
    nodes: usize,
}
const OPS: [(&str, u8); 14] = [
    ("||", 1),
    ("&&", 2),
    ("===", 3),
    ("!==", 3),
    ("<=", 4),
    (">=", 4),
    ("<", 4),
    (">", 4),
    ("+", 5),
    ("-", 5),
    ("*", 6),
    ("/", 6),
    ("==", 3),
    ("!=", 3),
];
impl Parser<'_> {
    fn pos(&mut self) -> usize {
        self.rest = self.rest.trim_start();
        self.end - self.rest.len()
    }
    fn eat(&mut self, t: &str) -> bool {
        self.pos();
        if let Some(rest) = self.rest.strip_prefix(t) {
            self.rest = rest;
            true
        } else {
            false
        }
    }
    fn parse(&mut self, min: u8, depth: usize) -> Result<Expr> {
        let at = self.pos();
        self.nodes += 1;
        if self.rest.starts_with("--") || self.rest.starts_with("++") {
            return Err(Error::new(
                at,
                "Increment and decrement have side effects and cannot appear in bindings",
            ));
        }
        if depth > 48 || self.nodes > 192 {
            return Err(Error::new(
                at,
                "Expression exceeds the depth or length limit",
            ));
        }
        let mut left = if self.eat("(") {
            let x = self.parse(0, depth + 1)?;
            if !self.eat(")") {
                return Err(Error::new(at, "Missing closing parenthesis"));
            }
            x
        } else if self.rest.starts_with(['!', '-']) {
            let op = self.rest.as_bytes()[0] as char;
            self.rest = &self.rest[1..];
            let x = self.parse(7, depth + 1)?;
            match (op, x.kind) {
                ('-', Kind::Number(s)) if !s.starts_with('-') => Expr {
                    at,
                    kind: Kind::Number(format!("-{s}")),
                },
                (_, kind) => Expr {
                    at,
                    kind: Kind::Unary(op, Box::new(Expr { at: x.at, kind })),
                },
            }
        } else {
            self.atom(at, depth)?
        };
        loop {
            let at = self.pos();
            if min == 0 && self.eat("?") {
                let a = self.parse(0, depth + 1)?;
                if !self.eat(":") {
                    return Err(Error::new(
                        at,
                        "Missing the second branch of the conditional expression",
                    ));
                }
                let b = self.parse(0, depth + 1)?;
                left = Expr {
                    at,
                    kind: Kind::Choice(Box::new(left), Box::new(a), Box::new(b)),
                };
                continue;
            }
            if self.rest.starts_with("--") || self.rest.starts_with("++") {
                return Err(Error::new(
                    at,
                    "Increment and decrement have side effects and cannot appear in bindings",
                ));
            }
            let Some(&(op, priority)) = OPS.iter().find(|(op, _)| self.rest.starts_with(op)) else {
                break;
            };
            if priority < min {
                break;
            }
            if matches!(op, "==" | "!=") {
                return Err(Error::new(at, "Use === or !=="));
            }
            self.rest = &self.rest[op.len()..];
            let right = self.parse(priority + 1, depth + 1)?;
            left = Expr {
                at,
                kind: Kind::Binary(op, Box::new(left), Box::new(right)),
            };
        }
        Ok(left)
    }
    fn atom(&mut self, at: usize, depth: usize) -> Result<Expr> {
        let s = self.rest;
        let ch = s
            .chars()
            .next()
            .ok_or_else(|| Error::new(at, "Missing operand"))?;
        let kind = if matches!(ch, '\'' | '"' | '[') {
            let mut quote = None;
            let mut end = None;
            for (i, c) in s.char_indices() {
                if quote == Some(c) {
                    quote = None;
                    if ch != '[' {
                        end = Some(i + 1);
                        break;
                    }
                } else if quote.is_none() {
                    if c == ']' {
                        end = Some(i + 1);
                        break;
                    }
                    if matches!(c, '\'' | '"') {
                        quote = Some(c)
                    }
                }
            }
            let n = end.ok_or_else(|| Error::new(at, "Unterminated literal"))?;
            let (ty, v) = scalar(&s[..n]).ok_or_else(|| Error::new(at, "Unsupported literal"))?;
            self.rest = &s[n..];
            Kind::Value(ty.into(), v)
        } else if ch.is_ascii_digit() || ch == '.' {
            let mut n = 0;
            for (i, c) in s.char_indices() {
                if c.is_ascii_digit()
                    || matches!(c, '.' | 'e' | 'E')
                    || matches!(c, '+' | '-') && s[..i].ends_with(['e', 'E'])
                {
                    n = i + 1
                } else {
                    break;
                }
            }
            self.rest = &s[n..];
            Kind::Number(s[..n].into())
        } else {
            let n = s.bytes().take_while(u8::is_ascii_alphanumeric).count();
            if n == 0 {
                return Err(Error::new(at, "Unsupported expression or side effect"));
            }
            let key = &s[..n];
            self.rest = &s[n..];
            if matches!(key, "true" | "false") {
                Kind::Value("bool".into(), key.into())
            } else if (key == "Math" && self.rest.starts_with('.'))
                || self.rest.trim_start().starts_with('(')
            {
                let name = if key == "Math" && self.eat(".") {
                    let n = self
                        .rest
                        .bytes()
                        .take_while(u8::is_ascii_alphanumeric)
                        .count();
                    let method = &self.rest[..n];
                    self.rest = &self.rest[n..];
                    format!("Math.{method}")
                } else {
                    key.into()
                };
                if !self.eat("(") {
                    return Err(Error::new(at, "Expected function call"));
                }
                let mut args = Vec::new();
                if !self.eat(")") {
                    loop {
                        args.push(self.parse(0, depth + 1)?);
                        if self.eat(")") {
                            break;
                        }
                        if !self.eat(",") {
                            return Err(Error::new(at, "Expected comma or closing parenthesis"));
                        }
                    }
                }
                Kind::Call(name, args)
            } else if self.eat(".value") {
                Kind::Ref(key.into())
            } else {
                Kind::Arg(key.into())
            }
        };
        Ok(Expr { at, kind })
    }
}

impl Expr {
    pub fn literal(&self) -> bool {
        matches!(self.kind, Kind::Number(_) | Kind::Value(..))
    }
    pub fn parse(src: &str, at: usize) -> Result<Self> {
        let mut p = Parser {
            rest: src,
            end: at + src.len(),
            nodes: 0,
        };
        let expr = p.parse(0, 0)?;
        let at = p.pos();
        if !p.rest.is_empty() {
            return Err(Error::new(
                at,
                "Unexpected tokens, function call or side effect in expression",
            ));
        }
        expr.check_integer_constants()?;
        Ok(expr)
    }
    // Only check literal-only integer subtrees. State-dependent arithmetic
    // remains a Slint binding, not a second evaluator in the compiler.
    fn check_integer_constants(&self) -> Result<Option<i32>> {
        let overflow = || Error::new(self.at, "Integer constant expression overflow");
        match &self.kind {
            Kind::Number(n) => Ok(n.parse::<i32>().ok()),
            Kind::Unary('-', x) => x
                .check_integer_constants()?
                .map(|v| v.checked_neg().ok_or_else(overflow))
                .transpose(),
            Kind::Unary(_, x) => {
                x.check_integer_constants()?;
                Ok(None)
            }
            Kind::Binary(op, a, b) => {
                match (a.check_integer_constants()?, b.check_integer_constants()?) {
                    (Some(x), Some(y)) => match *op {
                        "+" => x.checked_add(y),
                        "-" => x.checked_sub(y),
                        "*" => x.checked_mul(y),
                        _ => return Ok(None),
                    }
                    .map(Some)
                    .ok_or_else(overflow),
                    _ => Ok(None),
                }
            }
            Kind::Call(_, args) => {
                for arg in args {
                    arg.check_integer_constants()?;
                }
                Ok(None)
            }
            Kind::Choice(c, a, b) => {
                c.check_integer_constants()?;
                a.check_integer_constants()?;
                b.check_integer_constants()?;
                Ok(None)
            }
            _ => Ok(None),
        }
    }
    fn refs(&self, out: &mut Vec<(String, usize)>) {
        match &self.kind {
            Kind::Call(_, args) => {
                for a in args {
                    a.refs(out)
                }
            }
            Kind::Ref(k) => out.push((k.clone(), self.at)),
            Kind::Unary(_, x) => x.refs(out),
            Kind::Binary(_, x, y) => {
                x.refs(out);
                y.refs(out)
            }
            Kind::Choice(c, x, y) => {
                c.refs(out);
                x.refs(out);
                y.refs(out)
            }
            _ => {}
        }
    }
}
impl Expr {
    pub fn emit(&self, m: &Module, expected: Option<&str>) -> Result<(String, String)> {
        let err = |msg: &str| Error::new(self.at, msg);
        let pair = |a: &Expr, b: &Expr| -> Result<(String, String, String)> {
            let (mut ta, mut x) = a.emit(m, None)?;
            let (mut tb, mut y) = b.emit(m, None)?;
            if ta == "int" && tb == "float" && matches!(a.kind, Kind::Number(_)) {
                (ta, x) = a.emit(m, Some("float"))?
            }
            if tb == "int" && ta == "float" && matches!(b.kind, Kind::Number(_)) {
                (tb, y) = b.emit(m, Some("float"))?
            }
            if ta != tb {
                return Err(err(&format!(
                    "Incompatible types {ta} and {tb}. Declare matching types"
                )));
            }
            Ok((ta, x, y))
        };
        let (ty, code) = match &self.kind {
            Kind::Number(s) => {
                let ty = if expected == Some("float") || s.contains(['.', 'e', 'E']) {
                    "float"
                } else {
                    "int"
                };
                (ty.into(), number(s, ty, self.at)?)
            }
            Kind::Value(ty, s) => (ty.clone(), s.clone()),
            Kind::Ref(key) => (
                m.ty(key)
                    .ok_or_else(|| err(&format!("Undeclared reference {key}")))?
                    .into(),
                format!("root.rv-{key}"),
            ),
            Kind::Call(name, args) => {
                if let Some(method) = name.strip_prefix("Math.") {
                    let (ty, values) = match (method, args.as_slice()) {
                        ("max" | "min", [a, b]) => {
                            let (t, x, y) = pair(a, b)?;
                            (t, format!("{x}, {y}"))
                        }
                        ("abs" | "floor" | "ceil" | "round", [a]) => a.emit(m, None)?,
                        _ => return Err(err("Unsupported Slint Math method or argument count")),
                    };
                    if !matches!(ty.as_str(), "int" | "float") {
                        return Err(err("Math requires numeric arguments"));
                    }
                    let ty = if matches!(method, "floor" | "ceil" | "round") {
                        "int".into()
                    } else {
                        ty
                    };
                    (ty, format!("Math.{method}({values})"))
                } else {
                    let result = m.state.returns.get(name).ok_or_else(|| {
                        err("Unknown call or potential side effect. Only Slint Math is allowed in bindings. Handlers can also call earlier typed functions")
                    })?;
                    let params = &m.state.parameters[name];
                    if params.len() != args.len() {
                        return Err(err("Function argument count mismatch"));
                    }
                    let values = args
                        .iter()
                        .zip(params)
                        .map(|(a, t)| a.emit(m, Some(t)).map(|(_, v)| v))
                        .collect::<Result<Vec<_>>>()?;
                    (
                        result.clone(),
                        format!("root.rv-f-{name}({})", values.join(", ")),
                    )
                }
            }
            Kind::Arg(name) => {
                if let Some((t, generated)) = m.state.arguments.get(name) {
                    (t.clone(), generated.clone())
                } else {
                    return Err(err(&format!("Reading {name} requires .value")));
                }
            }
            Kind::Unary(op, x) => {
                let (ty, x) = x.emit(m, None)?;
                match (*op, ty.as_str()) {
                    ('!', "bool") | ('-', "int" | "float") => (ty, format!("{op}({x})")),
                    _ => return Err(err("Unary operator type mismatch")),
                }
            }
            Kind::Binary(op, a, b) => {
                let (ty, l, r) = pair(a, b)?;
                let numeric = matches!(ty.as_str(), "int" | "float");
                let (result, op) = match *op {
                    "===" if !ty.starts_with('[') => ("bool", "=="),
                    "!==" if !ty.starts_with('[') => ("bool", "!="),
                    "&&" | "||" if ty == "bool" => ("bool", *op),
                    "<" | "<=" | ">" | ">=" if numeric => ("bool", *op),
                    "+" if ty == "string" => ("string", *op),
                    "+" | "-" | "*" if numeric => (ty.as_str(), *op),
                    "/" if numeric => ("float", "/"),
                    _ => return Err(err(&format!("Operator {op} does not support type {ty}"))),
                };
                (result.into(), format!("({l} {op} {r})"))
            }
            Kind::Choice(c, a, b) => {
                let (_, test) = c.emit(m, Some("bool"))?;
                let (ty, x, y) = pair(a, b)?;
                (ty, format!("({test} ? {x} : {y})"))
            }
        };
        if let Some(want) = expected
            && want != ty
        {
            return Err(err(&format!(
                "Value type mismatch, expected {want}, found {ty}"
            )));
        }
        Ok((ty, code))
    }
}

/// Resolve references before emitting bindings. Both conditional branches count
/// as potential dependencies; Slint still evaluates the selected branch lazily.
pub fn resolve(mut pending: BTreeMap<String, Expr>, m: &mut Module) -> Result<()> {
    fn visit(
        name: &str,
        pending: &mut BTreeMap<String, Expr>,
        m: &mut Module,
        path: &mut Vec<String>,
    ) -> Result<()> {
        let expr = pending.remove(name).unwrap();
        if path.len() >= 128 {
            return Err(Error::new(expr.at, "Computed dependency depth exceeds 128"));
        }
        path.push(name.into());
        let mut deps = Vec::new();
        expr.refs(&mut deps);
        for (key, pos) in deps {
            if let Some(i) = path.iter().position(|k| k == &key) {
                return Err(Error::new(
                    pos,
                    format!(
                        "Computed dependency cycle {} -> {key}",
                        path[i..].join(" -> ")
                    ),
                ));
            }
            if pending.contains_key(&key) {
                visit(&key, pending, m, path)?
            }
        }
        let (ty, code) = expr.emit(m, None)?;
        m.state
            .declarations
            .insert(format!("private property <{ty}> rv-{name}"), code);
        m.state.types.insert(name.into(), ty);
        path.pop();
        Ok(())
    }
    while let Some(key) = pending.keys().next().cloned() {
        visit(&key, &mut pending, m, &mut Vec::new())?
    }
    Ok(())
}

pub fn arguments(src: &str, at: usize) -> Result<Vec<Expr>> {
    let mut p = Parser {
        rest: src,
        end: at + src.len(),
        nodes: 0,
    };
    let mut args = vec![];
    if !src.trim().is_empty() {
        loop {
            let expr = p.parse(0, 0)?;
            expr.check_integer_constants()?;
            args.push(expr);
            if !p.eat(",") {
                break;
            }
        }
    }
    if !p.rest.is_empty() {
        return Err(Error::new(p.pos(), "Separate event arguments with commas"));
    }
    Ok(args)
}
