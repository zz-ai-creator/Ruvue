if is_text_visual || t.editor.is_some() {
                if let Some(p)=t.paragraph[variant]{
                    scene.set_paragraph_style(h,decode_paragraph(p)?).map_err(|e|format!("Paragraph: {e:?}"))?;
                } else {scene.clear_paragraph_style(h).map_err(|e|format!("Paragraph reset: {e:?}"))?;}
            }
