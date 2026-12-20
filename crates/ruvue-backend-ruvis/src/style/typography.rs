use cssparser::{ParseError, Parser, Token};
use serde::Serialize;

#[derive(Debug, Default, Serialize, Clone, PartialEq)]
pub(crate) struct Typography {
    pub spacing: f32,
    #[serde(skip)]
    explicit: Vec<([u8; 4], u16)>,
    #[serde(skip)]
    groups: std::collections::BTreeMap<String, Vec<([u8; 4], u16)>>,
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

pub(super) use ruvue_compiler::font_variants::VARIANTS;
use ruvue_compiler::font_variants::{shorthand, variant};

impl Typography {
    pub(super) fn with_spacing(spacing: f32) -> Self {
        Self {
            spacing,
            ..Self::default()
        }
    }
    fn compose(&mut self) {
        self.features = self
            .groups
            .values()
            .flatten()
            .filter(|(tag, _)| !self.explicit.iter().any(|(t, _)| t == tag))
            .copied()
            .collect();
        self.features.extend_from_slice(&self.explicit);
    }
    pub(super) fn copy_group(&mut self, src: &Self, key: &str) {
        if key == "font-feature-settings" {
            self.explicit.clone_from(&src.explicit);
        } else if let Some(items) = src.groups.get(key) {
            self.groups.insert(key.to_string(), items.clone());
        } else {
            self.groups.remove(key);
        }
        self.compose();
    }
    pub(super) fn copy_all_features(&mut self, src: &Self) {
        self.explicit.clone_from(&src.explicit);
        self.groups.clone_from(&src.groups);
        self.compose();
    }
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
                self.explicit = settings(value, |p| {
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
            "font-variant" => {
                let groups = shorthand(value)?;
                for &key in VARIANTS {
                    self.groups.remove(key);
                }
                self.groups
                    .extend(groups.into_iter().map(|(key, tags)| (key.into(), tags)));
            }
            "font-kerning"
            | "font-variant-alternates"
            | "font-variant-east-asian"
            | "font-variant-ligatures"
            | "font-variant-numeric"
            | "font-variant-caps" => {
                let tags = variant(key, value)?;
                if tags.is_empty() {
                    self.groups.remove(key);
                } else {
                    self.groups.insert(key.to_string(), tags);
                }
            }
            _ => return None,
        }
        self.compose();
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

#[test]
fn feature_groups_preserve_explicit_settings_and_reject_conflicts() {
    let mut t = Typography::default();
    t.apply("font-feature-settings", r#""kern" off"#).unwrap();
    t.apply("font-kerning", "normal").unwrap();
    assert_eq!(t.features, [(*b"kern", 0)]);
    t.apply("font-feature-settings", "normal").unwrap();
    assert_eq!(t.features, [(*b"kern", 1)]);
    t.apply("font-variant-numeric", "tabular-nums slashed-zero")
        .unwrap();
    assert!(t.features.contains(&(*b"tnum", 1)));
    assert!(
        t.apply("font-variant-numeric", "tabular-nums proportional-nums")
            .is_none()
    );
    t.apply("font-variant-numeric", "normal").unwrap();
    assert_eq!(t.features, [(*b"kern", 1)]);
}

#[test]
fn mixed_variants_reset_only_variant_groups() {
    let mut t = Typography::default();
    t.apply("font-kerning", "none").unwrap();
    t.apply("font-feature-settings", r#""tnum" off"#).unwrap();
    t.apply(
        "font-variant",
        "small-caps tabular-nums historical-forms jis04 ruby full-width",
    )
    .unwrap();
    for tag in [*b"smcp", *b"hist", *b"jp04", *b"ruby", *b"fwid"] {
        assert!(t.features.contains(&(tag, 1)));
    }
    assert!(t.features.contains(&(*b"tnum", 0)));
    let before = t.clone();
    for invalid in [
        "normal ordinal",
        "none small-caps",
        "ruby ruby",
        "jis04 traditional",
        "full-width proportional-width",
        "ordinal unknown",
    ] {
        assert!(t.apply("font-variant", invalid).is_none());
        assert_eq!(before, t);
    }
    t.apply("font-variant", "none").unwrap();
    assert!(t.features.contains(&(*b"liga", 0)));
    t.apply("font-variant", "normal").unwrap();
    assert_eq!(t.features, [(*b"kern", 0), (*b"tnum", 0)]);
}
