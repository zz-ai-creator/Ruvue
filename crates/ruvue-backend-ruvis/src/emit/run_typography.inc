let typefaces=paints.iter().map(|p|{
                let (spacing,features,variations)=&p.7;
                ui::Typography {letter_spacing:*spacing,features:features.to_vec(),variations:variations.to_vec()}
            }).collect();
            scene.set_run_typography(handle,typefaces).map_err(|e|format!("Run typography: {e:?}"))?;
