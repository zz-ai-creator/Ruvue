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
            let token = read(source)?;
            let id = token.parse::<u64>().map_err(|_|"Expected a SurfaceSource")?;
            if !seen.insert(id) { return Err("Use one SurfaceSource per mounted surface".into()); }
            let Some(lease) = model.graphics.surface(id)
                else {return Err("Expired or mismatched SurfaceSource".into())};
            let (resource,intrinsic)=lease.resource();
            if !resource.is_bitmap() { self.validate_window_surface(key)?; }
            let size = if width.is_empty() { intrinsic } else {
                let dimension = |s| read(s)?.parse::<f32>().map_err(|_|String::from("Invalid surface dimension"));
                Some([dimension(width)?, dimension(height)?])
            };
            let style = styles[m.variant];
            bindings.insert(key.clone(), ((m.instance,id),lease,size,style));
        }
        // Unsubscribe before rebinding. Two views may swap sources in the same frame.
        let err = |e|format!("Surface: {e:?}");
        for (key, (old,_)) in &self.surface_ids {
            if bindings.get(key).is_some_and(|b| &b.0 == old) { continue; }
            let bitmap = self.bitmap_readers.remove(key).is_some();
            if let Some(m) = self.mounted.get(key).filter(|m|m.instance == old.0) {
                if bitmap { scene.set_surface_bitmap(m.handle,None).map_err(err)?; }
                else { scene.set_surface(m.handle,None).map_err(err)?; }
                scene.set_surface_intrinsic(m.handle,None).map_err(err)?;
            }
        }
        self.surface_ids.retain(|k,v| bindings.get(k).is_some_and(|b| b.0 == v.0));
        for (key,(identity,lease,size,(fit,pos,radius,ratio))) in bindings {
            let h = self.mounted[&key].handle;
            scene.set_surface_intrinsic(h,size).map_err(err)?;
            scene.set_image_fit(h,fit).map_err(err)?;
            scene.set_image_position(h,pos).map_err(err)?;
            if ratio { scene.set_clip_radius_ratio(h,radius) } else { scene.set_clip_radius(h,radius) }.map_err(err)?;
            if self.surface_ids.contains_key(&key) { continue; }
            // The isolated reload probe has no presentation port. Validate geometry only.
            let Some(port)=model.surface_port.as_ref().cloned() else {continue};
            let resource=lease.resource().0.clone();
            if resource.is_bitmap() {
                let reader = resource.subscribe(move || port.notify())?;
                self.bitmap_readers.insert(key.clone(),reader);
            } else {
                let surface = ui::Surface::new(move |target| {
                    resource.dispatch(target.map(|t| ruvue_runtime::surface::SurfaceTarget::new(WindowPresentation(t))));
                });
                scene.set_surface(h,Some(surface)).map_err(err)?;
            }
            self.surface_ids.insert(key,(identity,lease));
        }
