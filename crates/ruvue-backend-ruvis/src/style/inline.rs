use super::*;

impl Style {
    fn block_defaults(&mut self) {
        self.layout
            .insert("display".into(), "Display::Block".into());
    }
    pub(super) fn element_defaults(&mut self, n: &UiNode) {
        // Browser line boxes may paint ink outside their advance and line height.
        // Apply this before the cascade so explicit clip/scroll still takes priority.
        if !n.inline_children.is_empty()
            || matches!(
                n.source_tag.as_str(),
                "p" | "a" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6"
            )
        {
            self.visible_overflow = [true; 2];
        }
        if n.source_tag != "div" && ruvue_compiler::elements::layout_tag(&n.source_tag) == "div" {
            self.block_defaults();
            if n.source_tag == "address" {
                self.italic = true;
            }
            return;
        }
        let scale = match n.source_tag.as_str() {
            "em" | "i" | "cite" | "var" | "dfn" => {
                self.italic = true;
                return;
            }
            "u" | "ins" => {
                self.underline = true;
                return;
            }
            "small" => {
                self.size = Some(self.size.unwrap_or(16.) * 5. / 6.);
                return;
            }
            "strong" | "b" => {
                self.weight = Some(700);
                return;
            }
            "a" => {
                self.color = Some(0x0000ee);
                self.text_alpha = None;
                self.underline = true;
                return;
            }
            "hr" => {
                self.block_defaults();
                // The user-agent inset rule has dark top/left and light bottom/right edges.
                self.border = Some("ui::Ink::Rgb(10132122)".into());
                let light = Some("ui::Ink::Rgb(15658734)".into());
                self.sides = [None, light.clone(), light, None];
                for side in ["top", "right", "bottom", "left"] {
                    self.layout
                        .insert(format!("border.{side}"), "length(1.0)".into());
                }
                for side in ["left", "right"] {
                    self.layout
                        .insert(format!("margin.{side}"), "auto()".into());
                }
                return;
            }
            "p" => {
                self.block_defaults();
                return;
            }
            "h1" => 2.0,
            "h2" => 1.5,
            "h3" => 1.17,
            "h4" => 1.0,
            "h5" => 0.83,
            "h6" => 0.67,
            _ => return,
        };
        self.block_defaults();
        self.size = Some(self.size.unwrap_or(16.) * scale);
        self.weight = Some(700);
    }
    pub(super) fn finish_document_style(&mut self, n: &UiNode) {
        if matches!(
            n.source_tag.as_str(),
            "blockquote" | "figure" | "dd" | "ol" | "ul"
        ) {
            let side = if matches!(n.source_tag.as_str(), "ol" | "ul") {
                "padding"
            } else {
                "margin"
            };
            let start = if self
                .layout
                .get("direction")
                .is_some_and(|x| x.ends_with("Rtl"))
            {
                "right"
            } else {
                "left"
            };
            for edge in ["left", "right"] {
                if edge == start || matches!(n.source_tag.as_str(), "blockquote" | "figure") {
                    self.layout
                        .entry(format!("{side}.{edge}"))
                        .or_insert_with(|| "length(40.0)".into());
                }
            }
        }
        let em = match n.source_tag.as_str() {
            "blockquote" | "figure" | "dl" | "ul" | "ol" => 1.0,
            "hr" => 0.5,
            "p" | "h3" => 1.0,
            "h1" => 0.67,
            "h2" => 0.83,
            "h4" => 1.33,
            "h5" => 1.67,
            "h6" => 2.33,
            _ => return,
        };
        let margin = em * self.size.unwrap_or(16.);
        for side in ["top", "bottom"] {
            self.layout
                .entry(format!("margin.{side}"))
                .or_insert_with(|| format!("length({margin:?})"));
        }
    }
    pub(super) fn run_paints(
        &self,
        nodes: &[UiNode],
        rules: &[&StyleRule],
        state: usize,
        viewport: super::Viewport,
        paints: &mut Vec<RunPaint>,
    ) -> Result<(), Error> {
        for n in nodes {
            if n.tag == "span" {
                let span = Self::lower(n, rules, Some(self), &[], state, viewport)?;
                span.run_paints(&n.children, rules, state, viewport, paints)?;
            } else {
                paints.push((
                    self.size.unwrap_or(16.),
                    self.weight.unwrap_or(400),
                    self.text_alpha.or(self.color).unwrap_or(0x000000),
                    self.text_alpha.is_some(),
                    self.italic,
                    self.underline,
                ));
            }
        }
        Ok(())
    }
}
