use cssparser::{ParseError, Parser, Token};
use serde::Serialize;

#[derive(Debug, Default, Serialize, Clone, PartialEq)]
pub(crate) struct Typography {
    pub spacing: f32,
    pub features: Vec<([u8; 4], u16)>,
    pub variations: Vec<([u8; 4], f32)>,
}

fn settings<T>(
    value: &str,
    read: impl Fn(&mut Parser<'_>) -> Option<T>,
) -> Option<Vec<([u8; 4], T)>> {
    if value.eq_ignore_ascii_case("normal") {
        return Some(Vec::new());
    }
    let mut p = Parser::new(value);
    let mut entries = Vec::new();
    p.parse_comma_separated(|item| {
        let tag = item.expect_string()?;
        let invalid = ParseError::<()>::unexpected_token;
        let tag: [u8; 4] = tag.as_bytes().try_into().map_err(|_| invalid())?;
        if !tag.iter().all(|n| (32..=126).contains(n)) {
            return Err(invalid());
        }
        let setting = read(item).ok_or_else(invalid)?;
        entries.retain(|(previous, _)| *previous != tag);
        entries.push((tag, setting));
        Ok(())
    })
    .ok()?;
    Some(entries)
}

impl Typography {
    pub(super) fn apply(&mut self, key: &str, value: &str) -> Option<()> {
        match key {
            "letter-spacing" => {
                self.spacing = if value.eq_ignore_ascii_case("normal") {
                    0.
                } else {
                    super::signed_px(value)?
                }
            }
            "font-feature-settings" => {
                self.features = settings(value, |p| {
                    if p.is_exhausted() || p.try_parse(|p| p.expect_ident_matching("on")).is_ok() {
                        Some(1)
                    } else if p.try_parse(|p| p.expect_ident_matching("off")).is_ok() {
                        Some(0)
                    } else {
                        p.expect_integer().ok()?.try_into().ok()
                    }
                })?
            }
            "font-variation-settings" => {
                self.variations = settings(value, |p| match p.next().ok()? {
                    Token::Number { value, .. } if value.is_finite() => Some(*value),
                    _ => None,
                })?
            }
            _ => return None,
        }
        Some(())
    }
}

#[test]
fn validated_tags_and_last_value_win() {
    let mut t = Typography::default();
    t.apply("font-feature-settings", r#""liga" off, "kern", "liga" 2"#)
        .unwrap();
    assert_eq!(t.features, [(*b"kern", 1), (*b"liga", 2)]);
    t.apply("font-variation-settings", r#""slnt" -8.5"#)
        .unwrap();
    assert_eq!(t.variations, [(*b"slnt", -8.5)]);
    for invalid in [r#""abc""#, r#""kern" -1"#, r#""liga" 1 2"#, "kern"] {
        assert!(t.apply("font-feature-settings", invalid).is_none());
    }
    assert_eq!(t.features.len(), 2);
}
