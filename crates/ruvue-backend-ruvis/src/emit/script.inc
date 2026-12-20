use ruvue_runtime::{
    Error as ScriptError, HostSession, Kind, Policy, Result as ScriptResult, UiHost,
    Value, Worker,
};
use std::{
    cell::RefCell,
    rc::Rc,
    sync::{Arc, OnceLock},
    time::Duration,
};

// @engine
struct Slots {
    values: Vec<Value>,
    dirty: BTreeSet<usize>,
}
struct Host;
impl UiHost for Host {
    type View = RefCell<Slots>;
    fn snapshot(&self, v: &Self::View) -> ScriptResult<Vec<Value>> {
        Ok(v.borrow().values.clone())
    }
    fn changes(
        &self,
        v: &Self::View,
        send: &mut dyn FnMut(usize, Value) -> ScriptResult<()>,
    ) -> ScriptResult<()> {
        let mut slots = v.borrow_mut();
        while let Some(i) = slots.dirty.first().copied() {
            send(i, slots.values[i].clone())?;
            slots.dirty.remove(&i);
        }
        Ok(())
    }
    fn apply(&self, v: &Self::View, i: usize, value: Value) -> ScriptResult<()> {
        let mut slots = v.borrow_mut();
        slots.values[i] = value;
        slots.dirty.remove(&i);
        Ok(())
    }
}
struct Bridge {
    binding_ns:Option<u64>,
    app:ruvue_runtime::app::Host,
    effects:RefCell<WebEffects>,
    frame_serial:std::cell::Cell<u32>,
    web_frames:WebFrames,
    web_dirty:std::cell::Cell<bool>,
    ports:RefCell<script_tools::Ports>,
    // @task_field
    native: ruvue_runtime::NativeHub,
    routes: ruvue_runtime::tasks::Routes,
    due_ticks:Vec<usize>,
    pending_ticks:BTreeSet<usize>,
    session: HostSession<Host>,
    slots: RefCell<Slots>,
    model: Model,
    mounted: bool,
    deadline: std::time::Instant,
}
impl Bridge {
// @start
        let values = KINDS
            .iter()
            .map(|kind| match kind {
                Kind::Bool => Value::Bool(false),
                Kind::String => Value::String(String::new()),
                _ => Value::Number(0.0),
            })
            .collect();
        let slots = RefCell::new(Slots {
            values,
            dirty: BTreeSet::new(),
        });
        let native=ruvue_runtime::NativeHub::new(wake);
        let notifier=native.port();
// @mount
        let signal=native.port();
        app.wake_ui(move||signal.notify());
        Ok(Self {
            effects:Default::default(),frame_serial:Default::default(),web_frames:Default::default(),
            web_dirty:Default::default(),
            binding_ns:None,
            app,
            ports:Default::default(),
            // @task_init
            native,
            session: HostSession { worker, host: Host },
            routes: Default::default(),due_ticks:Vec::new(),pending_ticks:BTreeSet::new(),
            slots,
            model: Model::default(),
            mounted: false,
            deadline: std::time::Instant::now() + Duration::from_secs(2),
        })
    }
    fn publish(&mut self, patch: Vec<(usize, u64, Value)>) -> ScriptResult<bool> {
        // @task_clocks
        // @native_ack
        if self.mounted && patch.is_empty() && !self.session.worker.pending_commit() {
            return Ok(false);
        }
        let mut changed: BTreeSet<_> = patch.iter().map(|p| p.0).collect();
        if !self.mounted {
            changed.extend(0..KINDS.len());
        }
        let binding_start=self.binding_ns.map(|_|std::time::Instant::now());
        self.session.publish(&self.slots, patch)?;
        let slots = self.slots.borrow();
        Self::project(&mut self.model,&mut self.routes,&slots,changed)?;
        if let (Some(start),Some(ns))=(binding_start,&mut self.binding_ns){*ns+=start.elapsed().as_nanos() as u64;}
        // @surface_publish
        self.mounted = true;
        Ok(true)
    }
    fn project(model:&mut Model,routes:&mut ruvue_runtime::tasks::Routes,slots:&Slots,changed:BTreeSet<usize>)->ScriptResult<()> {
        for i in changed {
            let name = SLOTS[i];
            let value = &slots.values[i];
            if let Some(bit) = FLAGS.iter().position(|s| *s == i) {
                model.switches &= !(1 << bit);
                if *value == Value::Bool(true) {
                    model.switches |= 1 << bit;
                }
            }
            let raw = match value {
                Value::String(s) => s.clone(),
                Value::Bool(b) => b.to_string(),
                Value::Number(n) => n.to_string(),
                _ => return Err(ScriptError::Type(format!("Invalid value for {name}"))),
            };
            if name == "__rvSchedule" {
                let (timers,sources):(Vec<(usize,u64,bool)>,u8)=serde_json::from_str(&raw).map_err(|e|ScriptError::Type(e.to_string()))?;
                routes.deadlines=timers.into_iter().map(|(id,ms,repeat)|(id,(ms,repeat))).collect();
                routes.script=sources;
                continue;
            }
            if ARRAYS.contains(&name) {
                // @native_delta
                let rows: Vec<BTreeMap<String, serde_json::Value>> = serde_json::from_str(&raw)
                    .map_err(|e| ScriptError::Type(format!("{name}: {e}")))?;
                let mut list = Vec::with_capacity(rows.len());
                for row in rows {
                    let mut item = Row::new();
                    for (key, value) in row {
                        let text = match value {
                            serde_json::Value::String(v) => v,
                            serde_json::Value::Number(_) | serde_json::Value::Bool(_) => {
                                value.to_string()
                            }
                            _ => {
                                return Err(ScriptError::Type(format!(
                                    "Expected scalar field {name}.{key}"
                                )));
                            }
                        };
                        item.insert(key, text);
                    }
                    list.push(item);
                }
                // @nested_lists
                model.lists.insert(name.into(), list);
            } else {
                model.fields.insert(name.into(), raw);
            }
        }
        Ok(())
    }
    fn dispatch_ready(&mut self)->ScriptResult<bool>{
        if self.session.worker.busy()||self.session.worker.pending_commit(){return Ok(false)}
        let changes=self.app.take_web_ready();
        if changes==0{return Ok(false)}
        let mut routes=vec![Value::Number(changes.into())];
        routes.extend(self.routes.web.iter().filter_map(|(&id,&mask)|(changes&mask!=0).then_some(Value::Number(id as f64))));
        if routes.len()==1 && changes&self.routes.script==0{return Ok(false)}
        match self.session.worker.push("__rvWebReady",routes,Policy::Ordered){
            Ok(())=>Ok(true),
            Err(ScriptError::Busy)=>{self.app.mark_web_ready(changes);Ok(false)}
            Err(e)=>Err(e)
        }
    }
    fn due(&mut self,id:usize){
        if self.pending_ticks.insert(id){self.due_ticks.push(id)}
    }
    fn dispatch_ticks(&mut self)->ScriptResult<()> {
        if self.due_ticks.is_empty() || self.session.worker.busy() || self.session.worker.pending_commit(){return Ok(())}
        let args:Vec<_>=self.due_ticks.iter().filter(|id|self.routes.deadlines.contains_key(id))
            .map(|&id|Value::Number(id as f64)).collect();
        if !args.is_empty(){
            match self.session.worker.push("__rvClockTick",args,Policy::Ordered){
                Ok(())=>{},
                Err(ScriptError::Busy)=>return Ok(()),
                Err(e)=>return Err(e),
            }
        }
        self.due_ticks.clear();
        self.pending_ticks.clear();
        Ok(())
    }
    fn tick(&mut self, i: usize) -> ScriptResult<()> {
        self.session.worker.push(
            "__rvClockTick",
            vec![Value::Number(i as f64)],
            Policy::Ordered,
        )?;
        Ok(())
    }
    fn keyboard(&mut self, live: &Live, scene: &mut Scene) -> ScriptResult<()> {
        // @dom_route_focus
        for routed in live.keys.borrow_mut().drain(..) {
            let (event, key, version) = match routed {
                // @dom_route_dispatch
                // @pick_dispatch
                RoutedCall::Keyboard(event, row, edge, code) => {
                    let mut args=vec![Value::String(event.into()),Value::String(row),Value::String(edge.key),Value::String(code)];
                    args.extend([edge.shift,edge.ctrl,edge.alt,edge.meta,edge.repeat].map(Value::Bool));
                    // @keyboard_payload
                    continue;
                }
                RoutedCall::Choice(event,key,h,version,checked)=>{
                    if !live.mounted.get(&key).is_some_and(|m|m.handle==h && m.generation==version){continue;}
                    if !live.commit_choice(&key,h,checked){continue;}
                    (event,key.1,version)
                }
                RoutedCall::Key(event, key, version) => (event, key, version),
            };
            let args = if let Some(generation) = version {
                vec![Value::String(key), Value::String(generation)]
            } else if !key.is_empty() && event.starts_with("__rvRowExpr") {
                // Keep ordinary keyboard callbacks zero-argument.
                vec![Value::String(key)]
            } else {
                vec![]
            };
            self.session
                .worker
                .push(handler(event), args, Policy::Ordered)?;
        }
        let actions = std::mem::take(&mut live.navigation.borrow_mut().pending);
        for action in actions {
            match action {
                Route::Focus(h, select) => {
                    scene.dispatch(ui::Input::Focus(h));
                    if select && scene.focused() == Some(h) {
                        // Arrow navigation activates a radio through the same
                        // cancelable click path as a pointer or Space.
                        if live.listeners.get(&h).is_some_and(|k|live.specs[k.0].radio_group.is_some()) {
                            if scene.dispatch(ui::Input::Click(h)) == Some(h) {
                                self.input(live, h)?;
                            }
                        } else {
                            self.input(live, h)?;
                        }
                    }
                }
                Route::Form(h) => self.form_action(live,scene,h)?,
                Route::Dismiss(h) => {
                    if scene.active_popup() == Some(h) {
                        scene.dismiss();
                    }
                }
            }
        }
        Ok(())
    }
    // Only advance the observation after the worker accepted its sample.
    fn queue_layout(&mut self,name:&'static str,args:Vec<Value>)->ScriptResult<bool>{
        match self.session.worker.push(name,args,Policy::Ordered){
            Ok(())=>Ok(true),
            Err(ScriptError::Busy)=>Ok(false),
            Err(e)=>Err(e)
        }
    }
    fn layout_events(&mut self, live: &mut Live, scene: &Scene) -> ScriptResult<bool> {
        let mut sent = false;
        // @dom_route_flush
        // @frame_batch
        for key in &live.layout_keys {
            let Some(node) = live.mounted.get_mut(key) else { continue };
            let Some(observation) = &mut node.observation else { continue };
            let spec=&live.specs[key.0];
            let bounds = scene.layout_bounds(node.handle)
                .map_err(|e| ScriptError::Script(format!("Layout query: {e:?}")))?;
            if let Some(event)=spec.viewport_event {
                let (x,max_x)=scene.horizontal_range(node.handle).unwrap_or_default();
                let (y,max_y)=scene.scroll_range(node.handle).unwrap_or_default();
                let [_,_,width,height]=bounds.unwrap_or_default();
                let sample=([x,y,max_x,max_y,width.into(),height.into()],bounds.is_some(),scene.clip_bounds(node.handle).map_err(|e| ScriptError::Script(format!("Clip query: {e:?}")))?.map(|clip|clip.edges()).unwrap_or_default());
                if observation.viewport!=Some(sample) {
                    let mut args=vec![Value::String(event.into()),Value::String(key.1.clone())];
                    args.extend(sample.0.map(Value::Number));
                    args.push(Value::Bool(sample.1));
                    args.extend(sample.2.map(|v|Value::Number(v.into())));
                    // @viewport_payload
                    observation.viewport=Some(sample);
                    sent=true;
                }
            }
            let Some((name,_))=spec.layout_event else {continue};
            if observation.last == Some(bounds) { continue; }
            let mut args = vec![
                Value::String(name.into()),
                Value::String(key.1.clone()),
                observation.version.clone().map_or(Value::Null, Value::String),
            ];
            if let Some(rect) = bounds {
                args.extend(rect.map(|n| Value::Number(n.into())));
            } else {
                args.push(Value::Null);
            }
            if !self.queue_layout("__rvLayout",args)?{return Ok(true)}
            observation.last = Some(bounds);
            sent = true;
        }
        Ok(sent)
    }
    fn image_events(&mut self, events: Vec<ImageEvent>) -> ScriptResult<()> {
        for (name,key,version) in events {
            let args=if let Some(version)=version{vec![Value::String(key),Value::String(version)]}
                else if key.is_empty(){vec![]}else{vec![Value::String(key)]};
            self.session.worker.push(handler(name),args,Policy::Ordered)?;
        }
        Ok(())
    }
    fn form_action(&mut self, live: &Live, scene: &mut Scene, h: Handle) -> ScriptResult<()> {
        let Some(key) = live.order.iter().find(|k|live.mounted[*k].handle==h) else {return Ok(())};
        let Some(owner) = live.form_owner(key) else {return Ok(())};
        let controls: Vec<_> = live.order.iter().filter(|k|live.form_owner(k)==Some(owner)).collect();
        let mut submitter=Some(h);
        // Implicit submission uses the first submitter in document order.
        // A disabled default button blocks submission even when another exists.
        if live.specs[key.0].editor.is_some() {
            if let Some(k) = controls.iter().copied().find(|k|live.specs[k.0].button_action==Some("submit")) {
                let m = &live.mounted[k];
                if m.disabled { return Ok(()); }
                if scene.dispatch(ui::Input::Click(m.handle))!=Some(m.handle){return Ok(());}
                submitter=Some(m.handle);
            } else {
                if controls.iter().filter(|k| {
                    let t=&live.specs[k.0]; t.editor.is_some() && !t.multiline
                }).count()>1 { return Ok(()); }
                submitter=None;
            }
        }
        let reset=live.specs[key.0].button_action==Some("reset");
        let skip_validation=live.specs[owner.0].no_validate || submitter.is_some_and(|target|
            controls.iter().any(|k|live.mounted[*k].handle==target && live.specs[k.0].no_validate));
        if !reset && !skip_validation {
            let mut invalid=false;
            let mut report=None;
            for &k in &controls {
                let t=&live.specs[k.0];
                let m=&live.mounted[k];
                if m.disabled || m.readonly || !m.semantics.required {continue;}
                let missing=if t.editor.is_some() {
                    scene.editor(m.handle).is_some_and(|e| e.text().is_empty())
                } else if t.native_choice {
                    match t.role {
                        Some("checkbox")=> !m.state,
                        Some("radio")=> !controls.iter().any(|other| live.specs[other.0].radio_group==t.radio_group && live.mounted[*other].state),
                        Some("combobox")=> t.choice_model.and_then(|field|self.model.fields.get(field)).is_none_or(String::is_empty),
                        _=>false,
                    }
                } else {false};
                if missing {
                    invalid=true;
                    let prevented=false /* @invalid_event */;
                    if !prevented && report.is_none(){report=Some(m.handle);}
                }
            }
            if invalid {
                if let Some(target)=report {scene.dispatch(ui::Input::Focus(target));}
                return Ok(());
            }
        }
        let form=&live.mounted[owner];
        let _=submitter;
        // @dispatch_form_event
        if reset {
            // HTML reset changes the live value, not the application's model.
            // Do not synthesize input/change or echo the default as an edit.
            // In a radio group only the last authored checked option wins.
            let mut checked_groups=std::collections::HashSet::new();
            for &k in controls.iter().rev() {
                let spec=&live.specs[k.0];
                if let Some(reset)=spec.reset_action {
                    let node=&live.mounted[k];
                    let args=if let Some(generation)=&node.generation {
                        vec![Value::String(k.1.clone()),Value::String(generation.clone())]
                    } else if !k.1.is_empty() && reset.starts_with("rvOn"){vec![Value::String(k.1.clone())]} else {vec![]};
                    self.session.worker.push(handler(reset),args,Policy::Ordered)?;
                    continue;
                }
                if spec.native_choice && matches!(spec.role,Some("checkbox"|"radio")) {
                    let node=&live.mounted[k];
                    let mut resets=live.reset_choices.borrow_mut();
                    let baseline=resets.get(&node.handle).map_or(node.state,|v|v.0);
                    let mut reset=spec.default_value==Some("checked");
                    if reset && let Some(group)=spec.radio_group {
                        let row=radio_owner(group,&k.1).map_err(ScriptError::Script)?;
                        reset=checked_groups.insert((group,row));
                    }
                    if baseline!=reset {resets.insert(node.handle,(baseline,reset));}
                    else {resets.remove(&node.handle);}
                    live.choice_dirty.set(true);
                    continue;
                }
                if spec.editor.is_none(){continue;}
                let node=&live.mounted[k];
                scene.reconcile_editor(node.handle,spec.default_value.unwrap_or(""))
                    .map_err(|e|ScriptError::Script(format!("Reset editor: {e:?}")))?;
                node.reset_editor.set(true);
                // @discard_reset_draft
                // @clear_change_baseline
            }
        }
        Ok(())
    }
    fn input(&mut self, live: &Live, h: Handle) -> ScriptResult<bool> {
        if live.listeners.get(&h).is_some_and(|k| {
            !live.mounted[k].disabled && matches!(live.specs[k.0].button_action,Some("submit"|"reset")) && live.form_owner(k).is_some()
        }) {
            live.navigation.borrow_mut().pending.push(Route::Form(h));
        }
        let mut call = None;
        if !live.dispatch(&mut self.model, h, |_, event, key| {
            call = Some((handler(event), key.to_owned()))
        }) {
            return Ok(false);
        }
        if let Some((name, key)) = call {
            let version = live
                .listeners
                .get(&h)
                .and_then(|k| live.mounted.get(k))
                .and_then(|m| m.generation.clone());
            let args = if let Some(version) = version {
                vec![Value::String(key), Value::String(version)]
            } else if key.is_empty() {
                vec![]
            } else {
                vec![Value::String(key)]
            };
            self.session.worker.push(name, args, Policy::Ordered)?;
            Ok(false)
        } else {
            {
                let mut slots = self.slots.borrow_mut();
                for (bit, &index) in FLAGS.iter().enumerate() {
                    let on = self.model.switches & (1 << bit) != 0;
                    if slots.values[index] != Value::Bool(on) {
                        slots.values[index] = Value::Bool(on);
                        slots.dirty.insert(index);
                        self.model
                            .fields
                            .insert(SLOTS[index].into(), on.to_string());
                    }
                }
            }
            self.session.observe(&self.slots)?;
        // @refresh
            Ok(true)
        }
    }
    // A new trigger can open before the previous hide timer expires. Publish
    // native dismissal while the previous instance and its listener still exist.
    fn replace_hint(&mut self, live: &Live, scene: &mut Scene) -> ScriptResult<bool> {
        let Some(old) = scene.active_hint() else { return Ok(false) };
        let Some(key) = live.popups.iter().find(|k| live.mounted[*k].handle == old) else {
            return Ok(false);
        };
        let open = |t: &Template| t.hint && t.popup.is_some_and(|(id, ..)|
            self.model.fields.get(id).is_some_and(|v| v == "true"));
        if open(&live.specs[key.0]) && live.specs.iter().enumerate().any(|(i,t)| i != key.0 && open(t)) {
            scene.dismiss_hint();
            return self.edits(live, scene);
        }
        Ok(false)
    }
    // Read committed values only. Preedit and selection stay in Ruvis.
    fn edits(&mut self, live: &Live, scene: &Scene) -> ScriptResult<bool> {
        let mut slots = self.slots.borrow_mut();
        let mut updates = Vec::new();
        let mut closed = Vec::new();
        let mut inputs = Vec::new();
        let mut notify = |key: &Key, node: &Mounted, value: Value| {
            if let Some((site, local)) = live.specs[key.0].model_owner
                && let Some(version) = &node.generation
            {
                updates.push(vec![
                    Value::Number(site as f64),
                    Value::String(key.1.clone()),
                    Value::String(version.clone()),
                    Value::String(local.into()),
                    value,
                ]);
            }
        };
        // Native dismissal can remove just the leaf (Escape) or a whole
        // chain (Tab, blur, outside press). Publish each close inside-out.
        for key in live.popups.iter().rev() {
            let Some((field, ..)) = live.specs[key.0].popup else {
                continue;
            };
            let node = &live.mounted[key];
            if scene.properties(node.handle).is_ok() {
                continue;
            }
            let i = SLOTS.iter().position(|&s| s == field).unwrap();
            notify(key, node, Value::Bool(false));
            if let Some(event) = live.specs[key.0].close {
                let args = node
                    .generation
                    .as_ref()
                    .map(|v| vec![Value::String(key.1.clone()), Value::String(v.clone())])
                    .unwrap_or_default();
                closed.push((event, args));
            }
            slots.values[i] = Value::Bool(false);
            slots.dirty.insert(i);
            self.model.fields.insert(field.into(), "false".into());
        }
        for key in &live.editors {
            let node = &live.mounted[key];
            let Some(field) = live.specs[key.0].editor else {
                continue;
            };
            let Some(editor) = scene.editor(node.handle) else {
                continue;
            };
            let text = editor.text();
            if node.reset_editor.get() {
                if text==live.specs[key.0].default_value.unwrap_or("") {continue;}
                node.reset_editor.set(false);
            }
            if live.specs[key.0].lazy_editor {continue;}
            // @native_input
            if node.text.as_deref() == Some(text) {
                continue;
            }
            // @native_draft
            if let Some(event) = live.specs[key.0].editor_input {
                inputs.push(vec![Value::String(event.into()),Value::String(key.1.clone()),
                    Value::String(node.generation.clone().unwrap_or_default()),Value::String(text.into())]);
            } else {
                notify(key, node, Value::String(text.into()));
            }
            // A row edit travels with its stable key, never a scalar mirror slot.
            if field.starts_with('.') {continue}
            let i = SLOTS.iter().position(|&s| s == field).unwrap();
            slots.values[i] = Value::String(text.into());
            slots.dirty.insert(i);
            self.model.fields.insert(field.into(), text.into());
        }
        let reset=live.choice_dirty.replace(false);
        if slots.dirty.is_empty() && closed.is_empty() && inputs.is_empty() {
            return Ok(reset);
        }
        drop(slots);
        self.session.observe(&self.slots)?;
        for args in updates {
            self.session
                .worker
                .push("__rvNativeModel", args, Policy::Ordered)?;
        }
        for args in inputs {
            self.session.worker.push("__rvEditorInput", args, Policy::Ordered)?;
        }
        for (event, args) in closed {
            self.session
                .worker
                .push(handler(event), args, Policy::Ordered)?;
        }
        // @refresh
        Ok(true)
    }
    fn native_message(&mut self, wait:Option<Duration>)->ScriptResult<bool>{
        // @task_ready
        if let Some(message)=self.native.next_message(wait).map_err(ScriptError::Script)?{
            self.session.worker.push("__rvNativeDeliver",vec![Value::String(message)],Policy::Ordered)?;
            Ok(true)
        }else{Ok(false)}
    }
    fn frame(&mut self) -> ScriptResult<bool> {
        if self.session.worker.queued()==0{self.native_message(None)?;}
        let changed = match self.session.worker.poll()? {
            Some(patch) => self.publish(patch)?,
            None => false,
        };
        if self.session.worker.busy() && std::time::Instant::now() >= self.deadline {
            self.session.worker.cancel();
            return Err(ScriptError::Script("Script frame timed out".into()));
        }
        self.dispatch_ticks()?;
        self.dispatch_ready()?;
        if !self.session.worker.pending_commit() && !self.session.worker.busy() && self.session.worker.queued() > 0 {
            self.deadline = std::time::Instant::now() + Duration::from_secs(2);
            self.session.worker.submit()?;
        }
        Ok(changed)
    }
    #[allow(dead_code)]
    fn settle(&mut self,live:&mut Live,scene:&mut Scene,progress:&std::sync::mpsc::Receiver<()>) -> ScriptResult<bool> {
        let mut changed = false;
        let deadline=std::time::Instant::now()+Duration::from_secs(5);
        loop {
            // A rejected mount can already have stopped the worker. Consume
            // its pending projection diagnostic before submitting more work.
            if !self.session.worker.busy() {
                self.session.worker.submit()?;
            }
            if !self.session.worker.busy() {
                let remaining=deadline.saturating_duration_since(std::time::Instant::now());
                if remaining.is_zero(){return Err(ScriptError::Script("Native settlement timed out".into()))}
                if self.native_message(Some(remaining))?{continue}
                return Ok(changed);
            }
            // The offline UI owns Scene even while awaiting script completion.
            let patch=loop {
                if let Some(patch)=self.session.worker.poll()? {break patch}
                if std::time::Instant::now()>=deadline {
                    self.session.worker.cancel();
                    return Err(ScriptError::Script("UI settlement timed out".into()));
                }
                if !self.service_web(live,scene){
                    if let Err(std::sync::mpsc::RecvTimeoutError::Disconnected)=progress.recv_timeout(deadline.saturating_duration_since(std::time::Instant::now())){
                        return Err(ScriptError::Closed)
                    }
                }
            };
            changed |= self.publish(patch)?;
            if self.session.worker.pending_commit(){return Ok(true);}
        }
    }
}
