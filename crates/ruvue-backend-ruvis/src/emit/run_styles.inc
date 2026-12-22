let styles=paints.iter().map(|p|{
                let (families,background,strike,overline)=&p.6;
                ui::RunStyle {families:families.iter().map(|s|s.to_string()).collect(),
                    background:background.map(ui::Ink::Rgba),strike:*strike,overline:*overline}
            }).collect();
            scene.set_run_styles(handle,styles).map_err(|e|format!("Run styles: {e:?}"))?;
