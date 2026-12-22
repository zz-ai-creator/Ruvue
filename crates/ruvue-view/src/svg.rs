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
pub fn template(raw: &str, d: &str) -> Result<String, &'static str> {
    let b = view_box(raw)?;
    validate_path(d)?;
    Ok(format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{} {} {} {}"><path fill="currentColor" d="{d}"/></svg>"#,
        b.x, b.y, b.w, b.h
    ))
}
#[cfg(test)]
mod tests {
    use super::*;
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
