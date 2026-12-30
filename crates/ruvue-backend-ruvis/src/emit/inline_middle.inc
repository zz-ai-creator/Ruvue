if t.inline_middle[variant] || prev.is_some() {
                let align=if t.inline_middle[variant]{ui::InlineAlignment::Middle}else{ui::InlineAlignment::Baseline};
                scene.set_inline_alignment(h,align).map_err(|e|format!("Inline vertical alignment: {e:?}"))?;
            }
