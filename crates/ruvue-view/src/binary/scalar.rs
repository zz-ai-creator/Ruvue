pub const CSS_MEASURES: &[&str] = &[
    "width",
    "height",
    "min-width",
    "min-height",
    "max-width",
    "max-height",
    "margin-left",
    "margin-right",
    "margin-top",
    "margin-bottom",
    "padding-left",
    "padding-right",
    "padding-top",
    "padding-bottom",
    "left",
    "right",
    "top",
    "bottom",
    "row-gap",
    "column-gap",
    "flex-grow",
    "flex-shrink",
    "flex-basis",
];

// The compiler folds static CSS tokens. A mounted occurrence supplies only
// scalar values, never arbitrary declaration text or executable expressions.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum CssScalar {
    Missing,
    Invalid,
    Number(f32),
    Px(f32),
    Percent(f32),
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum CssStep {
    Literal(CssScalar),
    // Logical ancestor distance and index in its inline bindings.
    Read(usize, usize),
    Fallback,
    Add,
    Sub,
    Mul,
    Div,
    Min,
    Max,
}

impl CssScalar {
    pub fn parse(raw: &str) -> Self {
        let text = raw.trim();
        if text.is_empty() {
            return Self::Missing;
        }
        let (digits, unit) = if let Some(n) = text.strip_suffix('%') {
            (n, Self::Percent as fn(f32) -> Self)
        } else if let Some(n) = text.get(..text.len().saturating_sub(2))
            && text[n.len()..].eq_ignore_ascii_case("px")
        {
            (n, Self::Px as fn(f32) -> Self)
        } else {
            (text, Self::Number as fn(f32) -> Self)
        };
        match digits.parse::<f32>() {
            Ok(n) if n.is_finite() && !digits.ends_with('.') => unit(n),
            _ => Self::Invalid,
        }
    }

    fn scale(self, k: f32) -> Self {
        match self {
            Self::Number(n) => Self::Number(n * k),
            Self::Px(n) => Self::Px(n * k),
            Self::Percent(n) => Self::Percent(n * k),
            _ => Self::Invalid,
        }
    }

    fn combine(self, other: Self, op: CssStep) -> Self {
        use CssScalar::*;
        use CssStep::*;
        match (op, self, other) {
            (Fallback, Missing, b) => b,
            (Fallback, a, _) => a,
            (Mul, Number(k), x) | (Mul, x, Number(k)) => x.scale(k),
            (Div, x, Number(k)) if k != 0. => x.scale(1. / k),
            (Add | Sub | Min | Max, a, b) => {
                let apply = |x: f32, y: f32| match op {
                    Add => x + y,
                    Sub => x - y,
                    Min => x.min(y),
                    _ => x.max(y),
                };
                match (a, b) {
                    (Number(x), Number(y)) => Number(apply(x, y)),
                    (Px(x), Px(y)) => Px(apply(x, y)),
                    (Percent(x), Percent(y)) => Percent(apply(x, y)),
                    _ => Invalid,
                }
            }
            _ => Invalid,
        }
    }

    pub fn resolve(steps: &[CssStep], mut read: impl FnMut(usize, usize) -> Self) -> Option<Self> {
        let mut stack = Vec::new();
        for &op in steps {
            let item = match op {
                CssStep::Literal(v) => v,
                CssStep::Read(depth, slot) => read(depth, slot),
                _ => {
                    let b = stack.pop()?;
                    let a: Self = stack.pop()?;
                    a.combine(b, op)
                }
            };
            stack.push(match item {
                Self::Number(n) | Self::Px(n) | Self::Percent(n) if !n.is_finite() => Self::Invalid,
                _ => item,
            });
        }
        if stack.len() == 1 { stack.pop() } else { None }
    }
}
