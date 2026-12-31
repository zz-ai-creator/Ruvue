use super::*;
use crate::elements::is_editor;

// User-agent defaults precede all author declarations. Keep internal panels,
// overlays, choice indicators and the window on their native sizing model.
impl Style {
    pub(super) fn browser_defaults(&mut self, node: &UiNode, state: usize) {
        let tag = node.source_tag.as_str();
        let editor = is_editor(node);
        // Inline SVG participates as a replaced atomic box until display overrides it.
        self.atomic_inline = tag == "svg";
        // Semantic aliases share the layout defaults of their box type.
        let ordinary = matches!(
            ruvue_compiler::elements::layout_tag(tag),
            "div"
                | "html"
                | "body"
                | "form"
                | "label"
                | "text"
                | "a"
                | "span"
                | "p"
                | "h1"
                | "h2"
                | "h3"
                | "h4"
                | "h5"
                | "h6"
                | "hr"
        );
        if !node.root && (ordinary || editor || matches!(tag, "img" | "svg")) {
            self.layout
                .insert("box_sizing".into(), "BoxSizing::ContentBox".into());
        }
        if (ordinary && tag != "text") || tag == "button" {
            self.visible_overflow = [true; 2];
        }
        // Non-root SVG uses a clipped viewport in HTML. This also lets
        // the flex algorithm shrink it below its intrinsic width.
        if !node.root && tag == "svg" {
            self.visible_overflow = [false; 2];
            for axis in ["overflow.x", "overflow.y"] {
                self.layout
                    .insert(axis.into(), "ui::taffy::Overflow::Hidden".into());
            }
        }
        if !(editor || matches!(tag, "button" | "select")) {
            return;
        }
        let disabled = state & 8 != 0;
        self.size = Some(CONTROL_SIZE);
        self.line = None;
        self.weight = Some(400);
        self.italic = false;
        self.align = (tag == "button").then(|| "Center".to_owned());
        self.color = Some(0);
        self.text_alpha = None;
        self.white_space = None;
        self.wrap = false;
        self.families = if tag == "textarea" {
            vec!["NSimSun".into(), "monospace".into()]
        } else {
            vec!["Arial".into(), "sans-serif".into()]
        };
        if disabled {
            self.text_alpha = Some(0x1010104d);
        }
        if tag == "select" {
            return;
        }
        let button = tag == "button";
        self.themed_button = button;
        self.background = Some(if button { 0xefefef } else { 0xffffff });
        if disabled {
            if button {
                // Windows Chrome paints a solid disabled button face even though
                // its computed CSS background color is translucent.
                self.background = Some(0xeeeeee);
            } else {
                self.background = None;
                self.alpha = Some(0xefefef4d);
            }
        }
        self.border = ink(if disabled { "#d0d0d0" } else { "#767676" });
        // The native Chrome theme paints one border pixel and an inner inset.
        // Keep the full CSS width through cascade. Split it only after DPR snapping.
        let horizontal = if button { 6 } else { 2 };
        let (vertical, width) = if tag == "textarea" {
            (2, 1)
        } else {
            self.ua_inset = 15;
            (1, 2)
        };
        for (side, padding) in [
            ("left", horizontal),
            ("right", horizontal),
            ("top", vertical),
            ("bottom", vertical),
        ] {
            self.layout
                .insert(format!("padding.{side}"), format!("length({padding}.0)"));
            self.layout
                .insert(format!("border.{side}"), format!("length({width}.0)"));
        }
        // Button rounding belongs to the native appearance. An author
        // longhand must not inherit that rounding on the other corners.
        self.radii = [if button { 0. } else { 1. }; 4];
    }

    pub(super) fn finish_button(&mut self, state: usize, author_fill: bool, author_border: bool) {
        if self.themed_button {
            self.radii = [2.; 4];
            return;
        }
        let disabled = state & 8 != 0;
        if !author_fill {
            if disabled {
                self.background = None;
                self.alpha = Some(0xefefef4d);
            } else {
                self.background = Some(0xf0f0f0);
            }
        }
        if author_border {
            return;
        }
        // Without the native theme the UA border paints the full CSS
        // width. Its default outset becomes inset while pressed.
        self.ua_inset &= !15;
        let (leading, trailing) = if disabled {
            ("#cacaca4d", "#2121214d")
        } else if state & 2 != 0 {
            ("#545454", "#a8a8a8")
        } else {
            ("#a8a8a8", "#545454")
        };
        self.border = ink(leading);
        self.sides[1] = ink(trailing);
        self.sides[2] = self.sides[1].clone();
    }

