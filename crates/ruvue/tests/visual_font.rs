use ruvue::{ruvis::ui::Canvas2D, serde_json};
use std::{fs, path::Path};

#[test]
fn registered_canvas_font_matches_chrome() {
    let fonts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/css-compat/visual/fonts");
    let oracle: serde_json::Value =
        serde_json::from_slice(&fs::read(fonts.join("metrics.json")).unwrap()).unwrap();
    let widths = oracle["widths"].as_object().unwrap();
    assert_eq!(widths.len(), 6);
    let mut canvas = Canvas2D::new(256, 256).unwrap();
    canvas
        .register_font(
            "RuReference",
            &ruvue::ruvis::ui::Typeface::from_bytes(include_bytes!(
                "../../../tools/css-compat/visual/fonts/InterVariable.ttf"
            ))
            .unwrap(),
        )
        .unwrap();
    canvas.state.font.families = vec!["RuReference".into()];
    canvas.state.font.size = 128.;
    for glyph in ["H", "W", "i", "m", "0", "9"] {
        let width = canvas.measure_text(glyph).width;
        assert_eq!(f64::from(width), widths[glyph].as_f64().unwrap(), "{glyph}");
    }
}
