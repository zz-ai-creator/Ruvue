use super::Style;
use ruvue_view::binary::FontSource;

// CSS Fonts weight search. In the middle band prefer up to 500,
// then lighter faces, then those above 500.
fn rank(w: u16, min: u16, max: u16) -> (u8, u16) {
    let v = w.clamp(min, max);
    let band = if w < 400 {
        u8::from(v > w)
    } else if w > 500 {
        u8::from(v < w)
    } else if v > 500 {
        2
    } else {
        u8::from(v < w)
    };
    (band, v.abs_diff(w))
}
fn select<'a>(fonts: &'a [FontSource], family: &str, w: u16) -> Option<(usize, &'a FontSource)> {
    fonts
        .iter()
        .enumerate()
        .filter(|(_, f)| f.family.eq_ignore_ascii_case(family))
        .min_by_key(|(_, f)| rank(w, f.min, f.max))
}
impl Style {
    pub(crate) fn font_mask(&self, fonts: &[FontSource]) -> u16 {
        let mask = |families: &[String], w: u16| {
            families
                .iter()
                .filter_map(|name| select(fonts, name, w))
                .fold(0u16, |m, (i, _)| m | (1 << i))
        };
        self.runs
            .iter()
            .fold(mask(&self.families, self.weight.unwrap_or(400)), |m, r| {
                m | mask(&r.6.0, r.1)
            })
    }
    pub(crate) fn bind_faces(&mut self, fonts: &[FontSource]) -> Result<(), &'static str> {
        let apply = |families: &mut [String], w: u16, axes: &mut Vec<([u8; 4], f32)>| {
            let explicit = axes.iter().any(|(tag, _)| tag == b"wght");
            let mut automatic = None;
            for family in families {
                if let Some((_, face)) = select(fonts, family, w) {
                    *family = face.alias();
                    if !explicit && face.min != face.max {
                        let value = w.clamp(face.min, face.max);
                        if automatic.replace(value).is_some_and(|old| old != value) {
                            return Err(
                                "Variable font fallbacks require the same automatic wght coordinate per text run. Specify font-variation-settings explicitly or align ranges",
                            );
                        }
                    }
                }
            }
            if let Some(value) = automatic {
                axes.push((*b"wght", value as f32));
            }
            Ok(())
        };
        apply(
            &mut self.families,
            self.weight.unwrap_or(400),
            &mut self.typography.variations,
        )?;
        for run in &mut self.runs {
            apply(&mut run.6.0, run.1, &mut run.7.2)?;
        }
        Ok(())
    }
}
#[test]
fn css_font_weight_order() {
    for (w, expected) in [
        (300, 200),
        (400, 500),
        (450, 500),
        (501, 800),
        (700, 800),
        (850, 800),
    ] {
        assert_eq!(
            [200, 390, 500, 800]
                .into_iter()
                .min_by_key(|&x| rank(w, x, x)),
            Some(expected)
        )
    }
    assert!(rank(400, 300, 350) < rank(400, 501, 900));
    assert!(rank(650, 500, 700) < rank(650, 651, 900));
}

#[test]
fn same_family_selects_one_face_by_descriptor_not_registration_order() {
    let fonts = [700, 400].map(|w| FontSource {
        family: "Brand".into(),
        min: w,
        max: w,
        files: vec![],
    });
    assert_eq!(select(&fonts, "brand", 400).unwrap().0, 1);
    assert_eq!(select(&fonts, "Brand", 500).unwrap().0, 1);
    assert_eq!(select(&fonts, "BRAND", 600).unwrap().0, 0);
}
