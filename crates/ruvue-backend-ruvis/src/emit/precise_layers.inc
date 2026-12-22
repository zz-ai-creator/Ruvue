if css_hard_stops || old.and_then(|o| o.layers.as_ref()).is_some_and(needs_precise) {
    fn precise(fill:ui::LayerFill)->Result<ui::PreciseFill,String>{
        let stops=fill.stops.into_iter().map(|(at,ink)|{
            let ui::Ink::Rgba(c)=ink else {return Err("Expected a resolved CSS gradient color".to_owned())};
            Ok((at,c.to_be_bytes().map(|x|f32::from(x)/255.)))
        }).collect::<Result<Vec<_>,String>>()?;
        Ok(ui::PreciseFill{field:fill.field,stops,repeat:false})
    }
    let value=if let Some(s)=layers.as_mut().filter(|_|css_hard_stops) {
        // Precise backgrounds paint above ordinary backgrounds. Move the
        // entire suffix to preserve CSS stacking order, including soft ramps.
        let backgrounds=if let Some(index)=s.backgrounds.iter().position(hard) {
            s.backgrounds.drain(index..).map(precise).collect::<Result<Vec<_>,_>>()?
        } else {Vec::new()};
        let mask=if s.mask.as_ref().is_some_and(hard) {s.mask.take().map(precise).transpose()?} else {None};
        Some(ui::PreciseLayers{backgrounds,mask})
    } else {None};
    scene.set_precise_layers(h,value).map_err(|e|format!("CSS gradient: {e:?}"))?;
}
