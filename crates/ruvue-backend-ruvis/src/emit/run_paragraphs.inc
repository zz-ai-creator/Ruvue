let paragraphs=paints.iter().map(|p|{
                let (language,paragraph)=p.8;
                Ok::<_,String>(ui::RunParagraph{language:language.map(str::to_owned),paragraph:paragraph.map(decode_paragraph).transpose()?})
            }).collect::<Result<Vec<_>,_>>()?;
            scene.set_run_paragraphs(handle,paragraphs).map_err(|e|format!("Inline paragraph: {e:?}"))?;
