//! Separate declaration aliases, logical size lowering and inline renderer slots.
mod inline;
pub use inline::*;
#[doc(hidden)]
pub const INLINE_SOURCE: &str = include_str!("properties/inline.rs");

macro_rules! aliases {
    ($table:ident, $resolve:ident { $($name:literal => $target:literal,)* }) => {
        pub const $table: &[(&str, &str)] = &[$(($name,$target)),*];
        pub fn $resolve(key: &str) -> &str {
            match key {
                $($name => $target,)*
                _ => key,
            }
        }
    }
}
aliases!(LOGICAL_SIZES, physical_size {
    "overflow-inline" => "overflow-x",
    "overflow-block" => "overflow-y",
    "inline-size" => "width",
    "block-size" => "height",
    "min-inline-size" => "min-width",
    "min-block-size" => "min-height",
    "max-inline-size" => "max-width",
    "max-block-size" => "max-height",
});
aliases!(DECLARATION_ALIASES, alias {
    "grid-gap" => "gap",
    "grid-row-gap" => "row-gap",
    "grid-column-gap" => "column-gap",
    "-webkit-appearance" => "appearance",
    "-moz-appearance" => "appearance",
    "-webkit-user-select" => "user-select",
    "-moz-user-select" => "user-select",
    "-ms-user-select" => "user-select",
    "-webkit-transform" => "transform",
    "-webkit-transform-origin" => "transform-origin",
    "-webkit-transition" => "transition",
    "-webkit-box-sizing" => "box-sizing",
    "-moz-box-sizing" => "box-sizing",
    "-webkit-box-shadow" => "box-shadow",
    "-webkit-border-radius" => "border-radius",
    "-webkit-flex" => "flex",
    "-webkit-flex-direction" => "flex-direction",
    "-webkit-flex-wrap" => "flex-wrap",
    "-webkit-flex-flow" => "flex-flow",
    "-webkit-flex-grow" => "flex-grow",
    "-webkit-flex-shrink" => "flex-shrink",
    "-webkit-flex-basis" => "flex-basis",
    "-webkit-align-items" => "align-items",
    "-webkit-align-content" => "align-content",
    "-webkit-align-self" => "align-self",
    "-webkit-justify-content" => "justify-content",
    "-webkit-order" => "order",
});
pub fn declaration_key(key: &str) -> &str {
    alias(physical_size(key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_domains() {
        let mut seen = std::collections::BTreeSet::new();
        for p in INLINE_PROPERTIES {
            assert!(seen.insert(p.name));
            for side in inline_sides(p.name) {
                assert_eq!(inline_property(side).unwrap().kind, p.kind);
            }
        }
        let parse = |key: &str, v: &str| inline_property(key).unwrap().scalar(v);
        assert_eq!(parse("margin-left", "-12%"), Some((-0.12, true)));
        assert_eq!(parse("opacity", "50%"), Some((0.5, false)));
        assert!(!inline_property("transform").unwrap().string);
        for (key, v) in [
            ("opacity", "1.00000001"),
            ("opacity", "NaN"),
            ("opacity", "101%"),
            ("opacity", "1."),
            ("gap", "-1px"),
            ("padding", "-1%"),
            ("flex-grow", "10%"),
            ("padding", "1e50px"),
        ] {
            assert!(parse(key, v).is_none(), "{key} {v}");
        }
    }

    #[test]
    fn declaration_and_inline_names_have_independent_scopes() {
        let mut unique = std::collections::BTreeSet::new();
        for &(source, target) in LOGICAL_SIZES.iter().chain(DECLARATION_ALIASES) {
            assert!(unique.insert(source));
            assert_eq!(declaration_key(source), target);
            assert_eq!(declaration_key(target), target);
        }
        for &(source, slot) in INLINE_ALIASES {
            assert!(inline_property(slot).is_some());
            assert_eq!(inline_slot(source), slot);
            assert_eq!(declaration_key(source), source);
        }
        assert_eq!(declaration_key("--CaseSensitive"), "--CaseSensitive");
    }
}
