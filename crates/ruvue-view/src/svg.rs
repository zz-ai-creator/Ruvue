//! Validate SVG geometry at both template lowering and data projection.
const BAD_BOX: &str = "Expected a finite SVG viewBox with positive dimensions";
const BAD_PATH: &str = "Invalid SVG path data";
fn bounded(n: f64) -> bool {
    n.is_finite() && n.abs() <= 1e6
}
pub fn view_box(raw: &str) -> Result<svgtypes::ViewBox, &'static str> {
    if raw.len() > 1024 {
        return Err(BAD_BOX);
    }
    // ViewBox::from_str accepts a valid prefix. Consume the entire list
    // before producing canonical geometry for the renderer.
    let mut values = [0.; 4];
    let mut slots = values.iter_mut();
    for group in raw.split(',') {
        if group.trim_ascii().is_empty() {
            return Err(BAD_BOX);
        }
        for token in group.split_ascii_whitespace() {
            let value = token.parse::<f64>().map_err(|_| BAD_BOX)?;
            if !bounded(value) {
                return Err(BAD_BOX);
            }
            *slots.next().ok_or(BAD_BOX)? = value;
        }
    }
    let [x, y, w, h] = values;
    if w < 0.001 || h < 0.001 {
        return Err(BAD_BOX);
    }
    Ok(svgtypes::ViewBox { x, y, w, h })
}
pub fn validate_path(raw: &str) -> Result<(), &'static str> {
    use svgtypes::PathSegment::*;
    if raw.len() > 65536
        || !raw.is_ascii()
        || raw.contains(['<', '>', '&', '"'])
        || raw.trim().is_empty()
    {
        return Err(BAD_PATH);
    }
    for part in svgtypes::PathParser::from(raw) {
        let valid = match part.map_err(|_| BAD_PATH)? {
            MoveTo { x, y, .. } | LineTo { x, y, .. } | SmoothQuadratic { x, y, .. } => {
                bounded(x) && bounded(y)
            }
            HorizontalLineTo { x, .. } => bounded(x),
            VerticalLineTo { y, .. } => bounded(y),
            CurveTo {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
                ..
            } => [x1, y1, x2, y2, x, y].into_iter().all(bounded),
            Quadratic { x1, y1, x, y, .. } => [x1, y1, x, y].into_iter().all(bounded),
            SmoothCurveTo { x2, y2, x, y, .. } => [x2, y2, x, y].into_iter().all(bounded),
            EllipticalArc {
                rx,
                ry,
                x_axis_rotation,
                x,
                y,
                ..
            } => [rx, ry, x_axis_rotation, x, y].into_iter().all(bounded),
            ClosePath { .. } => true,
        };
        if !valid {
            return Err(BAD_PATH);
        }
    }
    Ok(())
}
/// Normalize raw SVG path data into absolute cubic contours for CSS motion.
/// The caller parses the CSS function and its quoted argument. No XML is emitted.
pub fn motion_paths(raw: &str) -> Option<Vec<crate::binary::motion::CssPath>> {
    use crate::binary::motion::CssPath;
    use svgtypes::{SimplePathSegment::*, SimplifyingPathParser};
    let mut paths: Vec<CssPath> = vec![];
    let mut last = [0., 0.];
    for cmd in SimplifyingPathParser::from(raw) {
        let c = match cmd.ok()? {
            MoveTo { x, y } => {
                last = [x, y];
                paths.push(CssPath {
                    start: last.map(|n| n as f32),
                    cubics: vec![],
                    closed: false,
                });
                continue;
            }
            LineTo { x, y } => [
                last[0] + (x - last[0]) / 3.,
                last[1] + (y - last[1]) / 3.,
                x + (last[0] - x) / 3.,
                y + (last[1] - y) / 3.,
                x,
                y,
            ],
            Quadratic { x1, y1, x, y } => [
                (last[0] + 2. * x1) / 3.,
                (last[1] + 2. * y1) / 3.,
                (x + 2. * x1) / 3.,
                (y + 2. * y1) / 3.,
                x,
                y,
            ],
            CurveTo {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => [x1, y1, x2, y2, x, y],
            ClosePath => {
                let path = paths.last_mut()?;
                path.closed = true;
                last = path.start.map(f64::from);
                continue;
            }
        };
        last = [c[4], c[5]];
        paths.last_mut()?.cubics.push(c.map(|n| n as f32));
    }
    (!paths.is_empty()
        && paths.iter().all(|p| {
            !p.cubics.is_empty()
                && p.start
                    .iter()
                    .chain(p.cubics.iter().flatten())
                    .all(|v| v.is_finite())
        }))
    .then_some(paths)
}

pub fn template(raw: &str, d: &str) -> Result<String, &'static str> {
    let b = view_box(raw)?;
    validate_path(d)?;
    Ok(format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{} {} {} {}"><path fill="currentColor" d="{d}"/></svg>"#,
        b.x, b.y, b.w, b.h
    ))
}
/// Apply a packed RGBA value to the canonical single-path template.
/// SVG 1.1 readers accept RGB paint and a separate fill opacity. Passing
/// CSS eight-digit hex to those readers can silently select black.
pub fn painted(template: &str, rgba: u32) -> String {
    let rgb = rgba >> 8;
    let a = rgba as u8;
    if a == 255 {
        template.replace("currentColor", &format!("#{rgb:06x}"))
    } else {
        let opacity = f32::from(a) / 255.;
        template.replace(
            r#"fill="currentColor""#,
            &format!(r##"fill="#{rgb:06x}" fill-opacity="{opacity}""##),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vector_paint_round_trips_all_alpha_values() {
        let svg = template("0 0 16 16", "M0 0H16V16Z").unwrap();
        for a in 0..=255 {
            let painted = painted(&svg, 0x03a8ef00 | a);
            assert!(painted.contains(r##"fill="#03a8ef""##));
            assert!(!painted.contains("currentColor"));
            let opacity = painted
                .split_once("fill-opacity=\"")
                .map(|(_, v)| v.split('"').next().unwrap().parse::<f32>().unwrap());
            assert_eq!(opacity.is_none(), a == 255);
            assert_eq!((opacity.unwrap_or(1.) * 255.).round() as u32, a);
        }
    }
    #[test]
    fn motion_preserves_contours_and_normalizes_relative_segments() {
        let paths = motion_paths("M3 6 l6 3 q3 6 9 0 Z M12 9 c3 3 6 3 9 0").unwrap();
        assert_eq!(paths.len(), 2);
        assert_eq!(paths[0].start, [3., 6.]);
        assert_eq!(
            paths[0].cubics,
            [[5., 7., 7., 8., 9., 9.], [11., 13., 14., 13., 18., 9.]]
        );
        assert!(paths[0].closed);
        assert_eq!(paths[1].start, [12., 9.]);
        assert_eq!(paths[1].cubics, [[15., 12., 18., 12., 21., 9.]]);
        assert!(!paths[1].closed);
    }
    #[test]
    fn motion_rejects_empty_malformed_or_nonrepresentable_contours() {
        for d in ["", "M0 0", "M0 0Z", "M0 0H1 M2 3", "M0 0 ?", "M0 0L1e100 1"] {
            assert!(motion_paths(d).is_none(), "{d}");
        }
    }
    #[test]
    fn geometry_rejects_markup_and_invalid_numbers() {
        for d in [
            "",
            "M0",
            "M0 0H1e200",
            "M0 0LNaN 1",
            "M0 0Z\"/><image href=\"x",
            "M0 0&amp;",
        ] {
            assert!(template("0 0 10 10", d).is_err(), "{d}");
        }
        for b in [
            "0 0 0 1",
            "0 0 1 1 1",
            "0 0 1 1,",
            "0,,0 1 1",
            "0 0 10 -10",
            "0 0 1000001 10",
            "0 0 10 10\"",
        ] {
            assert!(template(b, "M0 0H1Z").is_err(), "{b}");
        }
        assert!(template("0 0 20 20", "M0 0H20V20Z").is_ok());
    }
}
