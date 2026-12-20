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

fn filter(name: &str, value: &str) -> Option<LayerFilter> {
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

pub(super) fn apply(out: &mut Composite, key: &str, v: &str) -> Option<()> {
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
        let mut text = v.as_str();
        while !text.is_empty() {
            let (name, tail) = text.split_once('(')?;
            let (arg, rest) = tail.split_once(')')?;
            if filters.len() == 16 {
                return None;
            }
            filters.push(filter(name, arg.trim())?);
            text = rest.trim_start();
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
            LayerFilter::Blur(v) => format!("ui::Effect::Blur({v:?})"),
            LayerFilter::Matrix(m) => format!("ui::Effect::ColorMatrix({m:?})"),
        })
        .collect::<Vec<_>>()
        .join(",");
    format!("vec![{ops}],{:?},{}", c.backdrop, c.blend)
}

#[test]
fn filter_lists_are_atomic_and_independent() {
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
