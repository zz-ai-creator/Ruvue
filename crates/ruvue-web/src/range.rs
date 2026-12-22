//! HTML range-state value sanitization shared by host input paths.
//! The content attribute used for the step base is distinct from the live value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Range {
    pub min: f64,
    pub max: f64,
    base: f64,
    step: Option<f64>,
}

fn number(s: &str) -> Option<f64> {
    if s.starts_with('+') || s.split(['e', 'E']).next()?.ends_with('.') {
        return None;
    }
    s.parse::<f64>().ok().filter(|x| x.is_finite())
}

impl Range {
    pub fn new(min: &str, max: &str, step: &str, value_attribute: &str) -> Self {
        let lower = number(min);
        let min = lower.unwrap_or(0.);
        Self {
            min,
            max: number(max).unwrap_or(100.).max(min),
            base: lower.or_else(|| number(value_attribute)).unwrap_or(0.),
            step: if step.eq_ignore_ascii_case("any") {
                None
            } else {
                Some(number(step).filter(|s| *s > 0.).unwrap_or(1.))
            },
        }
    }

    pub fn value(self, input: &str) -> f64 {
        self.snap(number(input).unwrap_or_else(|| self.min.midpoint(self.max)))
    }

    fn snap(self, value: f64) -> f64 {
        let value = value.clamp(self.min, self.max);
        let Some(step) = self.step else { return value };
        let q = (value - self.base) / step;
        if !q.is_finite() || q.abs() >= (1_u64 << 52) as f64 {
            return value;
        }
        let offset = q.floor();
        // Half steps resolve toward the larger value, including negative coordinates.
        let tolerance = 4. * f64::EPSILON * q.abs().max(1.);
        let up = q - offset >= 0.5 - tolerance.min(1e-7);
        let at = |index: f64| {
            let raw = index.mul_add(step, self.base);
            // Avoid exposing binary drift in common decimal steps.
            for digits in 0..=12 {
                let scale = 10_f64.powi(digits);
                let a = self.base * scale;
                let b = step * scale;
                if a.fract() == 0. && b.fract() == 0. && (index * b).abs() < 9e15 && a.abs() < 9e15
                {
                    return (a + index * b) / scale;
                }
            }
            raw
        };
        let lower = at(offset);
        let upper = at(offset + 1.);
        if upper <= self.max && (up || lower < self.min) && upper >= self.min {
            upper
        } else if lower >= self.min && lower <= self.max {
            lower
        } else {
            value
        }
    }

    pub fn at_fraction(self, fraction: f64) -> f64 {
        let t = fraction.clamp(0., 1.);
        self.snap(self.min * (1. - t) + self.max * t)
    }

    pub fn key(self, current: f64, key: &str, rtl: bool) -> Option<f64> {
        let step = self
            .step
            .unwrap_or_else(|| self.max / 100. - self.min / 100.);
        let page = step.max(self.max / 10. - self.min / 10.);
        let next = match key {
            "Home" => self.min,
            "End" => self.max,
            "PageUp" => current + page,
            "PageDown" => current - page,
            "ArrowLeft" if rtl => current + step,
            "ArrowRight" if rtl => current - step,
            "ArrowUp" | "ArrowRight" => current + step,
            "ArrowDown" | "ArrowLeft" => current - step,
            _ => return None,
        };
        Some(self.snap(next))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn browser_range_vectors() {
        for (min, max, step, attr, expected) in [
            ("", "", "", "", [50., 51., 61., 100.]),
            ("1", "10", "", "", [6., 7., 8., 10.]),
            ("8", "2", "", "", [8.; 4]),
            ("", "10", "3", "10", [10.; 4]),
            ("0", "10", "0.5", "3.5", [3.5, 4., 5., 10.]),
            ("-1", "", "0.1", "-0.35", [-0.3, -0.2, 9.9, 100.]),
            ("", "", "any", "1.234", [1.234, 2.234, 12.234, 100.]),
            ("", "", "2", "0.5", [0.5, 2.5, 12.5, 98.5]),
            ("1", "3", "0", "bad", [2., 3., 3., 3.]),
        ] {
            let r = Range::new(min, max, step, attr);
            let initial = r.value(attr);
            let right = r.key(initial, "ArrowRight", false).unwrap();
            let page = r.key(right, "PageUp", false).unwrap();
            assert_eq!(
                [initial, right, page, r.key(page, "End", false).unwrap()],
                expected
            );
        }
        let r = Range::new("0", "10", "3", "");
        assert_eq!(r.value("10"), 9.);
        assert_eq!(r.at_fraction(0.45), 6.);
        assert_eq!(r.key(6., "ArrowLeft", true), Some(9.));
    }
}
