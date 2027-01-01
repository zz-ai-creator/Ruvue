use ruvis::desktop;
#[derive(Default)]
struct FrameTrace {
    started:Option<std::time::Instant>,window:u64, frame:u64, transaction:u64, last_record:u64,
    completed_batches:u64,
    syncs:u64, sync_ns:u64, wakes:Arc<std::sync::atomic::AtomicU64>,
}
impl FrameTrace {
    fn start(scene:&mut Scene)->Option<Self>{
        if std::env::var_os("RUVUE_FRAME_TRACE").as_deref()!=Some(std::ffi::OsStr::new("1")){return None}
        static NEXT:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(1);
        scene.trace(2048);
        scene.set_render_timing(true);
        Some(Self{started:Some(std::time::Instant::now()),window:NEXT.fetch_add(1,std::sync::atomic::Ordering::Relaxed),..Self::default()})
    }
    fn publish(&mut self,s:&Scene,stats:&ui::Stats,mounted:usize,submitted:u64,worker:ruvue_runtime::WorkerProfile,binding_ns:u64) {
        use ruvue_runtime::app::payload;
        self.frame+=1;
        let mut inputs=Vec::new();
        let mut scrolls=Vec::new();
        let mut lost=0;
        for record in s.records(){
            if record.sequence<=self.last_record {continue}
            lost+=record.sequence-self.last_record-1;
            self.last_record=record.sequence;
            match record.event{
                ui::Event::Input(_)=>inputs.push(record.sequence),
                ui::Event::Scroll(..)=>scrolls.push(record.sequence),
                _=>{}
            }
        }
        let ns=|v:Duration|v.as_nanos().min(u64::MAX as u128) as u64;
        let work=payload!({"binding":binding_ns,"sync":self.sync_ns,"compute":ns(stats.compute_time),"collect":ns(stats.collect_time),
            "layout":ns(stats.layout_time),"paint":ns(stats.paint_time),"textLayout":ns(stats.text_layout_time),
            "textPaint":ns(stats.text_paint_time),"present":stats.present_time.map(ns),
            "queuedLatency":stats.queued_latency.map(ns)});
        // Aggregate only completed worker batches since the previous presentation.
        // Timing a batch and drawing its result may span different input frames.
        self.completed_batches+=worker.batches as u64;
        let batches=payload!({"submittedThrough":submitted,"completedThrough":self.completed_batches,"count":worker.batches,"events":worker.events,
            "patchEntries":worker.patch_entries,"patchBytes":worker.patch_bytes,
            "evaluated":worker.evaluated,"reused":worker.reused,"native":worker.native,
            "ns":{"queue":ns(worker.queue),"execution":ns(worker.execution),
                "transfer":ns(worker.transfer),"delivery":ns(worker.delivery)}});
        #[cfg(feature = "gpu")]
        let gpu=payload!({"renderer":stats.gpu_renderer.as_deref(),"fallback":stats.gpu_fallback.as_deref(),
            "paths":stats.gpu_paths,"readbackBytes":stats.gpu_readback_bytes,"uploadBytes":stats.gpu_upload_bytes});
        #[cfg(not(feature = "gpu"))]
        let gpu=payload!(null);
        let entry=payload!({"kind":"ruvue.frame","elapsedMs":self.started.map(|t|t.elapsed().as_secs_f64()*1000.),"version":1,"window":self.window,"frame":self.frame,
            "transaction":self.transaction,"syncs":self.syncs,"mounted":mounted,
            "wakes":self.wakes.swap(0,std::sync::atomic::Ordering::Relaxed),
            "inputs":inputs,"scrolls":scrolls,"lost":lost,"ns":work,"worker":batches,"gpu":gpu,
            "cache":{"textEntries":s.text_cache_entries(),"softwareBytes":s.render_cache_bytes()},
            "layoutPasses":stats.layout_passes,"collected":stats.collected});
        eprintln!("{entry}");
        self.syncs=0;
        self.sync_ns=0;
    }
}
// @provider_code
struct WindowState {
    // @provider_state
    frame_trace:Option<FrameTrace>,
    // @watch_state
    bridge: Bridge,
    live: Live,
    clipboard: Option<desktop::SystemClipboard>,
    watchdog: Option<(std::time::Instant,ui::ClockId)>,
    // Short visual coalescing window, independent of the worker timeout.
    release_until: Option<std::time::Instant>,
    clocks: BTreeMap<usize, ui::ClockId>,
    failure: Option<String>,
}
impl WindowState {
    fn fail(&mut self, e: impl std::fmt::Display) {
        eprintln!("Native host: {e}");
        self.failure = Some(e.to_string());
        self.bridge.session.worker.cancel();
    }
    fn sync(&mut self, scene: &mut Scene) {
        self.sync_sampled(scene, None);
    }
    fn sync_sampled(&mut self, scene: &mut Scene, sampled: Option<Interaction>) {
        if let Err(e)=self.bridge.replace_hint(&self.live,scene){self.fail(e);return;}
        let start=self.frame_trace.as_ref().map(|_|std::time::Instant::now());
        match self.bridge.request_rows(&self.live,scene){
            Ok(true)=>return,
            Err(e)=>{self.fail(e);return},
            Ok(false)=>{}
        }
        self.release_until=None;
        let result=self.live.sync_sampled(scene,&self.bridge.model,sampled);
        // @provider_sync
        if let (Some(start),Some(trace))=(start,self.frame_trace.as_mut()){
            trace.syncs+=1;
            trace.transaction+=1;
            trace.sync_ns+=start.elapsed().as_nanos() as u64;
        }
        if let Err(e) = result {
            self.fail(e);
        } else {
            match self.bridge.session.worker.commit_view() {
                Ok(true)=>self.bridge.deadline=std::time::Instant::now()+Duration::from_secs(2),
                Ok(false)=>{},
                Err(e)=>self.fail(e),
            }
        }
    }
}

