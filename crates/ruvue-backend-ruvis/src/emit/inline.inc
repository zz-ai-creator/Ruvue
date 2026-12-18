for (handle, sections, paints) in styled_text {
            let runs=sections.into_iter().zip(paints).filter_map(|(text,&(size,weight,color,alpha,italic,underline))| {
                if text.is_empty() { return None; }
                let ink=if alpha {ui::Ink::Rgba(color)} else {ui::Ink::Rgb(color)};
                Some(ui::TextRun {text,size,weight,ink,italic,underline})
            }).collect();
            scene.set_text_runs(handle,runs).map_err(|e|format!("Inline text: {e:?}"))?;
        }