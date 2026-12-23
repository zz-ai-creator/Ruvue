//! The compositing operators supported by Ruvis software groups.
use ruvue_view::binary::{Composite, LayerFilter};

const BLENDS: [&str; 16] = [
    "normal",
    "multiply",
    "screen",
    "overlay",
    "darken",
    "lighten",
    "color-dodge",
    "color-burn",
    "hard-light",
    "soft-light",
    "difference",
    "exclusion",
    "hue",
    "saturation",
    "color",
    "luminosity",
];

fn filter(name: &str, value: &str, dark: bool, current: u32) -> Option<LayerFilter> {
    if name == "drop-shadow" {
        let shadows = super::parse_shadows(value, dark, current, true)?;
        let [([x, y, sigma, _], rgba)] = shadows.motion.as_slice() else {
            return None;
        };
        if x.abs() > 4096. || y.abs() > 4096. || *sigma > 64. {
            return None;
        }
        return Some(LayerFilter::Shadow([*x, *y], *sigma, *rgba));
    }
    if name == "hue-rotate" {
        let angle = if value.is_empty() {
            0.
        } else {
            super::motion::angle(value)?
        };
        let (sin, cos) = angle.sin_cos();
        // Filter Effects hueRotate matrix in unpremultiplied sRGB.
        let mut m = [0.; 20];
        for (row, coeff) in [
            [-0.213, -0.715, 0.928],
            [0.143, 0.140, -0.283],
            [-0.787, 0.715, 0.072],
        ]
        .iter()
        .enumerate()
        {
            for (col, luma) in [0.213, 0.715, 0.072].iter().enumerate() {
                m[5 * row + col] = luma * (1. - cos) + coeff[col] * sin;
            }
            m[6 * row] += cos;
        }
        m[18] = 1.;
        return Some(LayerFilter::Matrix(m));
    }
    if name == "blur" {
        let px = if value.is_empty() {
            0.
        } else {
            super::px(value)?
        };
        return (px <= 128.).then_some(LayerFilter::Blur(px));
    }
    let n = if value.is_empty() {
        1.
    } else if let Some(s) = value.strip_suffix('%') {
        super::number(s)? / 100.
    } else {
        super::number(value)?
    };
    let t = n.min(1.);
    let mut m = [0.; 20];
    m[18] = 1.;
    for row in 0..3 {
        let i = row * 5;
        let k = i + row;
        match name {
            "brightness" => m[k] = n,
            "contrast" => {
                m[k] = n;
                m[i + 4] = (1. - n) * 0.5;
            }
            "invert" => {
                m[k] = 1. - 2. * t;
                m[i + 4] = t;
            }
            "opacity" => {
                m[k] = 1.;
                m[18] = t;
            }
            "grayscale" | "saturate" | "sepia" => {
                let (weights, factor) = match name {
                    "sepia" => (
                        [
                            [0.393, 0.769, 0.189],
                            [0.349, 0.686, 0.168],
                            [0.272, 0.534, 0.131],
                        ][row],
                        t,
                    ),
                    "saturate" => ([0.213, 0.715, 0.072], 1. - n),
                    _ => ([0.2126, 0.7152, 0.0722], t),
                };
                for j in 0..3 {
                    m[i + j] = weights[j] * factor;
                }
                m[k] += 1. - factor;
            }
            _ => return None,
        }
    }
    Some(LayerFilter::Matrix(m))
}

pub(super) fn apply(
    out: &mut Composite,
    key: &str,
    v: &str,
    dark: bool,
    current: u32,
) -> Option<()> {
    let v = v.trim().to_ascii_lowercase();
    let reset = matches!(v.as_str(), "initial" | "unset");
    if key == "mix-blend-mode" {
        out.blend = if reset {
            0
        } else {
            BLENDS.iter().position(|s| *s == v)? as u8
        };
        return Some(());
    }
    let mut filters = Vec::new();
    if !reset && v != "none" {
        let mut input = cssparser::Parser::new(&v);
        while !input.is_exhausted() {
            let name = input.expect_function().ok()?.to_string();
            if filters.len() == 16 {
                return None;
            }
            let op = input
                .parse_nested_block(|p| -> Result<_, cssparser::ParseError<()>> {
                    let start = p.position();
                    // Advance past a trailing nested function before slicing.
                    // is_exhausted() probes without committing the closing token.
                    while p.next().is_ok() {}
                    filter(&name, p.slice_from(start).trim(), dark, current)
                        .ok_or_else(cssparser::ParseError::unexpected_token)
                })
                .ok()?;
            filters.push(op);
        }
        if filters.is_empty() {
            return None;
        }
    }
    if key == "backdrop-filter" {
        out.backdrop = match filters.as_slice() {
            [] => 0.,
            [LayerFilter::Blur(r)] => *r,
            _ => return None,
        };
    } else {
        out.filters = filters;
    }
    Some(())
}

