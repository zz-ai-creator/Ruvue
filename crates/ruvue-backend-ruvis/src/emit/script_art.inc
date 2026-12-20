struct Art {
    host: Handle,
    camera: ui::Camera,
    world: Option<ui::Drawing>,
    ids: BTreeSet<u32>,
    paint: Vec<app::Paint>,
    context:Option<ui::Canvas2D>,
    depth:i32,
    viewport: Option<([u32; 2], f32)>,
}
fn canvas(size: [u32; 2], scale: f32, commands: &[app::Paint]) -> Result<ui::Canvas2D, ui::Error> {
    let mut c = ui::Canvas2D::recording(size[0], size[1])?;
    c.scale(scale, scale);
    for cmd in commands {paint(&mut c,cmd,scale)?}
    Ok(c)
}
fn paint(c:&mut ui::Canvas2D,cmd:&app::Paint,scale:f32)->Result<(),ui::Error>{
    use app::Paint::*;
    use ui::canvas::{Brush, FillRule};
        match cmd {
            Reset => {c.reset();c.scale(scale,scale);}
            ResetTransform => {c.reset_transform();c.scale(scale,scale);}
            SetTransform(m)|Transform(m)=>{
                if matches!(cmd,SetTransform(_)){c.reset_transform();c.scale(scale,scale);}
                let [a,b,d,e,x,y]=*m;
                c.transform(ui::Matrix::from_row(a,b,d,e,x,y))
            }
            SetLineDash(d)=>c.set_line_dash(d,0.)?,
            ArcTo(a,b,r)=>c.arc_to(*a,*b,*r)?,
            Ellipse(p,r,t,a,b,ccw)=>c.ellipse(*p,*r,*t,*a,*b,*ccw)?,
            RoundRect(b,r)=>c.round_rect(*b,*r)?,
            Save => c.save(),
            Restore => c.restore(),
            Translate([x, y]) => c.translate(*x, *y),
            Scale([x, y]) => c.scale(*x, *y),
            Rotate(r) => c.rotate(*r),
            Alpha(a) => c.state.alpha = *a,
            FillColor(rgba) => c.state.fill = Brush::Solid(*rgba),
            StrokeColor(rgba) => c.state.stroke = Brush::Solid(*rgba),
            LineWidth(w) => c.state.line.width = *w,
            FillRect(r) => c.fill_rect(*r),
            StrokeRect(r) => c.stroke_rect(*r),
            ClearRect(r) => c.clear_rect(*r),
            Begin => c.begin_path(),
            Close => c.close_path(),
            Move([x, y]) => c.move_to(*x, *y),
            Line([x, y]) => c.line_to(*x, *y),
            Rect(r) => c.rect(*r),
            Arc(p, r, a, b, ccw) => c.arc(*p, *r, *a, *b, *ccw)?,
            Quadratic(a, b) => c.quadratic_curve_to(*a, *b),
            Cubic(a, b, d) => c.bezier_curve_to(*a, *b, *d),
            Fill => c.fill(FillRule::Winding),
            Stroke => c.stroke(),
            Clip => c.clip(FillRule::Winding),
            FillText(t, p) => c.fill_text(t, *p),
            StrokeText(t, p) => c.stroke_text(t, *p),
        }
    Ok(())
}
impl Art {
    fn sync(&mut self, s: &mut Scene) -> Result<Option<Data>, String> {
        let err = |e| format!("{e:?}");
        if self.context.is_some(){return Ok(None)}
        if s.properties(self.host).is_err() {
            return Ok(None);
        }
        s.resolved_width(self.host).map_err(err)?;
        let Some([_, _, w, h]) = s.layout_bounds(self.host).map_err(err)? else {
            return Ok(None);
        };
        let scale = s.physical_size()[0] as f32 / s.logical_size()[0];
        let size = [w, h].map(|n| (n * scale).ceil() as u32);
        if size.contains(&0) || self.viewport == Some((size, scale)) {
            return Ok(None);
        }
        let data = if let Some(world) = &mut self.world {
            let Some(f) = world
                .sync_viewport(s, self.host, self.camera)
                .map_err(err)?
            else {
                return Ok(None);
            };
            payload!({"vectorTiles":f.vector_tiles,"bitmapTiles":f.bitmap_tiles})
        } else {
            let c = canvas(size, scale, &self.paint).map_err(err)?;
            match c.sync(s, self.host).map_err(err)? {
                ui::canvas::CanvasSubmission::Paths(n) => payload!({"paths":n}),
                ui::canvas::CanvasSubmission::Bitmap => payload!({"bitmap":true}),
            }
        };
        self.viewport = Some((size, scale));
        Ok(Some(data))
    }
}
fn art(
    s: &mut Scene,
    h: Handle,
    slot: &mut Slot,
    spec: &Template,
    op: NativeOp,
) -> Option<(R, bool)> {
    use app::Draw::*;
    let drawing = matches!(op, NativeOp::Drawing(_));
    if spec.graphics.is_some() || spec.source_tag != if drawing { "drawing" } else { "canvas" } {
        return None;
    }
    let a=art_slot(s,h,slot,drawing)?;
    if a.context.is_some(){return None}
    let mut results = vec![];
    let mut dirty = false;
    if let NativeOp::Canvas(commands) = op {
        a.paint = commands;
        dirty = true;
    } else if let NativeOp::Drawing(commands) = op {
        let world = a.world.as_mut()?;
        for cmd in commands {
            match cmd {
                Hit(p) => results.push(payload!(world.hit(p))),
                Project(p) => results.push(payload!(a.camera.project(p))),
                Unproject(p) => results.push(payload!(a.camera.unproject(p))),
                Export(r, scale) => {
                    let image = world.export(r, scale, 0).ok()?;
                    results.push(payload!({"size":image.size(),"png":image.png().ok()?}));
                }
                Pan(p) => {
                    a.camera.pan(p).ok()?;
                    dirty = true
                }
                ZoomAt(p, z) => {
                    a.camera.zoom_at(p, z).ok()?;
                    dirty = true
                }
                Remove(id) => {
                    world.remove(id.into());
                    a.ids.remove(&id);
                    dirty = true
                }
                Clear => {
                    for id in std::mem::take(&mut a.ids) {
                        world.remove(id.into());
                    }
                    dirty = true
                }
                Rect(id, _, rgb) | Polygon(id, _, rgb) => {
                    let mut path = ui::canvas::PathBuilder::new();
                    let points = match cmd {
                        Rect(_, [x, y, w, h], _) => {
                            vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h]]
                        }
                        Polygon(_, p, _) => p,
                        _ => unreachable!(),
                    };
                    path.move_to(points[0][0], points[0][1]);
                    for [x, y] in &points[1..] {
                        path.line_to(*x, *y);
                    }
                    path.close();
                    let v = ui::Vector::path(
                        path.finish()?,
                        Some((ui::Ink::Rgb(rgb), ui::canvas::FillRule::Winding)),
                        None,
                    )
                    .ok()?;
                    world.set(id.into(), ui::Graphic::new(v)).ok()?;
                    a.ids.insert(id);
                    dirty = true;
                }
            }
        }
    }
    if dirty {
        a.viewport = None;
    }
    let submission = a.sync(s).ok()?;
    Some((
        R::Data(payload!({"submission":submission,"results":results,"count":a.ids.len()})),
        dirty,
    ))
}

