type ImageBytes = Result<std::borrow::Cow<'static, [u8]>, String>;
type ImageFile = (&'static str, fn() -> ImageBytes);
struct ImageSpec {
    src: Option<&'static str>,
    lookup: fn(&str) -> Option<ImageFile>,
    load: Option<&'static str>,
    error: Option<&'static str>,
    styles: &'static [(ui::ImageFit, [f32; 2], f32, bool, Option<ui::Ink>)],
}
struct ImageJob {
    id: u64,
    src: String,
    file: Option<ImageFile>,
}
struct ImageWorker {
    send: std::sync::mpsc::SyncSender<ImageJob>,
    recv: std::sync::mpsc::Receiver<(u64, Option<ui::Image>)>,
}
type ImageWake = std::sync::Arc<dyn Fn() + Send + Sync>;
impl ImageWorker {
    fn start(wake: Option<ImageWake>) -> Result<Self, String> {
        // Bound both directions. The scene thread only uses nonblocking operations.
        let (send, jobs) = std::sync::mpsc::sync_channel::<ImageJob>(2);
        let (results, recv) = std::sync::mpsc::sync_channel(2);
        std::thread::Builder::new()
            .name("ruvue-images".into())
            .spawn(move || {
                let mut cache = ui::ImageCache::new(32 * 1024 * 1024);
                for job in jobs {
                    let image = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        let bytes = if let Some((_, get)) = job.file {
                            get().ok()?
                        } else if job.src.contains("://")
                            && !job.src.to_ascii_lowercase().starts_with("file:")
                        {
                            external_image(&job.src).ok()?
                        } else {
                            return None;
                        };
                        if bytes.len() > 32 * 1024 * 1024 {
                            return None;
                        }
                        if let Some((key, _)) = job.file {
                            cache.load(key, &bytes).ok()
                        } else {
                            ui::Image::decode(&bytes).ok()
                        }
                    }))
                    .ok()
                    .flatten();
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
    spec: &'static ImageSpec,
    src: String,
    handle: Handle,
    generation: Option<String>,
    alt: Option<String>,
    variant: usize,
    ticket: Option<u64>,
    done: bool,
    image: Option<ui::Image>,
}
#[derive(Default)]
struct Images {
    worker: Option<ImageWorker>,
    wake: Option<ImageWake>,
    slots: BTreeMap<Key, ImageSlot>,
    serial: u64,
}
impl Images {
    fn wake(&mut self, f: impl Fn() + Send + Sync + 'static) {
        self.wake = Some(std::sync::Arc::new(f));
    }
    fn pending(&self) -> bool {
        self.slots.values().any(|s| !s.done)
    }
    fn sync(
        &mut self,
        scene: &mut Scene,
        mounted: &BTreeMap<Key, Mounted>,
        specs: &'static [Template],
    ) -> Result<(), String> {
        self.slots.retain(|key, slot| {
            mounted
                .get(key)
                .is_some_and(|m| m.handle == slot.handle && m.generation == slot.generation)
        });
        for (key, m) in mounted {
            let Some(spec) = &specs[key.0].image else {
                continue;
            };
            let src = spec.src.or(m.text.as_deref()).unwrap_or("");
            let h = m.handle;
            let err = |e| format!("Image style: {e:?}");
            if self.slots.get(key).is_some_and(|s| s.src != src) {
                self.slots.remove(key);
            }
            let slot = self.slots.entry(key.clone()).or_insert_with(|| ImageSlot {
                spec,
                src: src.to_owned(),
                handle: h,
                generation: m.generation.clone(),
                alt: None,
                variant: usize::MAX,
                ticket: None,
                done: false,
                image: None,
            });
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
            if let Some(ticket) = slot.ticket {
                let file = (slot.spec.lookup)(&slot.src);
                let key = file.map_or(slot.src.as_str(), |p| p.0);
                inflight.insert((file.is_some(), key.to_owned()), ticket);
            }
        }
        for slot in self
            .slots
            .values_mut()
            .filter(|s| !s.done && s.ticket.is_none())
        {
            let file = (slot.spec.lookup)(&slot.src);
            let key = file.map_or(slot.src.as_str(), |p| p.0);
            if let Some(ticket) = inflight.get(&(file.is_some(), key.to_owned())) {
                slot.ticket = Some(*ticket);
                continue;
            }
            self.serial += 1;
            let job = ImageJob {
                id: self.serial,
                src: slot.src.clone(),
                file,
            };
            match worker.send.try_send(job) {
                Ok(()) => {
                    slot.ticket = Some(self.serial);
                    inflight.insert((file.is_some(), key.to_owned()), self.serial);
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
            for (key, slot) in &mut self.slots {
                if slot.ticket != Some(ticket) {
                    continue;
                }
                slot.ticket = None;
                slot.done = true;
                slot.image = image.clone();
                let handler = if let Some(bitmap) = &image {
                    changes.push(Change::Visual(slot.handle, Visual::Picture(bitmap.clone())));
                    slot.spec.load
                } else {
                    slot.spec.error
                };
                if let Some(name) = handler {
                    events.push((name, key.1.clone(), slot.generation.clone()));
                }
            }
            if !changes.is_empty() {
                scene
                    .apply(changes)
                    .map_err(|e| format!("Image delivery: {e:?}"))?;
            }
            self.schedule()?;
        }
        Ok(events)
    }
}
