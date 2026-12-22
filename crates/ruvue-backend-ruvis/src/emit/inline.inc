for (handle, sections, paints) in styled_text {
            if !paints.is_empty() && sections.len()!=paints.len(){return Err("Inline section/style mismatch".into());}
            // Ruvis indexes both style tables by source run, including empty bindings.
            let runs=sections.into_iter().zip(paints).map(|(text,p)|{
                let (size,weight,color,alpha,italic,underline,..)=*p;
                let ink=if alpha {ui::Ink::Rgba(color)} else {ui::Ink::Rgb(color)};
                ui::TextRun {text,size,weight,ink,italic,underline}
            }).collect();
            scene.set_text_runs(handle,runs).map_err(|e|format!("Inline text: {e:?}"))?;
            // @run_styles
            // @run_typography
            // @run_paragraphs
        }