fn art_slot<'a>(s:&mut Scene,h:Handle,slot:&'a mut Slot,drawing:bool)->Option<&'a mut Art>{
    if slot.art.is_none() {
        let mut layout = Style {
            size: Size {
                width: percent(1.),
                height: percent(1.),
            },
            flex_shrink: 0.,
            ..Default::default()
        };
        layout.overflow.x = ui::taffy::Overflow::Hidden;
        layout.overflow.y = ui::taffy::Overflow::Hidden;
        let host = s.append(h, layout, Visual::Empty).ok()?;
        slot.art = Some(Art {
            host,
            camera: Default::default(),
            world: drawing.then(ui::Drawing::new),
            ids: BTreeSet::new(),
            paint: vec![],context:None,depth:0,
            viewport: None,
        });
    }
    slot.art.as_mut()
}
impl Ports{
    pub(super) fn canvas_state(&self,instance:u64,op:app::WebOp)->Option<app::WebValue>{
        use app::{WebOp as W,WebValue as V};
        let state=&self.slots.get(&instance)?.art.as_ref()?.context.as_ref()?.state;
        let brush=match op{
            W::GlobalAlpha=>return Some(V::Number(state.alpha.into())),
            W::LineWidth=>return Some(V::Number(state.line.width.into())),
            W::FillStyle=>&state.fill,
            W::StrokeStyle=>&state.stroke,
            _=>return None
        };
        if let ui::canvas::Brush::Solid([r,g,b,_])=brush{Some(V::Text(format!("#{r:02x}{g:02x}{b:02x}")))}else{None}
    }
    pub(super) fn context(&mut self,s:&mut Scene,h:Handle,instance:u64,cmd:Option<app::Paint>)->Option<()>{
        let slot=self.slots.entry(instance).or_default();
        if slot.art.is_none(){
            let [_,_,w,height]=s.layout_bounds(h).ok()??;
            let canvas=ui::Canvas2D::new(w.round() as u32,height.round() as u32).ok()?;
            art_slot(s,h,slot,false)?.context=Some(canvas);
        }
        let a=slot.art.as_mut()?;
        let c=a.context.as_mut()?;
        if let Some(cmd)=cmd{
            let mut depth=a.depth;
            if matches!(cmd,app::Paint::Restore)&&depth==0{return Some(())}
            if !cmd.validate(&mut depth,&mut 0){return None}
            paint(c,&cmd,1.).ok()?;
            a.depth=depth;
            if matches!(cmd,app::Paint::Reset|app::Paint::FillRect(_)|app::Paint::StrokeRect(_)|app::Paint::ClearRect(_)|app::Paint::Fill|app::Paint::Stroke|app::Paint::FillText(..)|app::Paint::StrokeText(..)){
                c.sync(s,a.host).ok()?;
            }
        }
        Some(())
    }
}
