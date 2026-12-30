struct Art {
    host: Handle,
    camera: ui::Camera,
    world: Option<ui::Drawing>,
    ids: BTreeSet<u32>,
    paint: Vec<app::Paint>,
    context:Option<ui::Canvas2D>,
    // Ruvis keeps only normalized, opaque dash data. Retain the Web values across save/restore.
    dash:(Vec<f32>,f32),
    gradients:Vec<(ui::canvas::Gradient,usize)>,
    brushes:[Option<u32>;2],
    saved:Vec<((Vec<f32>,f32),[Option<u32>;2])>,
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
            FillEvenOdd => c.fill(FillRule::EvenOdd),
            ClipEvenOdd => c.clip(FillRule::EvenOdd),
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
            paint: vec![],context:None,dash:Default::default(),gradients:vec![],brushes:[None;2],saved:vec![],
            viewport: None,
        });
    }
    slot.art.as_mut()
}
fn update_gradients(c:&mut ui::Canvas2D,ids:[Option<u32>;2],gradients:&[(ui::canvas::Gradient,usize)]){
    for (brush,id) in [&mut c.state.fill,&mut c.state.stroke].into_iter().zip(ids){
        if let Some(id)=id{*brush=ui::canvas::Brush::Gradient(gradients[id as usize].0.clone())}
    }
}
impl Ports{
    pub(super) fn paint_path(&mut self,scene:&mut Scene,instance:u64,path:&ui::canvas::Path,cmd:app::Paint)->Option<()>{
        use app::Paint::*;
        use ui::canvas::FillRule::*;
        let art=self.slots.get_mut(&instance)?.art.as_mut()?;
        let c=art.context.as_mut()?;
        match cmd{
            Fill=>c.fill_path(path,Winding),
            FillEvenOdd=>c.fill_path(path,EvenOdd),
            Stroke=>c.stroke_path(path),
            Clip=>c.clip_path(path,Winding),
            ClipEvenOdd=>c.clip_path(path,EvenOdd),
            _=>return None
        }
        c.sync(scene,art.host).ok()?;Some(())
    }
    pub(super) fn canvas_operation(&mut self,scene:&mut Scene,instance:u64,op:app::WebOp)->Option<app::WebValue>{
        use app::{WebOp as W,WebValue as V};
        let image=if let W::DrawImage(id,..)=&op{
            Some(self.slots.get(id)?.art.as_ref()?.context.as_ref()?.snapshot())
        }else{None};
        let art=self.slots.get_mut(&instance)?.art.as_mut()?;
        let c=art.context.as_mut()?;
        let point=|p:[f32;2]|p.iter().all(|f|f.is_finite());
        Some(match op{
            W::LineCap=>V::LineCap(match c.state.line.line_cap{ui::canvas::LineCap::Butt=>app::LineCap::Butt,ui::canvas::LineCap::Round=>app::LineCap::Round,ui::canvas::LineCap::Square=>app::LineCap::Square,}),
            W::SetLineCap(v)=>{c.state.line.line_cap=match v{app::LineCap::Butt=>ui::canvas::LineCap::Butt,app::LineCap::Round=>ui::canvas::LineCap::Round,app::LineCap::Square=>ui::canvas::LineCap::Square,};V::Bool(true)}
            W::LineJoin=>V::LineJoin(match c.state.line.line_join{ui::canvas::LineJoin::Miter=>app::LineJoin::Miter,ui::canvas::LineJoin::Round=>app::LineJoin::Round,ui::canvas::LineJoin::Bevel=>app::LineJoin::Bevel,_=>return None}),
            W::SetLineJoin(v)=>{c.state.line.line_join=match v{app::LineJoin::Miter=>ui::canvas::LineJoin::Miter,app::LineJoin::Round=>ui::canvas::LineJoin::Round,app::LineJoin::Bevel=>ui::canvas::LineJoin::Bevel,};V::Bool(true)}
            W::GlobalCompositeOperation=>V::CompositeOperation(match c.state.composite{ui::BlendMode::SourceOver=>app::CompositeOperation::SourceOver,ui::BlendMode::Multiply=>app::CompositeOperation::Multiply,ui::BlendMode::Screen=>app::CompositeOperation::Screen,ui::BlendMode::Darken=>app::CompositeOperation::Darken,ui::BlendMode::Lighten=>app::CompositeOperation::Lighten,ui::BlendMode::Difference=>app::CompositeOperation::Difference,ui::BlendMode::Exclusion=>app::CompositeOperation::Exclusion,_=>return None}),
            W::SetGlobalCompositeOperation(v)=>{c.state.composite=match v{app::CompositeOperation::SourceOver=>ui::BlendMode::SourceOver,app::CompositeOperation::Multiply=>ui::BlendMode::Multiply,app::CompositeOperation::Screen=>ui::BlendMode::Screen,app::CompositeOperation::Darken=>ui::BlendMode::Darken,app::CompositeOperation::Lighten=>ui::BlendMode::Lighten,app::CompositeOperation::Difference=>ui::BlendMode::Difference,app::CompositeOperation::Exclusion=>ui::BlendMode::Exclusion,};V::Bool(true)}
            W::ImageSmoothingEnabled=>V::Bool(c.state.smoothing),
            W::SetImageSmoothingEnabled(v)=>{c.state.smoothing=v;V::Bool(true)}
            W::MiterLimit=>V::Number(f64::from(c.state.line.miter_limit)),
            W::SetMiterLimit(v) if v.is_finite() && v>0.=>{c.state.line.miter_limit=v;V::Bool(true)}
            W::ShadowBlur=>V::Number(f64::from(c.state.shadow.unwrap_or(([0.,0.],0.,ui::Ink::Rgba(0))).1)),
            W::SetShadowBlur(v) if (0.0..=4096.).contains(&v)=>{c.state.shadow.get_or_insert(([0.,0.],0.,ui::Ink::Rgba(0))).1=v;V::Bool(true)}
            W::ShadowOffsetX=>V::Number(f64::from(c.state.shadow.unwrap_or(([0.,0.],0.,ui::Ink::Rgba(0))).0[0])),
            W::SetShadowOffsetX(v) if v.abs()<=1e8=>{c.state.shadow.get_or_insert(([0.,0.],0.,ui::Ink::Rgba(0))).0[0]=v;V::Bool(true)}
            W::ShadowOffsetY=>V::Number(f64::from(c.state.shadow.unwrap_or(([0.,0.],0.,ui::Ink::Rgba(0))).0[1])),
            W::SetShadowOffsetY(v) if v.abs()<=1e8=>{c.state.shadow.get_or_insert(([0.,0.],0.,ui::Ink::Rgba(0))).0[1]=v;V::Bool(true)}
            W::ShadowColor=>V::ShadowColor(match c.state.shadow.unwrap_or(([0.,0.],0.,ui::Ink::Rgba(0))).2{ui::Ink::Rgba(v)=>v.to_be_bytes(),ui::Ink::Rgb(v)=>((v<<8)|255).to_be_bytes(),_=>return None}),
            W::SetShadowColor(v)=>{c.state.shadow.get_or_insert(([0.,0.],0.,ui::Ink::Rgba(0))).2=ui::Ink::Rgba(u32::from_be_bytes(v));V::Bool(true)}
            W::TextAlign=>V::Align(match c.state.font.align{
                ui::TextAlign::Left=>app::TextAlign::Left,ui::TextAlign::Center=>app::TextAlign::Center,ui::TextAlign::Right=>app::TextAlign::Right
            }),
            W::SetTextAlign(v)=>{
                c.state.font.align=match v{app::TextAlign::Left=>ui::TextAlign::Left,app::TextAlign::Center=>ui::TextAlign::Center,app::TextAlign::Right=>ui::TextAlign::Right};
                V::Bool(true)
            }
            W::TextBaseline=>{
                use ui::canvas::Baseline::*;
                V::Baseline(match c.state.font.baseline{Top=>app::TextBaseline::Top,Middle=>app::TextBaseline::Middle,Alphabetic=>app::TextBaseline::Alphabetic,Bottom=>app::TextBaseline::Bottom})
            }
            W::SetTextBaseline(v)=>{
                use app::TextBaseline::*;
                c.state.font.baseline=match v{Top=>ui::canvas::Baseline::Top,Middle=>ui::canvas::Baseline::Middle,Alphabetic=>ui::canvas::Baseline::Alphabetic,Bottom=>ui::canvas::Baseline::Bottom};
                V::Bool(true)
            }
            W::Font=>{
                let font=&c.state.font;
                let weight=if font.weight==400{String::new()}else{format!("{} ",font.weight)};
                let families=if font.families.is_empty(){"sans-serif".to_string()}else{font.families.join(", ")};
                V::Text(format!("{weight}{}px {families}",font.size))
            }
            W::SetFont(css)=>{
                let f=&mut c.state.font;
                (f.weight,f.size,f.families)=app::parse_canvas_font(&css)?;
                V::Bool(true)
            }
            W::CreateGradient(shape) if art.gradients.len()<256=>{
                use app::GradientShape::*;
                use ui::canvas::Gradient;
                let gradient=match shape{
                    Linear(a,b) if point(a)&&point(b)=>Gradient::linear(a,b),
                    Radial(a,r,b,s) if point(a)&&point(b)=>Gradient::radial(a,r,b,s).ok()?,
                    Conic(t,p) if t.is_finite()&&point(p)=>Gradient::conic(p,t),
                    _=>return None
                };
                let id=art.gradients.len() as u32;
                art.gradients.push((gradient,0));
                V::Gradient(id)
            }
            W::ColorStop(id,offset,color)=>{
                let (gradient,count)=art.gradients.get_mut(id as usize)?;
                if *count>=256{return None}
                gradient.add_stop(offset,color).ok()?;
                *count+=1;
                if art.brushes.contains(&Some(id)){update_gradients(c,art.brushes,&art.gradients)}
                V::Bool(true)
            }
            W::SetGradient(id,stroke)=>{
                art.gradients.get(id as usize)?;
                art.brushes[stroke as usize]=Some(id);
                update_gradients(c,art.brushes,&art.gradients);
                V::Bool(true)
            }
            W::ExportCanvas(format,quality,url)=>{
                use ui::canvas::Encoding;
                app::ImageData::byte_len(c.size())?;
                let encoding=match format{
                    app::ImageFormat::Png=>Encoding::Png,
                    app::ImageFormat::WebP=>Encoding::WebP,
                    app::ImageFormat::Jpeg=>Encoding::Jpeg{quality:(quality.filter(|q|(0.0..=1.).contains(q)).unwrap_or(0.92)*100.).round().max(1.) as u8,matte:[0,0,0]}
                };
                let blob=app::CanvasBlob{format,data:c.encode(encoding).ok()?};
                if url{V::Text(blob.data_url())}else{V::Blob(blob)}
            }
            W::GetTransform=>{let m=c.state.transform;V::Matrix([m.sx,m.ky,m.kx,m.sy,m.tx,m.ty])}
            W::MeasureText(t) if t.len()<=65536=>{
                let m=c.measure_text(&t);
                let [x,y,w,h]=m.ink.unwrap_or_default();
                let delta=match c.state.font.baseline{
                    ui::canvas::Baseline::Top=>m.ascent,ui::canvas::Baseline::Middle=>(m.ascent-m.descent)/2.,
                    ui::canvas::Baseline::Alphabetic=>0.,ui::canvas::Baseline::Bottom=>-m.descent
                };
                V::Metrics(app::TextMetrics{width:m.width,font_bounding_box_ascent:m.ascent-delta,font_bounding_box_descent:m.descent+delta,
                    actual_bounding_box_left:-x,actual_bounding_box_right:x+w,actual_bounding_box_ascent:-y,actual_bounding_box_descent:y+h})
            }
            W::IsPointInPath(p,even)=>V::Bool(point(p)&&c.is_point_in_path(p,if even{ui::canvas::FillRule::EvenOdd}else{ui::canvas::FillRule::Winding})),
            W::IsPointInStroke(p)=>V::Bool(point(p)&&c.is_point_in_stroke(p)),
            W::LineDashOffset=>V::Number(art.dash.1.into()),
            W::GetLineDash=>V::Dash(art.dash.0.clone()),
            W::SetLineDashOffset(offset) if offset.is_finite()=>{
                c.set_line_dash(&art.dash.0,offset).ok()?;
                art.dash.1=offset;
                V::Bool(true)
            }
            W::GetImageData(at,size)=>{
                app::ImageData::byte_len(size)?;
                V::Pixels(app::ImageData{width:size[0],height:size[1],data:c.get_image_data(at,size).ok()?})
            }
            W::PutImageData(data,at) if data.valid()=>{
                c.put_image_data(at,[data.width,data.height],&data.data).ok()?;
                c.sync(scene,art.host).ok()?;
                V::Bool(true)
            }
            W::DrawImage(_,crop,[x,y],size)=>{
                let image=image?;
                let [w,h]=size.unwrap_or_else(||image.intrinsic_size());
                c.draw_image(&image,crop,[x,y,w,h]).ok()?;
                c.sync(scene,art.host).ok()?;
                V::Bool(true)
            }
            _=>return None
        })
    }
    pub(super) fn canvas_state(&self,instance:u64,op:app::WebOp)->Option<app::WebValue>{
        use app::{WebOp as W,WebValue as V};
        let art=self.slots.get(&instance)?.art.as_ref()?;
        if matches!(op,W::FillStyle|W::StrokeStyle) && let Some(id)=art.brushes[matches!(op,W::StrokeStyle) as usize]{return Some(V::Gradient(id))}
        let state=&art.context.as_ref()?.state;
        let brush=match op{
            W::GlobalAlpha=>return Some(V::Number(state.alpha.into())),
            W::LineWidth=>return Some(V::Number(state.line.width.into())),
            W::FillStyle=>&state.fill,
            W::StrokeStyle=>&state.stroke,
            _=>return None
        };
        if let ui::canvas::Brush::Solid([r,g,b,a])=brush{
            Some(V::Text(if *a==255 {format!("#{r:02x}{g:02x}{b:02x}")}
                else {format!("rgba({r}, {g}, {b}, {:.3})", f64::from(*a)/255.)}))
        }else{None}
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
            let mut depth=a.saved.len() as i32;
            if matches!(cmd,app::Paint::Restore)&&depth==0{return Some(())}
            if !cmd.validate(&mut depth,&mut 0){return None}
            if let app::Paint::SetLineDash(d)=&cmd{
                c.set_line_dash(d,a.dash.1).ok()?;
                a.dash.0=if d.len()%2==1{d.repeat(2)}else{d.clone()};
            }else{
                paint(c,&cmd,1.).ok()?;
                match cmd{
                    app::Paint::FillColor(_)=>a.brushes[0]=None,
                    app::Paint::StrokeColor(_)=>a.brushes[1]=None,
                    app::Paint::Save=>a.saved.push((a.dash.clone(),a.brushes)),
                    app::Paint::Restore=>{
                        (a.dash,a.brushes)=a.saved.pop()?;
                        update_gradients(c,a.brushes,&a.gradients);
                    }
                    app::Paint::Reset=>{a.dash=Default::default();a.brushes=[None;2];a.saved.clear()}
                    _=>{}
                }
            }
            if matches!(cmd,app::Paint::Reset|app::Paint::FillRect(_)|app::Paint::StrokeRect(_)|app::Paint::ClearRect(_)|app::Paint::Fill|app::Paint::FillEvenOdd|app::Paint::Stroke|app::Paint::FillText(..)|app::Paint::StrokeText(..)){
                c.sync(s,a.host).ok()?;
            }
        }
        Some(())
    }
}
