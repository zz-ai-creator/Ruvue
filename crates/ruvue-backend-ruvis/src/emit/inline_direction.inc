if t.inline_rtl[variant] {
                let (size,weight,text)=(t.editor_style)(variant);
                scene.set_inline_context(h,Some(ui::InlineStyle{size,weight,text})).map_err(|e|format!("Inline context: {e:?}"))?;
                scene.set_inline_direction(h,Some(ui::InlineDirection::Rtl)).map_err(|e|format!("Inline direction: {e:?}"))?;
            } else if prev.is_some() {
                scene.set_inline_direction(h,None).map_err(|e|format!("Inline direction reset: {e:?}"))?;
                scene.set_inline_context(h,None).map_err(|e|format!("Inline context reset: {e:?}"))?;
            }
