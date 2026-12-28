pub fn finite(v: &str) -> Option<f32> {
    v.trim().parse::<f32>().ok().filter(|v| v.is_finite())
}
pub fn ratio(v: &str) -> Option<f32> {
    if let Some(n) = v.strip_suffix('%') {
        Some(finite(n)? / 100.)
    } else {
        finite(v)
    }
}
pub fn angle(v: &str) -> Option<f32> {
    for (unit, factor) in [
        ("deg", std::f32::consts::PI / 180.),
        ("turn", std::f32::consts::TAU),
        ("grad", std::f32::consts::PI / 200.),
        ("rad", 1.),
    ] {
        if let Some(n) = v.strip_suffix(unit) {
            let r = finite(n)? * factor;
            return r.is_finite().then_some(r);
        }
    }
    (finite(v)? == 0.).then_some(0.)
}
pub fn parse(
    name: &str,
    parts: &[&str],
    length: impl Fn(&str) -> Option<[f32; 4]>,
) -> Option<super::CssOp> {
    use super::CssOp;
    let z = [0.; 4];
    let translate = |p: [[f32; 4]; 2]| {
        if p.iter().any(|v| v[2] != 0. || v[3] != 0.) {
            CssOp::ViewportTranslate(p)
        } else {
            CssOp::Translate(p.map(|[x, y, _, _]| [x, y]))
        }
    };
    Some(match (name, parts) {
        ("translate" | "translatex", [x]) => translate([length(x)?, z]),
        ("translatey", [y]) => translate([z, length(y)?]),
        ("translate", [x, y]) => translate([length(x)?, length(y)?]),
        // Z is a length, never a percentage. Keep the operation even at identity.
        ("translate3d", [x, y, depth]) if !depth.contains('%') && length(depth)? == z => {
            CssOp::Translate3d([length(x)?, length(y)?])
        }
        ("rotate", [a]) => CssOp::Rotate(angle(a)?),
        ("scale", [n]) => CssOp::Scale([ratio(n)?; 2]),
        ("scalex", [x]) => CssOp::Scale([ratio(x)?, 1.]),
        ("scaley", [y]) => CssOp::Scale([1., ratio(y)?]),
        ("scale", [x, y]) => CssOp::Scale([ratio(x)?, ratio(y)?]),
        ("matrix", six) => CssOp::Matrix(
            six.iter()
                .map(|p| finite(p))
                .collect::<Option<Vec<_>>>()?
                .try_into()
                .ok()?,
        ),
        _ => return None,
    })
}