fn observe(view: &mut WindowState, scene: &mut Scene) {
    if !view.bridge.mounted || view.failure.is_some() {
        return;
    }
    if let Err(e) = view.bridge.keyboard(&view.live, scene) {
        view.fail(e);
        return;
    }
    match view.bridge.edits(&view.live, scene) {
        Ok(dirty) if dirty => view.sync(scene),
        Err(e) => view.fail(e),
        _ => {}
    }
}

fn prepare(state: &Rc<RefCell<WindowState>>, scene: &mut Scene) {
    let mut view = state.borrow_mut();
    observe(&mut view, scene);
    if view.failure.is_some(){return}
    // Mount hooks need the first captured viewport and a connected wake endpoint.
    if !view.bridge.mounted && view.bridge.app.viewport().is_none(){return}
    // Worker replies wake the desktop. Only a real deadline needs a timer.
    if !view.bridge.due_ticks.is_empty() || view.bridge.session.worker.queued() != 0 || view.bridge.session.worker.busy() {
        match view.bridge.frame() {
            Ok(true) => view.sync(scene),
            Ok(false) => {}
            Err(e) => view.fail(e),
        }
        if view.failure.is_some() { return; }
    }
    if !view.bridge.mounted {drop(view);watchdog(scene,state);return}
    // @watch_update
    {
        let WindowState {
            bridge, clipboard, live, ..
        } = &mut *view;
        bridge.app.service_file_clipboard(|op| {
            use ruvue_runtime::app::FileClipboard as Request;
            use ui::{Clipboard, Transfer};
            if clipboard.is_none() {
                *clipboard = Some(desktop::SystemClipboard::open()?);
            }
            let system = clipboard.as_mut().unwrap();
            match op {
                Request::Write(paths) => system.write(Transfer::Files(paths)).map(|_| None),
                Request::Read => match system.read("application/x-file-list")? {
                    Transfer::Files(paths) => Ok(Some(paths)),
                    _ => Err("Expected a file list".into()),
                },
            }
        });
        let mut transfer=|op| {
            use ruvue_runtime::app::Clipboard as Request;
            use ui::{Clipboard, Transfer};
            if clipboard.is_none() {
                *clipboard = Some(desktop::SystemClipboard::open()?);
            }
            let system = clipboard.as_mut().unwrap();
            match op {
                Request::Write(text) => system.write(Transfer::Text(text)).map(|_| None),
                Request::Read => match system.read("text/plain")? {
                    Transfer::Text(text) if text.len() <= 1048576 => Ok(Some(text)),
                    _ => Err("Expected at most 1 MiB of text".into()),
                },
            }
        };
        bridge.app.service_clipboard(&mut transfer);
        if bridge.apply_host(live,scene,&mut transfer){observe(&mut view,scene);}
    }
    // The worker may have published while the UI thread was handling host
    // requests. Merge an available model patch with interaction invalidation.
    // Never wait for the worker, reorder events or cross a view commit barrier.
    let mut sampled = None;
    let pending = view.live.fixed.is_some() && view.bridge.session.worker.busy()
        && !view.bridge.session.worker.pending_commit();
    let mut sample = || view.live.sample_refresh(scene, &view.bridge.model, &mut sampled);
    let (refresh, claimed) = if pending && view.release_until.is_some() {
        view.bridge.reply_gate.sample(sample)
    } else {
        (sample(), false)
    };
    if refresh || claimed {
        let published = if pending {
            match view.bridge.frame() {
                Ok(changed) => changed,
                Err(e) => { view.fail(e); return; }
            }
        } else { false };
        // Do not paint a released button against a stale model just before
        // its activation reply. No waiting on the UI thread. Any actual
        // publication, later press, resize or timeout bypasses the deferral.
        let defer = !published && pending && view.bridge.session.worker.busy()
            && !view.bridge.session.worker.pending_commit()
            && view.release_until.is_some_and(|end| std::time::Instant::now() < end)
            && !view.live.viewport_changed(scene) && view.live.appearance == scene.appearance()
            && Interaction::press(scene).is_none();
        // frame() only polls the bridge here. Any later sync must resample.
        if published || (refresh && !defer) { view.sync_sampled(scene, sampled); }
        // A reply arriving during the local style update can still be drawn
        // in this frame, without presenting the old model first.
        if pending && view.failure.is_none() && view.bridge.session.worker.busy()
            && !view.bridge.session.worker.pending_commit()
        {
            match view.bridge.frame() {
                Ok(true) => view.sync(scene),
                Ok(false) => {}
                Err(e) => view.fail(e),
            }
        }
        if view.failure.is_some() {return;}
    }
    if let Err(e) = view.live.present_bitmaps(scene) { view.fail(e); return; }
    match view.live.images.pump(scene,false) {
        Ok(events) if !events.is_empty()=>{
            view.live.image_events(events);
            let view=&mut *view;
            if let Err(e)=view.bridge.keyboard(&view.live,scene){view.fail(e);return}
        }
        Ok(_)=>{},
        Err(e)=>view.fail(e),
    }
    if let Err(e)=view.bridge.native_message(None){view.fail(e);return}
    if !view.bridge.session.worker.busy() && (view.bridge.routes.interested(view.bridge.app.pending_web_sources())||view.bridge.session.worker.queued()>0){
        match view.bridge.frame(){
            Ok(true)=>view.sync(scene),
            Ok(false)=>{},
            Err(e)=>{view.fail(e);return}
        }
    }
    let WindowState{bridge,clocks,..}=&mut *view;
    let schedule=&bridge.routes.deadlines;
    clocks.retain(|i, clock| {
        if schedule.contains_key(i) {
            true
        } else {
            scene.stop(*clock);
            false
        }
    });
    for (&i, &(ms, repeat)) in schedule {
        if !clocks.contains_key(&i) {
            let weak = Rc::downgrade(state);
            let clock = scene
                .timer(
                    scene.root(),
                    Duration::from_millis(ms),
                    repeat,
                    move |s, _| {
                        let Some(state) = weak.upgrade() else { return };
                        let mut view = state.borrow_mut();
                        if view.failure.is_some() || !view.bridge.routes.deadlines.contains_key(&i) {
                            return;
                        }
                        view.bridge.due(i);
                        drop(view);
                        submit(s,&state);
                    },
                )
                .unwrap();
            clocks.insert(i, clock);
        }
    }
    drop(view);
    watchdog(scene,state);
}
fn submit(scene:&mut Scene,state:&Rc<RefCell<WindowState>>){
    let mut view=state.borrow_mut();
    if view.failure.is_some(){return}
    if !view.bridge.mounted && view.bridge.app.viewport().is_none(){return}
    match view.bridge.frame(){
        Ok(true)=>view.sync(scene),
        Ok(false)=>{},
        Err(e)=>view.fail(e)
    }
    drop(view);
    watchdog(scene,state);
}
fn watchdog(scene:&mut Scene,state:&Rc<RefCell<WindowState>>){
    let mut view=state.borrow_mut();
    let busy=view.failure.is_none()&&view.bridge.session.worker.busy();
    if !busy || view.release_until.is_some_and(|end| std::time::Instant::now() >= end) {
        view.release_until=None;
    }
    let deadline=view.release_until.map_or(view.bridge.deadline,|end|end.min(view.bridge.deadline));
    if busy && view.watchdog.is_some_and(|(d,_)|d==deadline){return}
    if let Some((_,id))=view.watchdog.take(){scene.stop(id);}
    if !busy{return}
    let weak=Rc::downgrade(state);
    let delay=deadline.saturating_duration_since(std::time::Instant::now()).max(Duration::from_micros(1));
    match scene.timer(scene.root(),delay,false,move |scene,_|{
        if let Some(state)=weak.upgrade(){
            state.borrow_mut().watchdog=None;
            submit(scene,&state);
        }
    }){
        Ok(id)=>view.watchdog=Some((deadline,id)),
        Err(e)=>view.fail(format!("Worker deadline: {e:?}")),
    }
}

