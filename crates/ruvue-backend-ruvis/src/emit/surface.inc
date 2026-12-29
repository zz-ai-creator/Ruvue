        let mut bindings = BTreeMap::new();
        let mut seen = BTreeSet::new();
        for (key, m) in self.mounted.iter() {
            let ([source, width, height], styles) = match key.0 {
                // @surface_arms
                _ => continue,
            };
            let read = |field: &'static str| -> Result<&str, String> {
                if let Some(n) = field.strip_prefix('=') { return Ok(n); }
                model.fields.get(field).map(String::as_str)
                    .ok_or_else(||format!("Unknown surface field {field}"))
            };
            let id = read(source)?.parse::<usize>().map_err(|_|"Expected a SurfaceSource")?;
            if id == 0 { continue; }
            if !seen.insert(id) { return Err("Use one SurfaceSource per mounted surface".into()); }
            let port = model.surface_port.as_ref().ok_or("Surface requires a native session")?;
            let resource = port.get::<ruvue_runtime::surface::SurfaceSource>(id)?;
            if !resource.is_bitmap() && !resource.is_texture() { self.validate_window_surface(key)?; }
            let size = if width.is_empty() { resource.intrinsic() } else {
                let dimension = |s| read(s)?.parse::<f32>().map_err(|_|String::from("Invalid surface dimension"));
                Some([dimension(width)?, dimension(height)?])
            };
            let style = styles[m.variant];
            bindings.insert(key.clone(), ((m.instance,id),resource,size,style));
        }
        // Unsubscribe before rebinding. Two views may swap sources in the same frame.
        let err = |e|format!("Surface: {e:?}");
        for (key, old) in &self.surface_ids {
            if bindings.get(key).is_some_and(|b| &b.0 == old) { continue; }
            let texture = self.texture_keys.remove(key);
            let bitmap = self.bitmap_readers.remove(key).is_some();
            if let Some(m) = self.mounted.get(key).filter(|m|m.instance == old.0) {
                if texture {
                    #[cfg(all(windows,feature="texture-d3d11",not(feature="texture-tree")))]
                    scene.set_surface_texture(m.handle,None).map_err(err)?;
                } else if bitmap { scene.set_surface_bitmap(m.handle,None).map_err(err)?; }
                else { scene.set_surface(m.handle,None).map_err(err)?; }
                scene.set_surface_intrinsic(m.handle,None).map_err(err)?;
            }
        }
        self.surface_ids.retain(|k,v| bindings.get(k).is_some_and(|b| b.0 == *v));
        for (key,(identity,resource,size,(fit,pos,radius,ratio))) in bindings {
            let h = self.mounted[&key].handle;
            scene.set_surface_intrinsic(h,size).map_err(err)?;
            scene.set_image_fit(h,fit).map_err(err)?;
            scene.set_image_position(h,pos).map_err(err)?;
            if ratio { scene.set_clip_radius_ratio(h,radius) } else { scene.set_clip_radius(h,radius) }.map_err(err)?;
            if self.surface_ids.contains_key(&key) { continue; }
            if resource.is_texture() {
                #[cfg(all(windows,feature="texture-d3d11",not(feature="texture-tree"),feature="gles"))]
                {
                    let port=model.surface_port.as_ref().unwrap().clone();
                    let binding=resource.attach_texture(move||{
                        if let Ok(wake)=port.context::<ruvis::desktop::Wake>().window(){wake.request_redraw();}
                    })?;
                    scene.set_surface_texture(h,Some(texture_adapter(binding))).map_err(err)?;
                }
                #[cfg(not(any(feature="texture-tree",all(windows,feature="texture-d3d11",feature="gles"))))]
                return Err("Texture pixels unavailable. Use a Windows GLES desktop host with texture-d3d11".into());
                #[cfg(any(feature="texture-tree",all(windows,feature="texture-d3d11",feature="gles")))]
                self.texture_keys.insert(key.clone());
            } else if resource.is_bitmap() {
                let port = model.surface_port.as_ref().unwrap().clone();
                let reader = resource.subscribe(move || {
                    if let Ok(wake) = port.context::<ruvis::desktop::Wake>().window() {
                        wake.request_redraw();
                    }
                })?;
                self.bitmap_readers.insert(key.clone(),reader);
            } else {
                let surface = ui::Surface::new(move |target| {
                    resource.dispatch(target.map(|t| ruvue_runtime::surface::SurfaceTarget::new(WindowPresentation(t))));
                });
                scene.set_surface(h,Some(surface)).map_err(err)?;
            }
            self.surface_ids.insert(key,identity);
        }
