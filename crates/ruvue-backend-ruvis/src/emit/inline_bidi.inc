let code=t.inline_bidi[variant];
            if code!=0 || prev.is_some(){
                let dir=if code%2==0{ui::InlineDirection::Rtl}else{ui::InlineDirection::Ltr};
                let mode=match code{
                    0=>None,
                    1|2=>Some(ui::InlineBidi::Isolate(dir)),
                    3|4=>Some(ui::InlineBidi::Override(dir)),
                    5|6=>Some(ui::InlineBidi::IsolateOverride(dir)),
                    _=>return Err("Invalid inline bidi".into()),
                };
                scene.set_inline_bidi(h,mode).map_err(|e|format!("Inline bidi: {e:?}"))?;
            }