use ruvue_runtime::app::{DesktopCommand,WindowLease};
type Presentation=Box<dyn FnMut(&Scene,&ui::Stats,&desktop::Wake,&WindowState)>;

fn dispatch_desktop(w:&desktop::Wake,cmd:DesktopCommand)->bool{
    match cmd{
        DesktopCommand::Open(options,lease)=>w.open_window(options.parent.is_some(),options.modal,move ||{
            let mut spec=make_window(options.title,(options.width,options.height),lease,Box::new(|_,_,_,_|{}));
            spec.initially_visible=options.show;
            spec
        }),
        DesktopCommand::Notify=>w.update(Vec::new),
        command=>system_windows::command(w,command)
    }
}

// A failing window must not terminate unrelated native clients mid-session.
thread_local!{static WINDOW_FAILURE:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
struct SessionEnd(Rc<RefCell<WindowState>>);
impl Drop for SessionEnd{
    fn drop(&mut self){if !shutdown_window(&self.0){WINDOW_FAILURE.set(true)}}
}
fn make_window(title:String,size:(u32,u32),lease:WindowLease,present:Presentation)->desktop::WindowSpec{
    let (scene,state,activate,prepare_frame,mut presented_frame)=desktop_parts(size,lease,|_,_|{},present);
    let end=SessionEnd(state);
    let mut spec=desktop::WindowSpec::new(title,scene);
    spec.activate=Box::new(activate);
    spec.before_render=prepare_frame;
    spec.presented=Box::new(move |s,stats,w|{
        let _keep=&end;
        presented_frame(s,stats,w)
    });
    spec
}
fn initial_title(s:&str)->String{s.to_owned()}
fn run_desktop(
    size:(u32,u32),
    present:impl FnMut(&Scene,&ui::Stats,&desktop::Wake,&WindowState)+'static
){
    // A watch process owns a single stdin stream and a single replaceable document.
    if std::env::var_os("RUVUE_VIEW_WATCH").is_some(){
        return run_desktop_with(size,None,|_,_|{},present)
    }
    let root=make_window(initial_title(TITLE,),size,WindowLease::root(Some(system_windows::driver())),Box::new(present));
    system_windows::run(root).unwrap();
    if WINDOW_FAILURE.replace(false){std::process::exit(1)}
}

fn desktop_parts(
    size:(u32,u32),
    registration:WindowLease,
    mut before:impl FnMut(&mut Scene,&mut WindowState)+'static,
    mut present:impl FnMut(&Scene,&ui::Stats,&desktop::Wake,&WindowState),
)->(Scene,Rc<RefCell<WindowState>>,impl FnMut(&mut Scene,Handle),
    Box<dyn FnMut(&mut Scene)>,impl FnMut(&Scene,&ui::Stats,&desktop::Wake)){
    let mut scene = Scene::new(size.0, size.1, 1.).unwrap();
    #[cfg(feature = "gpu")]
    scene.prefer_gpu(true);
    // @startup_scene
    let wake = Arc::new(OnceLock::<desktop::Wake>::new());
    let endpoint = wake.clone();
    let frame_trace=FrameTrace::start(&mut scene);
    let wakes=frame_trace.as_ref().map(|t|t.wakes.clone());
    let bridge = Bridge::start(false, |host|registration.bind(host), move || {
        if let Some(wakes)=&wakes {wakes.fetch_add(1,std::sync::atomic::Ordering::Relaxed);}
        if let Some(w) = endpoint.get() {
            w.update(Vec::new);
        }
    })
    .unwrap();
    let mut bridge=bridge;
    if frame_trace.is_some(){bridge.session.worker.set_profiling(true);bridge.binding_ns=Some(0);}
    // @startup_state
    let mut live = Live::new();
    bridge.connect_listeners(&mut live);
    let state = Rc::new(RefCell::new(WindowState {
        bridge,
        live,
        // @provider_init
        frame_trace,
        // @watch_init
        clipboard: None,
        watchdog: None,
        release_until: None,
        clocks: BTreeMap::new(),
        failure: None,
    }));
    let endpoint=wake.clone();
    state.borrow_mut().live.images.wake(move || {
        if let Some(w)=endpoint.get(){w.update(Vec::new);}
    });
    watchdog(&mut scene,&state);
    // @startup_window
    let input = state.clone();
    let presented = state.clone();
    let frame = state.clone();
    let activate = move |s: &mut Scene, h: Handle| {
        let mut view = input.borrow_mut();
        if view.failure.is_some() {
            return;
        }
        observe(&mut view, s);
        let WindowState { bridge, live, .. } = &mut *view;
        match bridge.input(live, h) {
            Ok(true) => view.sync(s),
            Ok(false) => {}
            Err(e) => view.fail(e),
        }
        let WindowState { bridge, live, .. } = &mut *view;
        if let Err(e)=bridge.keyboard(live, s) { view.fail(e); }
        // Only an actual activation with queued work can defer release.
        // The ordinary worker wake ends it early. The existing watchdog
        // supplies a one-shot repaint for slow, blocked or no-op handlers.
        view.release_until = (view.live.fixed.is_some()
            && view.live.interaction.is_some_and(|old| old.press.is_some())
            && view.bridge.session.worker.queued() != 0)
            .then(|| std::time::Instant::now() + Duration::from_millis(4));
        drop(view);
        submit(s,&input);
    };
    let prepare_frame = move |s: &mut Scene| {
        before(s, &mut frame.borrow_mut());
        prepare(&frame, s);
        // @startup_prepare
    };
    let presented_frame = move |s: &Scene, stats: &ui::Stats, w: &desktop::Wake| {
        // @startup_present
        #[cfg(feature = "gpu")]
        require_hardware(stats);
        if wake.get().is_none() && wake.set(w.clone()).is_ok(){
            let mut host=presented.borrow_mut();
            host.bridge.native.attach(w.clone());
            let proxy = w.clone();
            host.bridge.app.connect(move |op| {
                use desktop::WindowCommand as W;
                use ruvue_runtime::app::WindowCommand::*;
                proxy.command(match op {
                    Title(t) => W::Title(t),
                    Minimize(b) => W::Minimize(b),
                    Maximize(b) => W::Maximize(b),
                    Frame(p,s) => W::Frame(p,s),
                    Focus => W::Focus,
                    Visible(b) => W::Visible(b),
                    Drag => W::Drag,
                    Decorations(b) => W::Decorations(b),
                    Resizable(b) => W::Resizable(b),
                    FrameLimits(pair) => W::FrameLimits(pair),
                    Topmost(on) => W::Topmost(on),
                    SkipTaskbar(on) => W::SkipTaskbar(on),
                    Icon(bytes) => W::Icon(bytes),
                    Fullscreen(b) => W::Fullscreen(b),
                    Monitor(i, p) => W::Monitor(i, p),
                    Limits(a, b) => W::Limits(a, b),
                    Resize([x, y]) => return proxy.resize(x, y),
                    Close => return proxy.close(),
                    UpdateInterval(ms) => {
                        return proxy.set_update_interval(Duration::from_millis(ms.into()));
                    }
                    Redraw => return proxy.request_redraw(),
                })
            });
            {
                let sender=w.clone();
                system_windows::attach(w,host.bridge.app.clone());
                registration.ready(move |cmd| sender.window_index().is_some() && dispatch_desktop(&sender,cmd));
            }
            match host.bridge.native_message(None){
                Err(e)=>host.fail(e),
                Ok(pending)=>if pending||!host.bridge.mounted||host.live.images.pending()||host.live.has_bitmaps(){w.update(Vec::new);}
            }
        }
        let mut view = presented.borrow_mut();
        // @watch_present
        let mounted=view.live.mounted.len();
        let WindowState{frame_trace,bridge,..}=&mut *view;
        if let Some(trace)=frame_trace {
            trace.publish(s,stats,mounted,bridge.session.worker.profiled_submissions(),bridge.session.worker.take_profile(),bridge.binding_ns.replace(0).unwrap_or_default());
        }
        view.bridge.capture_host(&view.live,s,stats,stats.present_time);
        if view.bridge.mounted && !view.bridge.session.worker.busy() && view.bridge.routes.interested(view.bridge.app.pending_web_sources()){
            w.update(Vec::new);
        }
        if view.failure.is_none() && view.bridge.mounted {
            let WindowState { bridge, live, .. } = &mut *view;
            match bridge.layout_events(live, s) {
                Ok(true) => { w.update(Vec::new); }
                Ok(false) => {}
                Err(e) => view.fail(e),
            }
        }
        if view.failure.is_some() {
            w.close();
        } else if view.bridge.mounted {
            #[cfg(feature = "gpu")]
            if std::env::var_os("RUVUE_GRAPHICS_TRACE").is_some() {
                eprintln!("graphics-present paths={} readback={} uploads={} renderer={}",
                    stats.gpu_paths, stats.gpu_readback_bytes, stats.gpu_upload_bytes,
                    stats.gpu_renderer.as_deref().unwrap_or_default());
            }
            present(s, stats, w, &view);
        }
    };
    (scene,state,activate,Box::new(prepare_frame),presented_frame)
}
fn run_desktop_with(
    size: (u32, u32),
    scale: Option<f32>,
    before: impl FnMut(&mut Scene, &mut WindowState) + 'static,
    present: impl FnMut(&Scene, &ui::Stats, &desktop::Wake, &WindowState),
) {
    let (scene,state,activate,prepare_frame,presented_frame)=desktop_parts(size,WindowLease::root(None),before,present);
    match scale {
        Some(scale) => desktop::run_with_frame_at_scale(
            TITLE,
            scene,
            scale,
            activate,
            prepare_frame,
            presented_frame,
        ),
        None => desktop::run_with_frame(TITLE, scene, activate, prepare_frame, presented_frame),
    }
    .unwrap();
    if !shutdown_window(&state){std::process::exit(1)}
}
fn shutdown_window(state:&Rc<RefCell<WindowState>>)->bool{
    let mut view = state.borrow_mut();
    if let Err(error) = view.bridge.session.worker.shutdown(std::time::Duration::from_secs(2)) {
        eprintln!("Component shutdown: {error:?}");
        return false
    }
    view.failure.is_none()
}
