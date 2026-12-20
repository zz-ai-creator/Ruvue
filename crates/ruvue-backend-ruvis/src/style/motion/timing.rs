//! Parse the list-valued timing declarations independently of the renderer.
//! Shorthands reset all columns. Longhands replace only one column.
use super::super::effects;
use cssparser::{ParseError, Parser, Token};

pub type Curve = Option<[f32; 4]>;
const EASE: Curve = Some([0.25, 0.1, 0.25, 1.]);
use super::data::CssTiming as Timing;
fn initial(animation: bool) -> Timing {
    Timing {
        name: if animation { "none" } else { "all" }.to_owned(),
        duration: 0,
        delay: 0,
        easing: EASE,
        iterations: Some(1.),
        direction: "normal".into(),
        fill: "none".into(),
        paused: false,
    }
}
#[derive(Debug, Clone, Default, PartialEq)]
pub struct List {
    pub(super) columns: [Vec<Timing>; 8],
}
type Parsed<T> = Result<T, ParseError<()>>;
fn invalid() -> ParseError<()> {
    ParseError::unexpected_token()
}
pub fn curve(p: &mut Parser<'_>) -> Parsed<Curve> {
    effects::timing(p)
}
fn time(p: &mut Parser<'_>) -> Parsed<i64> {
    p.skip_whitespace();
    let pos = p.position();
    let unit = match p.next()? {
        Token::Dimension { unit, .. } => unit.clone(),
        _ => return Err(invalid()),
    };
    let factor = match unit.to_ascii_lowercase().as_str() {
        "ms" => 1e6,
        "s" => 1e9,
        _ => return Err(invalid()),
    };
    let n = p
        .slice_from(pos)
        .strip_suffix(unit.as_ref())
        .ok_or_else(invalid)?
        .parse::<f64>()
        .map_err(|_| invalid())?
        * factor;
    if !n.is_finite() || n.abs() >= i64::MAX as f64 {
        return Err(invalid());
    }
    Ok(if n == 0. {
        0
    } else {
        n.signum() as i64 * n.abs().round().max(1.) as i64
    })
}
fn one(p: &mut Parser<'_>, animation: bool, column: Option<usize>) -> Parsed<Timing> {
    let mut timing = initial(animation);
    let mut seen = [false; 8];
    if p.is_exhausted() {
        return Err(invalid());
    }
    while !p.is_exhausted() {
        let i = if column.is_none_or(|i| i == 1 || i == 2)
            && let Ok(ns) = p.try_parse(time)
        {
            if column == Some(2) || seen[1] {
                timing.delay = ns;
                2
            } else {
                timing.duration = ns.try_into().map_err(|_| invalid())?;
                1
            }
        } else if column.is_none_or(|i| i == 3)
            && !seen[3]
            && let Ok(easing) = p.try_parse(curve)
        {
            timing.easing = easing;
            3
        } else if animation
            && column.is_none_or(|i| i == 4)
            && let Ok(n) = p.try_parse(|p| p.expect_number())
        {
            if !n.is_finite() || n < 0. {
                return Err(invalid());
            }
            timing.iterations = Some(f64::from(n));
            4
        } else {
            let ident = p.expect_ident_cloned()?;
            let keyword = ident.to_ascii_lowercase();
            let key = keyword.as_str();
            if matches!(
                key,
                "inherit" | "initial" | "unset" | "revert" | "revert-layer"
            ) {
                return Err(invalid());
            }
            match key {
                "infinite" if animation && column.is_none_or(|i| i == 4) && !seen[4] => {
                    timing.iterations = None;
                    4
                }
                "normal" | "reverse" | "alternate" | "alternate-reverse"
                    if animation && column.is_none_or(|i| i == 5) && !seen[5] =>
                {
                    timing.direction = keyword;
                    5
                }
                "forwards" | "backwards" | "both" | "none"
                    if animation && column.is_none_or(|i| i == 6) && !seen[6] =>
                {
                    timing.fill = keyword;
                    6
                }
                "paused" | "running" if animation && column.is_none_or(|i| i == 7) && !seen[7] => {
                    timing.paused = key == "paused";
                    7
                }
                _ if column.is_none_or(|i| i == 0) => {
                    timing.name = if animation {
                        if key == "none" {
                            keyword
                        } else {
                            ident.to_string()
                        }
                    } else {
                        keyword
                    };
                    0
                }
                _ => return Err(invalid()),
            }
        };
        if seen[i] || column.is_some_and(|j| j != i) {
            return Err(invalid());
        }
        seen[i] = true;
        if column.is_some() {
            p.expect_exhausted()?;
        }
    }
    Ok(timing)
}
impl List {
    pub(super) fn column(key: &str) -> Option<Option<usize>> {
        Some(match key {
            "transition" | "animation" => None,
            "animation-name" | "transition-property" => Some(0),
            "animation-duration" | "transition-duration" => Some(1),
            "animation-delay" | "transition-delay" => Some(2),
            "animation-timing-function" | "transition-timing-function" => Some(3),
            "animation-iteration-count" => Some(4),
            "animation-direction" => Some(5),
            "animation-fill-mode" => Some(6),
            "animation-play-state" => Some(7),
            _ => return None,
        })
    }
    pub fn apply(&mut self, key: &str, value: &str) -> Option<()> {
        let animation = key.starts_with("animation");
        let column = Self::column(key)?;
        let rows = if matches!(value, "initial" | "unset") {
            vec![initial(animation)]
        } else {
            Parser::new(value)
                .parse_comma_separated(|p| one(p, animation, column))
                .ok()?
        };
        if !animation && rows.len() > 1 && rows.iter().any(|x| x.name == "none") {
            return None;
        }
        if let Some(i) = column {
            self.columns[i] = rows
        } else {
            for col in &mut self.columns {
                col.clone_from(&rows)
            }
        }
        Some(())
    }
    pub fn rows(&self, animation: bool) -> Vec<Timing> {
        let default = initial(animation);
        (0..self.columns[0].len().max(1))
            .map(|i| {
                let at = |n: usize| {
                    let col = &self.columns[n];
                    col.get(i % col.len().max(1)).unwrap_or(&default)
                };
                Timing {
                    name: at(0).name.clone(),
                    duration: at(1).duration,
                    delay: at(2).delay,
                    easing: at(3).easing,
                    iterations: at(4).iterations,
                    direction: at(5).direction.clone(),
                    fill: at(6).fill.clone(),
                    paused: at(7).paused,
                }
            })
            .collect()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lists_and_shorthand_reset() {
        let mut c = List::default();
        c.apply(
            "animation",
            "1s ease-out -30ms 1.5 alternate both paused pulse, spin linear infinite 0.01ms",
        )
        .unwrap();
        let t = c.rows(true);
        assert_eq!(
            (t[0].delay, t[0].iterations, t[0].paused),
            (-30000000, Some(1.5), true)
        );
        assert_eq!((t[1].duration, t[1].iterations), (10000, None));
        c.apply("animation-name", "a,b,c").unwrap();
        assert_eq!(c.rows(true)[2].duration, 1000000000);
        c.apply("animation", "b 2s").unwrap();
        assert_eq!(c.rows(true)[0].delay, 0);
        assert!(!c.rows(true)[0].paused);
    }
    #[test]
    fn transition_order_and_precision() {
        let mut c = List::default();
        c.apply(
            "transition",
            "200ms linear opacity, all cubic-bezier(.1,-1,.9,2) 1s -100ms",
        )
        .unwrap();
        c.apply("transition-duration", "0.000001ms").unwrap();
        assert_eq!(c.rows(false)[1].duration, 1);
        for v in [
            "1s -1s 0s",
            "all 1s, none",
            "opacity -1s",
            "opacity 1s cubic-bezier(2,0,1,1)",
        ] {
            assert!(c.apply("transition", v).is_none(), "{v}");
        }
    }
}