    // Resolve the pair after longhands and shorthands have cascaded. With a
    // scrollable opposite axis CSS computes visible to auto, clip to hidden.
    pub(super) fn resolve_overflow_axes(&mut self) {
        let axes = ["overflow.x", "overflow.y"];
        for (i, name) in axes.into_iter().enumerate() {
            if !matches!(
                self.layout.get(axes[1 - i]).map(String::as_str),
                Some("ui::taffy::Overflow::Scroll" | "ui::taffy::Overflow::Hidden")
            ) {
                continue;
            }
            if self.visible_overflow[i] {
                self.visible_overflow[i] = false;
                self.scroll[i] = true;
                self.layout
                    .insert(name.into(), "ui::taffy::Overflow::Scroll".into());
            } else if self.layout.get(name).is_some_and(|v| v.ends_with("::Clip")) {
                self.layout
                    .insert(name.into(), "ui::taffy::Overflow::Hidden".into());
            }
        }
    }

    // A button in normal block flow participates in an inline line box. Ruvis
    // lays it out as a panel, so reserve the surrounding font's baseline strut
    // for the default Windows font pair. Flex and grid align their own items.
    pub(super) fn button_strut(&mut self, parent: &Style) {
        if !parent.block_container()
            || !parent.families.is_empty()
            || self.size != Some(CONTROL_SIZE)
            || self.line.is_some()
            || self.layout.contains_key("display")
            || self.layout.contains_key("position")
            || self.layout.contains_key("size.height")
            || self.layout.contains_key("margin.top")
        {
            return;
        }
        let em = parent.size.unwrap_or(16.);
        // Microsoft YaHei hhea ascent/descent and the Arial control baseline.
        let ascent = (em * 2167. / 2048.).round();
        let descent = (em * 536. / 2048.).round();
        let leading = parent
            .line
            .map_or(0., |h| ((h - ascent - descent) / 2.).floor());
        for (side, space) in [
            ("top", ascent + leading - 15.),
            ("bottom", descent + leading - 6.),
        ] {
            if space > 0. {
                self.layout
                    .entry(format!("margin.{side}"))
                    .or_insert_with(|| format!("length({space:?})"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style(tag: &str, css: &str, state: usize) -> Style {
        let component = ruvue_compiler::compile(
            &format!(r#"<template><window><{tag} class="item"/></window></template><style>.item {{ {css} }}</style>"#),
            std::path::Path::new("."),
        ).unwrap();
        let rules = component.styles.iter().collect::<Vec<_>>();
        Style::lower(&component.root.children[0], &rules, None, &[], state, 800.).unwrap()
    }

    #[test]
    fn control_inset_belongs_only_to_default_widths() {
        let initial = style("input", "", 0);
        assert_eq!(initial.ua_inset, 15);
        assert_eq!(initial.layout["border.left"], "length(2.0)");
        assert_eq!(initial.layout["padding.left"], "length(2.0)");
        assert_eq!(style("textarea", "", 0).ua_inset, 0);
        assert_eq!(style("button", "border-left-width:1px", 0).ua_inset, 7);
        assert_eq!(style("input", "border-width:2px", 0).ua_inset, 0);
        assert_eq!(
            style("input", "border:2px solid transparent", 0).ua_inset,
            0
        );
    }

    #[test]
    fn closed_single_select_clips_its_display_value_without_a_scrollport() {
        for css in [
            "",
            "appearance:none",
            "overflow:visible!important",
            "overflow:auto",
            "overflow-y:scroll",
        ] {
            let field = style("select", css, 0);
            assert_eq!(field.visible_overflow, [false; 2], "{css}");
            assert_eq!(field.scroll, [false; 2], "{css}");
            for axis in ["overflow.x", "overflow.y"] {
                assert_eq!(
                    field.layout.get(axis).map(String::as_str),
                    Some("ui::taffy::Overflow::Clip"),
                    "{css} {axis}"
                );
            }
        }
        assert_eq!(
            style("button", "overflow:visible", 0).visible_overflow,
            [true; 2]
        );
    }

    #[test]
    fn inline_svg_uses_a_clipped_viewport_unless_overridden() {
        let svg = style("svg", "width:16px;height:16px", 0);
        for axis in ["overflow.x", "overflow.y"] {
            assert_eq!(
                svg.layout.get(axis).map(String::as_str),
                Some("ui::taffy::Overflow::Hidden")
            );
        }
        let visible = style("svg", "overflow:visible", 0);
        assert_eq!(visible.visible_overflow, [true; 2]);
        assert_ne!(
            visible.layout.get("overflow.x"),
            svg.layout.get("overflow.x")
        );
    }

    #[test]
    fn semantic_boxes_do_not_clip_child_ink_by_default() {
        for tag in ["ul", "li", "section", "figure", "strong"] {
            let defaults = style(tag, "", 0);
            assert_eq!(defaults.visible_overflow, [true; 2], "{tag}");
            assert_eq!(defaults.layout["box_sizing"], "BoxSizing::ContentBox");
            let overridden = style(tag, "overflow:hidden;box-sizing:border-box", 0);
            assert_eq!(overridden.visible_overflow, [false; 2], "{tag}");
            assert_eq!(overridden.layout["box_sizing"], "BoxSizing::BorderBox");
        }
    }

    #[test]
    fn box_and_overflow_follow_the_cascade() {
        let div = style("div", "", 0);
        assert_eq!(div.layout["box_sizing"], "BoxSizing::ContentBox");
        assert_eq!(div.visible_overflow, [true, true]);
        let div = style(
            "div",
            "box-sizing:border-box; overflow:clip; overflow-x:visible",
            0,
        );
        assert_eq!(div.layout["box_sizing"], "BoxSizing::BorderBox");
        assert_eq!(div.visible_overflow, [true, false]);
        let div = style("div", "overflow:hidden; overflow-x:visible", 0);
        assert_eq!(div.visible_overflow, [false, false]);
        assert_eq!(div.scroll, [true, false]);
        let div = style("div", "overflow-x:auto; overflow-y:clip", 0);
        assert_eq!(div.layout["overflow.y"], "ui::taffy::Overflow::Hidden");
    }

    #[test]
    fn ellipsis_requires_clipping_on_the_inline_axis() {
        let visible = style("text", "white-space:nowrap; text-overflow:ellipsis", 0);
        assert!(visible.visible_overflow[0] && !visible.ellipsis);
        let hidden = style(
            "text",
            "white-space:nowrap; overflow:hidden; text-overflow:ellipsis",
            0,
        );
        assert!(!hidden.visible_overflow[0] && hidden.ellipsis);
        let overridden = style(
            "text",
            "white-space:nowrap; overflow:clip; overflow-x:visible; text-overflow:ellipsis",
            0,
        );
        assert!(!overridden.ellipsis);
    }

    #[test]
    fn buttons_center_text_unless_the_author_sets_alignment() {
        assert_eq!(style("button", "", 0).align.as_deref(), Some("Center"));
        assert_eq!(
            style("button", "text-align:start", 0).align.as_deref(),
            Some("Start")
        );
        assert_eq!(style("input", "", 0).align, None);
    }

    #[test]
    fn default_heading_floor_preserves_explicit_sizes() {
        assert_eq!(style("h6", "", 0).size, Some(12.));
        assert_eq!(style("h6", "font-size:10px", 0).size, Some(10.));
    }

    #[test]
    fn simple_text_retains_italic_and_underline() {
        let text = style("text", "font-style:italic; text-decoration:underline", 0);
        assert_eq!(text.runs.len(), 1);
        assert!(text.runs[0].4 && text.runs[0].5);
    }

    #[test]
    fn button_author_corners_leave_the_ua_frame_without_native_insets() {
        for css in [
            "border-radius:2px",
            "border-radius:0",
            "appearance:none",
            "border-top-left-radius:3px",
        ] {
            let normal = style("button", css, 0);
            assert!(!normal.themed_button, "{css}");
            assert_eq!(normal.ua_inset & 15, 0, "{css}");
            assert_eq!(normal.background, Some(0xf0f0f0));
            assert_eq!(normal.border, ink("#a8a8a8"));
            assert_eq!(normal.sides[1], ink("#545454"));
            assert_eq!(normal.sides[2], normal.sides[1]);
            assert_eq!(normal.layout["border.top"], "length(2.0)");
            let pressed = style("button", css, 2);
            assert_eq!(pressed.border, ink("#545454"));
            assert_eq!(pressed.sides[1], ink("#a8a8a8"));
            let disabled = style("button", css, 8);
            assert_eq!(disabled.alpha, Some(0xefefef4d));
            assert_eq!(disabled.border, ink("#cacaca4d"));
            assert_eq!(disabled.sides[1], ink("#2121214d"));
        }
        assert_eq!(
            style("button", "border-top-left-radius:3px", 0).radii,
            [3., 0., 0., 0.]
        );
        let explicit = style(
            "button",
            "border-radius:2px;background:#efefef;border:2px solid #767676",
            0,
        );
        assert_eq!(explicit.background, Some(0xefefef));
        assert_eq!(explicit.border, ink("#767676"));
        assert!(explicit.sides.iter().all(Option::is_none));
    }

    #[test]
    fn controls_keep_author_overrides_when_disabled() {
        let normal = style("button", "", 0);
        assert_eq!(normal.size, Some(CONTROL_SIZE));
        assert!(normal.themed_button);
        assert!(style("button", "width:120px", 8).themed_button);
        assert!(!style("button", "background:#eeeeee", 8).themed_button);
        assert!(!style("button", "border:1px solid #d0d0d0", 8).themed_button);
        assert_eq!(style("button", "", 8).text_alpha, Some(0x1010104d));
        assert_ne!(normal.background, style("button", "", 8).background);
        for state in [0, 8] {
            let button = style(
                "button",
                "border:0; padding:0; font-size:18px; color:#223344; background:#123456",
                state,
            );
            assert_eq!(button.size, Some(18.));
            assert_eq!(button.color, Some(0x223344));
            assert_eq!(button.background, Some(0x123456));
            assert_eq!(button.border, None);
            assert_eq!(button.layout["padding.left"], "length(0.0)");
        }
    }
}
