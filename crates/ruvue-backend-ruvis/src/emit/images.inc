type ResourceBytes = Result<std::borrow::Cow<'static, [u8]>, String>;
type ResourceFile = (&'static str, bool, fn(&ruvue_runtime::resources::Cancellation) -> ResourceBytes);
struct FontSpec {family:&'static str,alias:&'static str,files:ViewTable<ResourceFile>}
fn css_font_declared(specs:&[Template],family:&str)->bool{
    specs.first().is_some_and(|root|root.fonts.iter().any(|f|f.family.eq_ignore_ascii_case(family)))
}
struct FontSlot {
    request:ResourceRequest,
    face:Option<ui::Typeface>,
    files:ViewTable<ResourceFile>,
    index:usize,
}
impl FontSlot {
    fn request_for(file:&ResourceFile)->ResourceRequest{
        ResourceRequest{font:true,authored:String::new(),file:Some(file.clone()),identity:std::sync::Arc::from(&file.0[..]),ticket:None,done:false}
    }
    fn matches(&self,spec:&FontSpec)->bool{
        self.files.len()==spec.files.len() && self.files.iter().zip(spec.files.iter()).all(|(a,b)|a.0==b.0 && a.1==b.1)
    }
    fn advance(&mut self)->bool{
        let Some(file)=self.files.get(self.index+1) else{return false};
        self.index+=1;
        self.request=Self::request_for(file);
        true
    }
}
enum Decoded {Image(ui::Image), Font(ui::Typeface)}
struct ImageSpec {
    src: Option<&'static str>,
    lookup: fn(&str) -> Option<ResourceFile>,
    styles: &'static [(ui::ImageFit, [f32; 2], f32, bool, Option<ui::Ink>)],
}
// Only mounted subscribers keep a ticket alive. Queued jobs hold the signal alone.
struct ResourceRequest {
    font:bool,
    authored: String,
    file: Option<ResourceFile>,
    identity: std::sync::Arc<str>,
    ticket: Option<std::sync::Arc<ResourceTicket>>,
    done: bool,
}
impl ResourceRequest {
    fn new(spec:&ImageSpec,src:&str)->Self{
        use ruvue_runtime::images::{resolve_resource,Resource};
        let (file,identity)=match resolve_resource(src) {
            Ok(Resource::Package(name))=>{
                let file=(spec.lookup)(name.as_ref());
                let id=file.as_ref().map_or("",|p| &p.0[..]);
                let identity=std::sync::Arc::from(id);
                (file,identity)
            }
            Ok(Resource::External(url))=>(None,std::sync::Arc::from(url.as_ref())),
            Err(_)=>(None,std::sync::Arc::from("")),
        };
        Self{font:false,authored:src.into(),file,identity,ticket:None,done:false}
    }
    fn key(&self)->(bool,bool,std::sync::Arc<str>){(self.font,self.file.is_some(),self.identity.clone())}
    fn finish(&mut self,id:u64)->Option<bool>{
        if self.ticket.as_ref()?.id!=id{return None}
        let aborted=self.ticket.take()?.cancelled.is_cancelled();
        self.done=true;
        Some(aborted)
    }
}
struct BackgroundSlot{
    request:ResourceRequest,
    handle:Handle,
    generation:Option<String>,
}
fn paint_background(scene:&mut Scene,h:Handle,picture:Option<ui::Image>)->Result<(),String>{
    // @deliver_css
    Ok(())
}
struct ResourceTicket {
    id: u64,
    cancelled: std::sync::Arc<ruvue_runtime::resources::Cancellation>,
}
impl Drop for ResourceTicket {
    fn drop(&mut self) {
        self.cancelled.cancel();
    }
}
struct ResourceJob {
    font:bool,
    cancelled: std::sync::Arc<ruvue_runtime::resources::Cancellation>,
    id: u64,
    src: std::sync::Arc<str>,
    file: Option<ResourceFile>,
}
struct ResourceWorker {
    send: std::sync::mpsc::SyncSender<ResourceJob>,
    recv: std::sync::mpsc::Receiver<(u64, Result<Decoded,String>)>,
}
type ResourceWake = std::sync::Arc<dyn Fn() + Send + Sync>;
impl ResourceWorker {
    fn start(wake: Option<ResourceWake>) -> Result<Self, String> {
        // Bound both directions. The scene thread only uses nonblocking operations.
        let (send, jobs) = std::sync::mpsc::sync_channel::<ResourceJob>(2);
        let (results, recv) = std::sync::mpsc::sync_channel(2);
        let run=ruvue_runtime::teardown::Ticket::default();
        std::thread::Builder::new()
            .name("ruvue-display-resources".into())
            .spawn(move || {
                let _run=run;
                let mut cache = ui::ImageCache::new(32 * 1024 * 1024);
                for job in jobs {
                    let image = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        if job.cancelled.is_cancelled() {
                            return Err(String::from("Cancelled"));
                        }
                        if job.font {
                            let (_,_,get)=job.file.ok_or("Missing font source")?;
                            let bytes=get(&job.cancelled)?;
                            if job.cancelled.is_cancelled(){return Err(String::from("Cancelled"))}
                            if bytes.len()>ruvue_runtime::web::FontFace::MAX_BYTES{return Err(String::from("Font too large"))}
                            return ui::Typeface::from_bytes(bytes).map(Decoded::Font).map_err(|_|String::from("Invalid font"))
                        }
                        if let Some((key, external, get)) = job.file {
                            if !external && let Some(image) = cache.get(key.as_ref()) {
                                return Ok(Decoded::Image(image));
                            }
                            let bytes = get(&job.cancelled)?;
                            if bytes.len() > ruvue_runtime::resources::ResourceKind::Image.max_bytes() {
                                return Err(String::from("Image too large"));
                            }
                            if job.cancelled.is_cancelled() {
                                return Err(String::from("Cancelled"));
                            }
                            if external {ui::Image::decode(&bytes).map_err(|_|String::from("Invalid image"))} else {cache.load(key.as_ref(), &bytes).map_err(|_|String::from("Invalid image"))}
                        } else if !job.src.is_empty() {
                            let bytes=ruvue_runtime::images::external_image(&job.src,&job.cancelled)?;
                            ui::Image::decode(&bytes).map_err(|_|String::from("Invalid image"))
                        } else {
                            Err(String::from("Unknown image resource"))
                        }.map(Decoded::Image)
                    })).unwrap_or_else(|_| Err(String::from("Resource provider panicked")));
                    if results.send((job.id, image)).is_err() {
                        break;
                    }
                    if let Some(notify) = &wake {
                        notify();
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self { send, recv })
    }
}
struct ImageSlot {
    text_style: Option<(f32,u16,ui::TextStyle)>,
    ink: ui::Ink,
    request:ResourceRequest,
    handle: Handle,
    generation: Option<String>,
    alt: Option<String>,
    variant: usize,
    failure: Option<String>,
    image: Option<ui::Image>,
}
impl ImageSlot {
    fn prefix(&self, _scene: &mut Scene, _visible: bool) -> Result<(),String> {
        // @image_prefix
        Ok(())
    }
    fn alternative(&self, scene: &mut Scene) -> Result<Visual,String> {
        let Some(alt) = self.alt.as_ref().filter(|s| !s.trim().is_empty()) else {
            return Ok(Visual::Empty);
        };
        let Some((size, weight, style)) = self.text_style.clone() else { return Ok(Visual::Empty) };
        scene.set_text_style(self.handle, style).map_err(|e| format!("Image text: {e:?}"))?;
        Ok(Visual::Text(alt.clone(),size,weight,self.ink))
    }
}
#[derive(Default)]
struct Images {
    validate_only:bool,
    fonts:BTreeMap<String,FontSlot>,
    backgrounds: BTreeMap<Key, BackgroundSlot>,
    worker: Option<ResourceWorker>,
    wake: Option<ResourceWake>,
    slots: BTreeMap<Key, ImageSlot>,
    serial: u64,
}
impl Images {
    fn requests(&self)->impl Iterator<Item=&ResourceRequest>{
        self.fonts.values().map(|s|&s.request).chain(self.slots.values().map(|s|&s.request)).chain(self.backgrounds.values().map(|s|&s.request))
    }
    fn failure(&self, key:&Key)->Option<&str>{
        self.slots.get(key)?.failure.as_deref()
    }
    fn wake(&mut self, f: impl Fn() + Send + Sync + 'static) {
        self.wake = Some(std::sync::Arc::new(f));
    }
    fn pending(&self) -> bool {
        self.requests().any(|s| !s.done)
    }
    fn sync(
        &mut self,
        scene: &mut Scene,
        mounted: &MountTable<Mounted>,
        specs: &'static [Template],
    ) -> Result<(), String> {
        let faces=&specs[0].fonts;
        // Shared hosts may acquire sources on reload. Inspect current templates
        // and retain cleanup for previously mounted resources.
        if faces.is_empty() && self.fonts.is_empty() && self.slots.is_empty()
            && self.backgrounds.is_empty() && specs.len()<mounted.len()
            && specs.iter().all(|t|t.image.is_none() && t.background_image.is_none()) {
            return Ok(());
        }
        let mut needed=0u16;
        self.slots.retain(|key, slot| {
            mounted
                .get(key)
                .is_some_and(|m| m.handle == slot.handle && m.generation == slot.generation)
        });
        self.backgrounds.retain(|key,slot|mounted.get(key).is_some_and(|m|m.handle==slot.handle && m.generation==slot.generation));
        for (key, m) in mounted.iter() {
            let t=&specs[key.0];
            if let Some(&mask)=t.font_masks.get(m.variant){needed|=mask;}
            if let Some(spec)=&t.background_image {
                let value=m.inline.iter().rev().find_map(|v|match v{
                    Inline::BackgroundImage(s)=>Some(s.as_deref()),_=>None
                }).unwrap_or_else(||t.interaction[m.variant].9.as_deref());
                let name=value.and_then(background_url);
                if self.backgrounds.get(key).map(|s|s.request.authored.as_str())!=name{
                    paint_background(scene,m.handle,None)?;
                    self.backgrounds.remove(key);
                    if let Some(src)=name{
                        self.backgrounds.insert(key.clone(),BackgroundSlot{request:ResourceRequest::new(spec,src),handle:m.handle,generation:m.generation.clone()});
                    }
                }
            }
            let Some(spec) = &specs[key.0].image else {
                continue;
            };
            let src = spec.src.or(m.text.as_deref()).unwrap_or("");
            let h = m.handle;
            let err = |e| format!("Image style: {e:?}");
            if self.slots.get(key).is_some_and(|s| s.request.authored != src) {
                self.slots.remove(key);
            }
            let ink = specs[key.0].editor_ink(m.variant, &m.inline);
            let slot = self.slots.entry(key.clone()).or_insert_with(|| ImageSlot {
                text_style: None, ink,
                request:ResourceRequest::new(spec,src),
                handle: h,
                generation: m.generation.clone(),
                alt: None,
                variant: usize::MAX,
                failure: None,
                image: None,
            });
            // A new key, generation or URL can reuse a handle that still shows
            // the previous picture. Clear it even if the new request fails.
            if slot.variant == usize::MAX
                && matches!(scene.properties(h).map_err(err)?.0, Visual::Picture(_) | Visual::Text(..))
            {
                slot.prefix(scene,false)?;
                scene.apply(vec![Change::Visual(h,Visual::Empty)]).map_err(err)?;
            }
            let refresh = slot.variant != m.variant || slot.alt != m.label || slot.ink != ink;
            slot.ink = ink;
            if refresh { slot.text_style = m.label.as_ref().filter(|s| !s.trim().is_empty()).map(|_| (specs[key.0].editor_style)(m.variant)); }
            if slot.variant == usize::MAX || slot.alt != m.label {
                scene.set_image_alt(h, m.label.clone()).map_err(err)?;
                slot.alt = m.label.clone();
            }
            if slot.variant != m.variant {
                let (fit, pos, radius, relative, background) = spec.styles[m.variant];
                scene.set_image_fit(h, fit).map_err(err)?;
                scene.set_image_position(h, pos).map_err(err)?;
                scene.set_image_background(h, background).map_err(err)?;
                if relative {
                    scene.set_clip_radius_ratio(h, radius)
                } else {
                    scene.set_clip_radius(h, radius)
                }
                .map_err(err)?;
                slot.variant = m.variant;
            }
            if slot.failure.is_some() && (refresh || (slot.text_style.is_some() && !matches!(scene.properties(h).map_err(err)?.0,Visual::Text(..)))) {
                let visual = slot.alternative(scene)?;
                scene.apply(vec![Change::Visual(h,visual)]).map_err(err)?;
                slot.prefix(scene,slot.text_style.is_some())?;
            }
            if let Some(image) = &slot.image
                && !matches!(scene.properties(h).map_err(err)?.0, Visual::Picture(_))
            {
                scene
                    .apply(vec![Change::Visual(h, Visual::Picture(image.clone()))])
                    .map_err(err)?;
            }
        }
        if !self.validate_only && (!faces.is_empty() || !self.fonts.is_empty()){
            let mut old=std::mem::take(&mut self.fonts);
            for (index,spec) in faces.iter().enumerate(){
                if index>=16 || needed&(1u16<<index)==0 {continue}
                if old.get(&spec.alias[..]).is_some_and(|s|s.matches(spec)){
                    let (name,slot)=old.remove_entry(&spec.alias[..]).unwrap();
                    self.fonts.insert(name,slot);
                }else{
                    let request=FontSlot::request_for(&spec.files[0]);
                    self.fonts.insert(spec.alias.to_string(),FontSlot{request,face:None,files:Clone::clone(&spec.files),index:0});
                }
            }
            for (family,slot) in old{
                if let Some(face)=slot.face{
                    scene.unregister_font(&family,&face).map_err(|e|format!("CSS font removal: {e:?}"))?;
                }
            }
        }
        self.schedule()
    }
    fn schedule(&mut self) -> Result<(), String> {
        if self.validate_only || !self.pending() {
            return Ok(());
        }
        if self.worker.is_none() {
            self.worker = Some(ResourceWorker::start(self.wake.clone())?);
        }
        let worker = self.worker.as_ref().unwrap();
        let mut inflight = HashMap::new();
        for slot in self.requests() {
            if let Some(ticket)=&slot.ticket{inflight.insert(slot.key(),ticket.clone());}
        }
        for slot in self.fonts.values_mut().map(|s|&mut s.request).chain(self.slots.values_mut().map(|s|&mut s.request))
            .chain(self.backgrounds.values_mut().map(|s|&mut s.request))
            .filter(|s| !s.done && s.ticket.is_none())
        {
            let key=slot.key();
            if let Some(ticket) = inflight.get(&key) {
                slot.ticket = Some(ticket.clone());
                continue;
            }
            self.serial += 1;
            let ticket=std::sync::Arc::new(ResourceTicket{id:self.serial,cancelled:Default::default()});
            let job = ResourceJob {
                font:slot.font,
                cancelled: ticket.cancelled.clone(),
                id: self.serial,
                src: slot.identity.clone(),
                file:slot.file.clone(),
            };
            match worker.send.try_send(job) {
                Ok(()) => {
                    slot.ticket = Some(ticket.clone());
                    inflight.insert(key, ticket);
                }
                Err(std::sync::mpsc::TrySendError::Full(_)) => continue,
                Err(_) => return Err("Resource worker disconnected".into()),
            }
        }
        Ok(())
    }
    fn pump(&mut self, scene: &mut Scene, wait: bool) -> Result<Vec<ImageEvent>, String> {
        let mut events = Vec::new();
        while self.pending() {
            let worker = self.worker.as_ref().unwrap();
            let (ticket, image) = if wait {
                worker
                    .recv
                    .recv_timeout(std::time::Duration::from_secs(15))
                    .map_err(|e| format!("Image load: {e}"))?
            } else {
                match worker.recv.try_recv() {
                    Ok(value) => value,
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(_) => return Err("Resource worker disconnected".into()),
                }
            };
            for (family,slot) in &mut self.fonts {
                let Some(aborted)=slot.request.finish(ticket) else{continue};
                if aborted {continue}
                match &image {
                    Ok(Decoded::Font(face))=>match scene.register_font(family,face){
                        Ok(_)=>slot.face=Some(face.clone()),
                        Err(e)=>eprintln!("CSS font {family}: {e:?}"),
                    },
                    Err(e)=>if !slot.advance(){eprintln!("CSS font {family}: {e}")},
                    _=>return Err("Mismatched resource delivery".into())
                }
            }
            let image=match image{
                Ok(Decoded::Image(bitmap))=>Ok(bitmap),
                Ok(Decoded::Font(_))=>{self.schedule()?;continue}
                Err(e)=>Err(e)
            };
            let mut changes = Vec::new();
            let mut failed = Vec::new();
            for slot in self.backgrounds.values_mut(){
                let Some(aborted)=slot.request.finish(ticket) else{continue};
                if !aborted {
                    match &image {
                        Ok(bitmap)=>paint_background(scene,slot.handle,Some(bitmap.clone()))?,
                        Err(e)=>eprintln!("CSS background: {e}"),
                    }
                }
            }
            for slot in self.slots.values_mut() {
                let Some(aborted)=slot.request.finish(ticket) else{continue};
                use ruvue_runtime::events::Kind;
                if aborted {
                    changes.push(Change::Visual(slot.handle,slot.alternative(scene)?));
                    failed.push(&*slot);
                    events.push((slot.handle,Kind::Abort));
                    continue;
                }
                slot.failure = image.as_ref().err().cloned();
                if let Some(error)=&slot.failure {
                    eprintln!("Image load: {error}");
                }
                slot.image = image.as_ref().ok().cloned();
                if let Ok(bitmap) = &image {
                    changes.push(Change::Visual(slot.handle, Visual::Picture(bitmap.clone())));
                }
                if image.is_err() {
                    changes.push(Change::Visual(slot.handle,slot.alternative(scene)?));
                    failed.push(&*slot);
                }
                events.push((slot.handle,if image.is_ok() { Kind::Load } else { Kind::Error }));
            }
            if !changes.is_empty() {
                scene
                    .apply(changes)
                    .map_err(|e| format!("Image delivery: {e:?}"))?;
                for slot in failed {
                    slot.prefix(scene,slot.text_style.is_some())?;
                }
            }
            self.schedule()?;
        }
        Ok(events)
    }
}

fn drag_image_uri<'a>(spec: &Template, m: &'a Mounted) -> Option<&'a str> {
    spec.image.as_ref().and_then(|image| image.src.or(m.text.as_deref()))
}
