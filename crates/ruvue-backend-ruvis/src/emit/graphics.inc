// Scene objects never leave the UI thread. A drawing owns only the children of
// its dedicated inner viewport. Decorations and padding stay on the outer box.
struct NativeGraphic {
    host: Handle,
    revision: String,
    frame: ruvue_runtime::graphics::Frame,
    world: Option<ui::Drawing>,
    camera: ui::Camera,
    submitted: Option<([f32; 2], f32)>,
}

fn graphic_error(e: ui::Error) -> String { format!("Native graphics: {e:?}") }

impl Live {
    fn pick_graphic(&self, scene: &Scene, key: &Key, host: Handle, point: [i32;2]) -> Option<Vec<Value>> {
        let graphic = self.graphics.get(key)?;
        if graphic.host != host || self.mounted.get(key)?.disabled { return None; }
        let (event, _) = self.specs[key.0].pick?;
        let world = graphic.world.as_ref()?;
        let units = scene.logical_size()[0] / scene.physical_size()[0] as f32;
        let [x,y] = world.viewport_point(scene,point.map(|v| v as f32 * units))?;
        let id = world.hit([x,y])?;
        Some(vec![Value::String(event.into()),Value::String(key.1.clone()),
            Value::String(id.to_string()),Value::Number(x.into()),Value::Number(y.into())])
    }
    fn remove_graphics(&mut self, scene: &mut Scene, remove: impl Fn(&Key)->bool) -> Result<(), String> {
        let gone = self.graphics.keys().filter(|key| remove(key)).cloned().collect::<Vec<_>>();
        for key in gone {
            if let Some(mut item) = self.graphics.remove(&key)
                && let Some(world) = &mut item.world {
                world.detach(scene).map_err(graphic_error)?;
            }
        }
        Ok(())
    }

    fn bind_graphic(&mut self, scene: &mut Scene, model: &Model, key: &Key, parent: Handle,
                    drawing: bool, revision: &str) -> Result<(), String> {
        use ruvue_runtime::graphics::Frame;
        if self.graphics.get(key).is_some_and(|g| g.revision == revision) { return Ok(()); }
        // A faster worker may already have retired this publication. Never
        // substitute an unrelated frame for a dropped revision.
        let Some(frame) = model.graphics.resolve(revision) else { return Ok(()) };
        if drawing != matches!(frame, Frame::Drawing { .. }) {
            return Err("Mismatched graphics source".into());
        }
        let graphic = match self.graphics.entry(key.clone()) {
            std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::btree_map::Entry::Vacant(e) => {
                let mut layout = Style {
                    size: Size { width: percent(1.), height: percent(1.) },
                    flex_shrink: 0.,
                    ..Default::default()
                };
                layout.overflow.x = ui::taffy::Overflow::Hidden;
                layout.overflow.y = ui::taffy::Overflow::Hidden;
                let host = scene.append(parent, layout, Visual::Empty).map_err(graphic_error)?;
                if let Some((_,label)) = self.specs[key.0].pick {
                    scene.control(host, label, Role::ScrollArea).map_err(graphic_error)?;
                    scene.set_tab_stop(host, false).map_err(graphic_error)?;
                    let queue = self.keys.clone();
                    let owner = key.clone();
                    scene.on_gesture(host, move |target, gesture| {
                        if target == host && let ui::Gesture::Double(x,y) = gesture {
                            queue.borrow_mut().push(RoutedCall::Pick(owner.clone(), host, [*x,*y]));
                            return true;
                        }
                        false
                    }).map_err(graphic_error)?;
                }
                e.insert(NativeGraphic {
                    host, revision: String::new(), frame: frame.clone(),
                    world: drawing.then(ui::Drawing::new), camera: ui::Camera::default(), submitted: None,
                })
            }
        };
        if let (Some(world), Frame::Drawing { shapes, offset, zoom }) = (&mut graphic.world, &frame) {
            let mut camera = ui::Camera::default();
            camera.zoom_at([0., 0.], *zoom).map_err(graphic_error)?;
            camera.pan(*offset).map_err(graphic_error)?;
            graphic.camera = camera;
            let Frame::Drawing { shapes: old, .. } = &graphic.frame else { unreachable!() };
            let first = graphic.revision.is_empty();
            if first || !std::sync::Arc::ptr_eq(shapes, old) {
                for id in old.keys().filter(|id| !shapes.contains_key(id)) { world.remove(*id); }
                for (&id, path) in shapes.iter() {
                    if !first && old.get(&id) == Some(path) { continue; }
                    let mut b = ui::canvas::PathBuilder::new();
                    let [x,y] = path.points()[0];
                    b.move_to(x,y);
                    for &[x,y] in &path.points()[1..] { b.line_to(x,y); }
                    b.close();
                    let vector = ui::Vector::path(b.finish().ok_or("Invalid drawing path")?,
                        Some((ui::Ink::Rgb(path.rgb()),ui::canvas::FillRule::Winding)),None)
                        .map_err(graphic_error)?;
                    world.set(id,ui::Graphic::new(vector)).map_err(graphic_error)?;
                }
            }
        }
        graphic.frame = frame;
        graphic.revision = revision.into();
        graphic.submitted = None;
        Ok(())
    }

    fn sync_graphics(&mut self, scene: &mut Scene) -> Result<(), String> {
        use ruvue_runtime::graphics::Frame;
        if self.graphics.is_empty() { return Ok(()); }
        let scale = scene.physical_size()[0] as f32 / scene.logical_size()[0];
        for g in self.graphics.values_mut() {
            // Layout can advance independently of model patches (CSS transitions,
            // native resize or a scale change at constant logical size).
            scene.resolved_width(g.host).map_err(graphic_error)?;
            let Some([_,_,w,h]) = scene.layout_bounds(g.host).map_err(graphic_error)? else {continue};
            let viewport = ([w,h],scale);
            if w <= 0. || h <= 0. || g.submitted == Some(viewport) { continue; }
            if let Some(world) = &mut g.world {
                let frame = world.sync_viewport(scene, g.host, g.camera).map_err(graphic_error)?;
                if let Some(f) = &frame && f.frame.tiles != 0 && std::env::var_os("RUVUE_GRAPHICS_TRACE").is_some() {
                    eprintln!("drawing paths={} bitmap={}",f.vector_tiles,f.bitmap_tiles);
                }
                if frame.is_some() { g.submitted = Some(viewport); }
                continue;
            }
            let size = [w,h].map(|s| (s * scale).ceil() as u32);
            if size.contains(&0) { continue; }
            let Frame::Canvas(paths) = &g.frame else { unreachable!() };
            let mut c = ui::Canvas2D::recording(size[0],size[1]).map_err(graphic_error)?;
            c.scale(scale, scale);
            for path in paths.iter() {
                let [_,r,g,b] = path.rgb().to_be_bytes();
                c.state.fill = ui::canvas::Brush::Solid([r,g,b,255]);
                c.begin_path();
                let [x,y] = path.points()[0];
                c.move_to(x,y);
                for &[x,y] in &path.points()[1..] { c.line_to(x,y); }
                c.close_path();
                c.fill(ui::canvas::FillRule::Winding);
            }
            let submission = c.sync(scene,g.host).map_err(graphic_error)?;
            if std::env::var_os("RUVUE_GRAPHICS_TRACE").is_some() {
                eprintln!("canvas {submission:?}");
            }
            g.submitted = Some(viewport);
        }
        Ok(())
    }
}