pub(super) fn emit(c: &Composite) -> String {
    let ops = c
        .filters
        .iter()
        .map(|f| match f {
            LayerFilter::Shadow(offset, sigma, rgba) => format!(
                "ui::Effect::Shadow({offset:?},{:?},ui::Ink::Rgba({rgba}))",
                2. * sigma
            ),
            LayerFilter::Blur(v) => format!("ui::Effect::Blur({v:?})"),
            LayerFilter::Matrix(m) => format!("ui::Effect::ColorMatrix({m:?})"),
        })
        .collect::<Vec<_>>()
        .join(",");
    format!("vec![{ops}],{:?},{}", c.backdrop, c.blend)
}

#[test]
fn filter_lists_are_atomic_and_independent() {
    let apply = |out: &mut Composite, key: &str, v: &str| apply(out, key, v, false, 255);
    let mut fx = Composite::default();
    apply(&mut fx, "filter", "brightness(80%) invert(1)").unwrap();
    apply(&mut fx, "backdrop-filter", "blur(4px)").unwrap();
    apply(&mut fx, "mix-blend-mode", "multiply").unwrap();
    let saved = fx.clone();
    for invalid in [
        "blur(129px)",
        "hue-rotate(90)",
        "hue-rotate(10%)",
        "invert(2) url(x)",
        "contrast(-1)",
        "blur(2%)",
    ] {
        assert!(apply(&mut fx, "filter", invalid).is_none());
        assert_eq!(fx, saved);
    }
    apply(&mut fx, "filter", "none").unwrap();
    assert!(fx.filters.is_empty());
    assert_eq!((fx.backdrop, fx.blend), (4., 1));
}

#[test]
fn shadows_use_alpha_and_reject_non_filter_syntax_atomically() {
    let mut fx = Composite::default();
    apply(
        &mut fx,
        "filter",
        "drop-shadow(-2px 4px 3px) drop-shadow(rgb(255 0 0 / 50%) 1px 0) invert(1)",
        false,
        0x12345678,
    )
    .unwrap();
    assert_eq!(
        fx.filters[0],
        LayerFilter::Shadow([-2., 4.], 3., 0x12345678)
    );
    assert_eq!(fx.filters[1], LayerFilter::Shadow([1., 0.], 0., 0xff000080));
    let before = fx.clone();
    for bad in [
        "1px",
        "none",
        "inset 0 0",
        "1px 2px 3px 0",
        "1px red 2px",
        "1px 2px -1px",
        "0 0 65px",
        "4097px 0",
        "0 0,0 0",
    ] {
        assert!(
            apply(
                &mut fx,
                "filter",
                &format!("invert(1) drop-shadow({bad})"),
                false,
                255
            )
            .is_none(),
            "{bad}"
        );
        assert_eq!(fx, before);
    }
    assert!(
        apply(
            &mut fx,
            "backdrop-filter",
            "drop-shadow(2px 2px)",
            false,
            255
        )
        .is_none()
    );
}

#[test]
fn shadows_resolve_theme_at_the_end_of_each_filter() {
    let css = "drop-shadow(0 0 2px light-dark(#0000001f,#0000003d)) drop-shadow(0 8px 16px light-dark(#00000024,#00000047))";
    for (dark, a, b) in [(false, 0x1f, 0x24), (true, 0x3d, 0x47)] {
        let mut fx = Composite::default();
        assert!(
            filter(
                "drop-shadow",
                "0 0 2px light-dark(#0000001f,#0000003d)",
                dark,
                0
            )
            .is_some()
        );
        apply(&mut fx, "filter", css, dark, 0).unwrap();
        assert_eq!(
            fx.filters,
            [
                LayerFilter::Shadow([0., 0.], 2., a),
                LayerFilter::Shadow([0., 8.], 16., b),
            ]
        );
    }
}
