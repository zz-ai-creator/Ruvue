type ImageBytes = Result<std::borrow::Cow<'static, [u8]>, String>;
type ImageFile = (&'static str, fn() -> ImageBytes);
struct ImageSpec {
    src: Option<&'static str>,
    lookup: fn(&str) -> Option<ImageFile>,
    styles: &'static [(ui::ImageFit, [f32; 2], f32, bool, Option<ui::Ink>)],
}
// Only mounted subscribers keep a ticket alive. Queued jobs hold the signal alone.
fn image_file(spec:&ImageSpec,source:&str)->Option<ImageFile>{
    let name=ruvue_runtime::images::asset_name(source).ok()?;
    (spec.lookup)(name.as_ref())
}
struct ImageTicket {
    id: u64,
    cancelled: std::sync::Arc<ruvue_runtime::images::ImageCancellation>,
}
impl Drop for ImageTicket {
    fn drop(&mut self) {
        self.cancelled.cancel();
    }
}
struct ImageJob {
    cancelled: std::sync::Arc<ruvue_runtime::images::ImageCancellation>,
    id: u64,
    src: String,
    file: Option<ImageFile>,
}
struct ImageWorker {
    send: std::sync::mpsc::SyncSender<ImageJob>,
    recv: std::sync::mpsc::Receiver<(u64, Result<ui::Image,String>)>,
}
type ImageWake = std::sync::Arc<dyn Fn() + Send + Sync>;
impl ImageWorker {
    fn start(wake: Option<ImageWake>) -> Result<Self, String> {
        // Bound both directions. The scene thread only uses nonblocking operations.
        let (send, jobs) = std::sync::mpsc::sync_channel::<ImageJob>(2);
        let (results, recv) = std::sync::mpsc::sync_channel(2);
        let run=ruvue_runtime::teardown::Ticket::default();
        std::thread::Builder::new()
            .name("ruvue-images".into())
            .spawn(move || {
                let _run=run;
                let mut cache = ui::ImageCache::new(32 * 1024 * 1024);
                let mut transport = ruvue_runtime::images::Transport::default();
                for job in jobs {
                    let image = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        if job.cancelled.is_cancelled() {
                            return Err(String::from("Cancelled"));
                        }
                        if let Some((key, get)) = job.file {
                            if let Some(image) = cache.get(key.as_ref()) {
                                return Ok(image);
                            }
                            let bytes = get().map_err(|_| String::from("Image resource unavailable"))?;
                            if bytes.len() > 32 * 1024 * 1024 {
                                return Err(String::from("Image too large"));
                            }
                            if job.cancelled.is_cancelled() {
                                return Err(String::from("Cancelled"));
                            }
                            cache.load(key.as_ref(), &bytes).map_err(|_|String::from("Invalid image"))
                        } else if ruvue_runtime::images::external_image_url(&job.src) {
                            transport.decode(&job.src, &job.cancelled, |bytes| ui::Image::decode(bytes).ok())
                        } else {
                            Err(String::from("Unknown image resource"))
                        }
                    })).unwrap_or_else(|_| Err(String::from("Image loader panicked")));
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
    spec: &'static ImageSpec,
    src: String,
    handle: Handle,
    generation: Option<String>,
    alt: Option<String>,
    variant: usize,
    ticket: Option<std::sync::Arc<ImageTicket>>,
    failure: Option<String>,
    done: bool,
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
    backgrounds: Option<ui::ImageCache>,
    worker: Option<ImageWorker>,
    wake: Option<ImageWake>,
    slots: BTreeMap<Key, ImageSlot>,
    serial: u64,
}
impl Images {
    fn background(&mut self,t:&Template,name:&str)->Result<ui::Image,String>{
        let (key,get)=t.background_image.as_ref().and_then(|spec|image_file(spec,name)).ok_or("Unknown CSS image resource")?;
        let cache=self.backgrounds.get_or_insert_with(||ui::ImageCache::new(32*1024*1024));
        if let Some(image)=cache.get(key.as_ref()){return Ok(image)}
        let data=get()?;
        if data.len()>32*1024*1024{return Err("Image too large".into())}
        cache.load(key.as_ref(),&data).map_err(|_|"Invalid CSS image".into())
    }
    fn failure(&self, key:&Key)->Option<&str>{
        self.slots.get(key)?.failure.as_deref()
    }
    fn wake(&mut self, f: impl Fn() + Send + Sync + 'static) {
        self.wake = Some(std::sync::Arc::new(f));
    }
    fn pending(&self) -> bool {
        self.slots.values().any(|s| !s.done)
    }
    fn sync(
        &mut self,
        scene: &mut Scene,
        mounted: &MountTable<Mounted>,
        specs: &'static [Template],
    ) -> Result<(), String> {
        self.slots.retain(|key, slot| {
            mounted
                .get(key)
                .is_some_and(|m| m.handle == slot.handle && m.generation == slot.generation)
        });
        for (key, m) in mounted.iter() {
            let Some(spec) = &specs[key.0].image else {
                continue;
            };
            let src = spec.src.or(m.text.as_deref()).unwrap_or("");
            let h = m.handle;
            let err = |e| format!("Image style: {e:?}");
            if self.slots.get(key).is_some_and(|s| s.src != src) {
                self.slots.remove(key);
            }
            let ink = specs[key.0].editor_ink(m.variant, &m.inline);
            let slot = self.slots.entry(key.clone()).or_insert_with(|| ImageSlot {
                text_style: None, ink,
                spec,
                src: src.to_owned(),
                handle: h,
                generation: m.generation.clone(),
                alt: None,
                variant: usize::MAX,
                ticket: None,
                failure: None,
                done: false,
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
        self.schedule()
    }
    fn schedule(&mut self) -> Result<(), String> {
        if !self.pending() {
            return Ok(());
        }
        if self.worker.is_none() {
            self.worker = Some(ImageWorker::start(self.wake.clone())?);
        }
        let worker = self.worker.as_ref().unwrap();
        let mut inflight = HashMap::new();
        for slot in self.slots.values().filter(|s| !s.done) {
            if let Some(ticket) = slot.ticket.clone() {
                let file = image_file(&slot.spec,&slot.src);
                let key = file.map_or(slot.src.as_str(), |p| p.0);
                inflight.insert((file.is_some(), key.to_owned()), ticket);
            }
        }
        for slot in self
            .slots
            .values_mut()
            .filter(|s| !s.done && s.ticket.is_none())
        {
            let file = image_file(&slot.spec,&slot.src);
            let key = file.map_or(slot.src.as_str(), |p| p.0);
            if let Some(ticket) = inflight.get(&(file.is_some(), key.to_owned())) {
                slot.ticket = Some(ticket.clone());
                continue;
            }
            self.serial += 1;
            let ticket=std::sync::Arc::new(ImageTicket{id:self.serial,cancelled:Default::default()});
            let job = ImageJob {
                cancelled: ticket.cancelled.clone(),
                id: self.serial,
                src: slot.src.clone(),
                file,
            };
            match worker.send.try_send(job) {
                Ok(()) => {
                    slot.ticket = Some(ticket.clone());
                    inflight.insert((file.is_some(), key.to_owned()), ticket);
                }
                Err(std::sync::mpsc::TrySendError::Full(_)) => continue,
                Err(_) => return Err("Image worker disconnected".into()),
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
                    Err(_) => return Err("Image worker disconnected".into()),
                }
            };
            let mut changes = Vec::new();
            let mut failed = Vec::new();
            for slot in self.slots.values_mut() {
                if slot.ticket.as_ref().map(|t|t.id) != Some(ticket) {
                    continue;
                }
                // Read before releasing the ticket. Its last Drop also signals
                // cancellation, even after success. Stale subscribers were filtered above.
                let aborted = slot.ticket.as_ref().unwrap().cancelled.is_cancelled();
                slot.ticket = None;
                slot.done = true;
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
