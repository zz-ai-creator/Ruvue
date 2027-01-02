use serde_json::{Value as Json, json};
use ui::{Edit, Input};
type Check<T> = Result<T, String>;

#[cfg(not(feature = "native-view"))]
struct Bridge {
    model: Model,
}

// Nested phase times are inclusive. Worker times can overlap the UI thread.
#[derive(Default)]
struct Trace {
    lifecycle: [u64;2],
    compute_time: std::time::Duration,
    flow_time: std::time::Duration,
    scroll_time: std::time::Duration,
    collect_time: std::time::Duration,
    popup_time: std::time::Duration,
    reconcile_time: std::time::Duration,
    layout_passes: usize,
    collected: usize,
    culled_roots: usize,
    metric_hits: usize,
    metric_misses: usize,
    metric_bypasses: usize,
    metric_evictions: usize,
    shape_calls: usize,
    bridge: std::time::Duration,
    sync: std::time::Duration,
    render: std::time::Duration,
    layout: std::time::Duration,
    paint: std::time::Duration,
    text_layout: std::time::Duration,
    text_paint: std::time::Duration,
    measurements: usize,
    rasterized: usize,
    painted: usize,
    regions: usize,
    flushes: usize,
    syncs: usize,
}

struct Preview {
    trace: Option<Trace>,
    last_view: Option<(usize, Option<ui::Handle>)>,
    full_sync: bool,
    damage_pixels: u64,
    events: Vec<Json>,
    sequence: u64,
    input: ScenarioInput,
    scene: Scene,
    live: Live,
    bridge: Bridge,
    #[cfg(feature = "native-view")]
    progress: std::sync::mpsc::Receiver<()>,
    scale: f32,
    now: u64,
    due: BTreeMap<usize, u64>,
}

#[cfg(feature = "native-view")]
impl Drop for Preview {
    fn drop(&mut self) {
        self.bridge.app.close_preview();
        if let Err(error) = self.bridge.session.worker.shutdown(std::time::Duration::from_secs(2)) {
            ruvue_runtime::teardown::failure(format!("Preview shutdown: {error:?}"));
        }
    }
}

impl Preview {
    fn new(opts: &Json) -> Check<Self> {
        let scale = opts["scale"].as_f64().unwrap_or(1.) as f32;
        let dim =
            |k: &str, d: u32| (opts[k].as_f64().unwrap_or(d as f64) * scale as f64).round() as u32;
        // A headless scale changes output resolution. Choose one grid for
        // both the scene and CSS widths, including when the option is absent.
        let device_grid = opts["pixelGrid"].as_str() == Some("device");
        let create = if device_grid {
            /* @device_grid */ return Err("Renderer does not support device-pixel-grid".into())
        } else {
            /* @page_grid */ Scene::new
        };
        let scene = create(dim("width", SIZE.0), dim("height", SIZE.1), scale)
            .map_err(|e| format!("Invalid surface: {e:?}"))?;
        #[cfg(feature = "native-view")]
        let (notify,progress)=std::sync::mpsc::sync_channel(1);
        #[cfg(feature = "native-view")]
        let bridge = Bridge::start(opts["command"] == "test", |_|{}, move || {let _=notify.try_send(());}).map_err(|e| e.to_string())?;
        #[cfg(not(feature = "native-view"))]
        let bridge = Bridge {
            model: Model::default(),
        };
        let mut p = Self {
            #[cfg(feature = "native-view")]
            progress,
            trace: None,
            last_view: None,
            full_sync: opts["fullSync"].as_bool().unwrap_or(false),
            damage_pixels: 0,
            events: vec![],
            sequence: 0,
            input: ScenarioInput::default(),
            scene,
            scale,
            bridge,
            live: Live::new(),
            now: 0,
            due: BTreeMap::new(),
        };
        p.live.logical_border_grid = !device_grid;
        if opts["command"] == "measure" && std::env::var("RUVUE_TRACE").as_deref() == Ok("1") {
            p.trace = Some(Trace::default());
            p.live.profile = Some(SyncProfile::default());
            p.scene.set_render_timing(true);
            // Independent controls for paired native measurements only.
            let enabled = |name: &str| std::env::var_os(name).as_deref() != Some(std::ffi::OsStr::new("0"));
            p.scene.set_paint_only_updates(enabled("RUVUE_NATIVE_PAINT_ONLY"));
            p.scene.set_collection_pruning(enabled("RUVUE_NATIVE_PRUNE"));
            p.live.measure_without_navigation = !enabled("RUVUE_NATIVE_SCROLL_NAVIGATION");
            #[cfg(feature = "native-view")]
            p.bridge.session.worker.set_profiling(true);
        }
        if let Some(mode) = opts["motion"].as_str().filter(|s| *s != "system") {
            p.live.reduce_motion = mode == "reduce";
        }
        p.scene.set_clock_time(Some(p.input.origin));
        // Resolve the initial theme before mounting to avoid a spurious transition.
        let theme = opts["theme"].as_str().filter(|s| *s != "system");
        if let Some(theme) = theme {
            p.scene.set_appearance(if theme == "dark" {
                ui::Appearance::Dark
            } else {
                ui::Appearance::Light
            });
        }
        p.flush()?;
        if let Some(theme) = theme {
            let Some(h) = p.live.listeners.iter().find_map(|(h, k)| {
                p.live.specs[k.0]
                    .switch
                    .filter(|(_, label)| *label == "dark")
                    .map(|_| *h)
            }) else {
                return Ok(p);
            };
            if matches!(p.scene.semantics(h), Some((_, Role::Switch(true)))) != (theme == "dark") {
                p.activate(h)?;
                // Settle the theme transition without firing application timers.
                p.input.origin += std::time::Duration::from_secs(1);
                p.tick_scene(0);
                p.flush()?;
            }
        }
        Ok(p)
    }
    fn reset_trace(&mut self) {
        if self.trace.is_some() {
            self.trace = Some(Trace { lifecycle: self.scene.lifecycle_counts(), ..Trace::default() });
            self.live.profile = Some(SyncProfile::default());
            #[cfg(feature = "native-view")]
            self.bridge.session.worker.take_profile();
        }
    }
    fn action_trace(&mut self) -> Json {
        let t = self.trace.as_ref().unwrap();
        let l = self.live.profile.as_ref().unwrap();
        let ms = |d: std::time::Duration| d.as_secs_f64() * 1000.;
        let [mounts, retired] = self.scene.lifecycle_counts();
        // Count scene roots only during tracing. The accessibility tree omits
        // clipped rows and cannot be used to measure the resident scene.
        let row_roots = self.live.mounted.keys()
            .filter(|key|self.live.specs[key.0].list.is_some()).count();
        let mut data = json!({
            "bridgeMs":ms(t.bridge),"syncMs":ms(t.sync),"renderMs":ms(t.render),
            "planMs":ms(l.planning),"styleMs":ms(l.style),"planned":l.planned,"plannedRows":l.planned_rows,"sceneRowRoots":row_roots,"partialSyncs":l.partial,"fullReasons":l.fallback,"styled":l.styled,"editorCorrections":l.corrections,
            "layoutMs":ms(t.layout),"paintMs":ms(t.paint),"textLayoutMs":ms(t.text_layout),
            "textPaintMs":ms(t.text_paint),"measurements":t.measurements,"rasterized":t.rasterized,
            "painted":t.painted,"regions":t.regions,"flushes":t.flushes,"syncs":t.syncs
        });
        let work = json!({
            "mounted":mounts.wrapping_sub(t.lifecycle[0]),
            "disposed":retired.wrapping_sub(t.lifecycle[1]),
            "moved":l.moved,"reorderedParents":l.reordered_parents,
            "computeMs":ms(t.compute_time),
            "flowMs":ms(t.flow_time),
            "scrollMs":ms(t.scroll_time),
            "collectMs":ms(t.collect_time),
            "popupMs":ms(t.popup_time),
            "reconcileMs":ms(t.reconcile_time),
            "layoutPasses":t.layout_passes,
            "collected":t.collected,
            "culledRoots":t.culled_roots,
            "metricHits":t.metric_hits,
            "metricMisses":t.metric_misses,
            "metricBypasses":t.metric_bypasses,
            "metricEvictions":t.metric_evictions,
            "shapeCalls":t.shape_calls,
        });
        if let (Json::Object(dst), Json::Object(src))=(&mut data,work) {dst.extend(src);}
        #[cfg(feature = "native-view")]
        {
            let w = self.bridge.session.worker.take_profile();
            data["worker"] = json!({
                "queueMs":ms(w.queue),"executionMs":ms(w.execution),"transferMs":ms(w.transfer),
                "deliveryMs":ms(w.delivery),"events":w.events,"batches":w.batches,
                "patchEntries":w.patch_entries,"patchBytes":w.patch_bytes,"inputBytes":w.input_bytes,
                "evaluated":w.evaluated,"reused":w.reused,"native":w.native
            });
        }
        data
    }
    fn flush(&mut self) -> Check<()> {
        // Layout may move hover or transfer focus from a hidden control.
        // Share one same-clock retry so selector changes cannot spin.
        let mut checked_interaction = false;
        for _ in 0..64 {
            self.flush_state()?;
            #[cfg(feature="native-view")]
            if self.bridge.session.worker.commit_view().map_err(|e|e.to_string())? {
                continue;
            }
            if self.live.images.pending() {
                let events=self.live.images.pump(&mut self.scene,true)?;
                if !events.is_empty() {
                    #[cfg(feature="native-view")]
                    self.live.image_events(events);
                    continue;
                }
            }
            let focus = self.scene.focused();
            self.paint_frame()?;
            if !checked_interaction
                && (focus != self.scene.focused() || self.live.layout_hover_changed(&self.scene))
            {
                checked_interaction = true;
                continue;
            }
            #[cfg(feature="native-view")]
            if self.bridge.dispatch_ready().map_err(|e|e.to_string())? {continue;}
            #[cfg(feature="native-view")]
            if self.bridge.layout_events(&mut self.live, &self.scene).map_err(|e|e.to_string())? {
                continue;
            }
            return Ok(());
        }
        Err("Image or layout events did not settle after 64 passes".into())
    }
    fn flush_state(&mut self) -> Check<()> {
        let start = self.trace.as_ref().map(|_| std::time::Instant::now());
        #[cfg(feature = "native-view")]
        let dirty = {
            self.bridge.keyboard(&self.live, &mut self.scene).map_err(|e| e.to_string())?;
            let edited = self.bridge.edits(&self.live, &self.scene).map_err(|e| e.to_string())?;
            let mut published = self.bridge.settle(&mut self.live,&mut self.scene,&self.progress).map_err(|e| e.to_string())?;
            if self.bridge.replace_hint(&self.live,&mut self.scene).map_err(|e|e.to_string())? {
                self.bridge.settle(&mut self.live,&mut self.scene,&self.progress).map_err(|e|e.to_string())?;
                published=true;
            }
            for round in 0..32 {
                if !self.bridge.apply_host(&mut self.live,&mut self.scene,|_| Err("No desktop clipboard".into())) {break}
                if round==31 {return Err("Host commands did not settle".into())}
                self.bridge.keyboard(&self.live,&mut self.scene).map_err(|e|e.to_string())?;
                self.bridge.edits(&self.live,&self.scene).map_err(|e|e.to_string())?;
                self.bridge.settle(&mut self.live,&mut self.scene,&self.progress).map_err(|e|e.to_string())?;
                published=true;
            }
            self.due.retain(|i, _| self.bridge.routes.deadlines.contains_key(i));
            for (&i, &(ms, _)) in &self.bridge.routes.deadlines {
                self.due.entry(i).or_insert(self.now + ms);
            }
            edited || published
        };
        #[cfg(not(feature = "native-view"))]
        let dirty = false;
        self.collect_events()?;
        if let (Some(t), Some(start)) = (&mut self.trace, start) {
            t.bridge += start.elapsed();
            t.flushes += 1;
        }
        let start = self.trace.as_ref().map(|_| std::time::Instant::now());
        // A clean wheel event still renders native damage. Focus changes can alter
        // navigation even if no selector is watching the focused control.
        let switches = self.bridge.model.switches;
        if self.full_sync || dirty || self.last_view != Some((switches, self.scene.focused()))
            || self.live.needs_refresh(&self.scene, &self.bridge.model)
        {
            #[cfg(feature = "native-view")]
            if self.bridge.request_rows(&self.live,&self.scene)? {
                self.bridge.settle(&mut self.live,&mut self.scene,&self.progress).map_err(|e|e.to_string())?;
            }
            self.live.sync(&mut self.scene, &self.bridge.model)?;
            self.last_view = Some((switches, self.scene.focused()));
            if let Some(t) = &mut self.trace { t.syncs += 1; }
        }
        if let (Some(t), Some(start)) = (&mut self.trace, start) { t.sync += start.elapsed(); }
        Ok(())
    }
    fn paint_frame(&mut self) -> Check<()> {
        self.live.present_bitmaps(&mut self.scene)?;
        let start = self.trace.as_ref().map(|_| std::time::Instant::now());
        if self.trace.is_some() { self.scene.set_render_timing(true); }
        let stats = self.scene.render().map_err(|e| format!("Render failed: {e:?}"))?;
        #[cfg(feature="native-view")]
        self.bridge.capture_host(&self.live,&self.scene,&stats,None);
        if let (Some(t), Some(start)) = (&mut self.trace, start) {
            t.render += start.elapsed();
            t.layout += stats.layout_time;
            t.compute_time += stats.compute_time;
            t.flow_time += stats.flow_time;
            t.scroll_time += stats.scroll_time;
            t.collect_time += stats.collect_time;
            t.popup_time += stats.popup_time;
            t.reconcile_time += stats.reconcile_time;
            t.layout_passes += stats.layout_passes;
            t.collected += stats.collected;
            t.culled_roots += stats.culled_roots;
            t.metric_hits += stats.metric_hits;
            t.metric_misses += stats.metric_misses;
            t.metric_bypasses += stats.metric_bypasses;
            t.metric_evictions += stats.metric_evictions;
            t.shape_calls += stats.shape_calls;
            t.paint += stats.paint_time;
            t.text_layout += stats.text_layout_time;
            t.text_paint += stats.text_paint_time;
            t.measurements += stats.measurements;
            t.rasterized += stats.rasterized;
            t.painted += stats.painted;
            t.regions += stats.regions.len();
        }
        self.damage_pixels += stats.regions.iter().map(|r| {
            let [x,y,right,bottom] = r.edges();
            (right-x) as u64 * (bottom-y) as u64
        }).sum::<u64>();
        Ok(())
    }
    #[cfg(feature = "native-view")]
    fn queue_activation(&mut self, action: Option<Handle>) -> Check<()> {
        // A click can produce both routed listeners and a native action.
        self.bridge.keyboard(&self.live, &mut self.scene).map_err(|e| e.to_string())?;
        if let Some(h) = action {
            self.bridge.input(&self.live,h).map_err(|e| e.to_string())?;
        }
        Ok(())
    }
    fn activate(&mut self, h: Handle) -> Check<()> {
        #[cfg(feature = "native-view")]
        self.queue_activation(Some(h))?;
        #[cfg(not(feature = "native-view"))]
        self.live.dispatch(&mut self.bridge.model, h, |_, _, _| {});
        self.flush()
    }
    // Share one synthetic timeline between script tasks and native motion.
    fn tick_scene(&mut self, time: u64) {
        self.now = time;
        let now = self.input.origin + std::time::Duration::from_millis(time);
        self.scene.set_clock_time(Some(now));
        self.scene.tick(now);
    }
    fn advance(&mut self, ms: u64) -> Check<()> {
        let end = self.now + ms;
        #[cfg(feature = "native-view")]
        {
            let mut ticks = 0;
            while let Some((&i, &time)) = self.due.iter().min_by_key(|(i, t)| (**t, **i)) {
                if time > end {
                    break;
                }
                ticks += 1;
                if ticks > 10000 {
                    return Err("Too many timer events in one step".into());
                }
                self.tick_scene(time);
                let (period, repeat) = self.bridge.routes.deadlines[&i];
                if repeat {
                    self.due.insert(i, time + period);
                } else {
                    self.due.remove(&i);
                }
                self.bridge.tick(i).map_err(|e| e.to_string())?;
                self.flush()?;
            }
        }
        self.tick_scene(end);
        self.flush()
    }
    fn text(&self, h: Handle) -> Option<&str> {
        match self.scene.properties(h).ok()?.0 {
            Visual::Text(s, ..) => Some(s),
            _ => None,
        }
    }
    fn inspect_text(&self, h: Handle) -> Option<String> {
        if let Some(editor) = self.scene.editor(h).filter(|e| e.is_password()) {
            return Some(editor.display_text());
        }
        self.text(h).map(str::to_owned)
    }
    fn element_type(&self, index: usize) -> &'static str {
        let spec = &self.live.specs[index];
        if spec.editor.is_some() {
            if spec.multiline { "textarea" } else { "input" }
        } else if matches!(spec.source_tag, "table" | "thead" | "tbody" | "tr" | "th" | "td") {
            spec.source_tag
        } else if spec.label_for.is_some() {
            "label"
        } else if spec.popup.is_some() {
            "dialog"
        } else if spec.switch.is_some() {
            "switch"
        } else {
            TAGS[index]
        }
    }
    // Optional detail for paired native-window traces. Keep it out of timed
    // actions and the public tree. Match visible rows by key, never by index.
    fn window_trace(&self) -> Json {
        let id = |node| self.live.mounted.values()
            .find(|m| Some(m.handle) == node).map(|m| m.instance);
        let mut scroll = Vec::new();
        let mut nodes = Vec::new();
        for d in self.scene.display_list() {
            let h = d.node;
            let Some((k, m)) = self.live.mounted.iter().find(|(_, m)| m.handle == h) else {continue};
            if let Some((offset, max)) = self.scene.scroll_range(h) {
                scroll.push(json!({"id":m.instance, "offset":offset, "max":max}));
            }
            let state = self.scene.control_state(h).ok();
            let selection = self.scene.editor(h).filter(|e| !e.is_password()).map(|e|
                json!({"selected":e.selected(), "caret":e.text()[..e.position()].chars().count(),
                       "composing":e.composing(), "display":e.display_text()}));
            let epoch = None::<u64> /* @probe_epoch */;
            nodes.push(json!({"id":m.instance,"site":k.0,"path":k.row(),"epoch":epoch,
                "generation":m.generation,"clip":d.clip.edges(),"selection":selection,
                "focusVisible":state.as_ref().map(|s|s.focus_visible),
                "pressed":state.as_ref().map(|s|s.pressed)}));
        }
        json!({"focused":id(self.scene.focused()), "captured":id(self.scene.captured()),
            "hovered":id(self.scene.hovered()), "pressed":id(self.scene.pressed_node()),
            "modality":self.scene.last_input_modality().map(|v|format!("{v:?}")),
            "scroll":scroll, "nodes":nodes})
    }
    fn elements(&self) -> Vec<Json> {
        let snapshot = self.scene.snapshot().expect("rendered scene");

        let views: Vec<_> = snapshot.views.iter().map(|v|(v.draw.node,Some(v))).collect();
        // @semantic_empty_cells
        views.into_iter().map(|(h,view)|{
            let control = self.scene.semantics(h);
            let key=self.live.mounted.iter().find(|(_,m)|m.handle==h);
            let [x,y,r,b]=view.map(|v|v.draw.bounds.edges()).unwrap_or([0;4]);
            let logical=|n:i32|n as f32/self.scale;
            let (label,role,checked,expanded,selected)=match control{
                Some((label,role))=>{
                    let (name,state)=preview_role(role,key.map(|(k,_)|self.live.specs[k.0].source_tag));
                    (Some(label),Some(name),state,if let Role::Select(x)=role{Some(*x)}else{None},match role { Role::Option(x)|Role::Tab(x)=>Some(*x), /* @grid_selected */ _=>None })
                },
                None=>(self.text(h),None,None,None,None)
            };
            let expanded = self.scene.expanded(h).or(expanded);
            let checked=if matches!(control,Some((_,Role::CheckboxMixed))){json!("mixed")}else{json!(checked)};
            let level = match control { Some((_,Role::Heading(level))) => Some(*level), _ => None };
            let range=key.and_then(|(_,m)|m.semantics.range);
            let spin=self.scene.spin_value(h);
            let layout=self.scene./* @inspect_layout */layout_bounds(h).expect("valid handle").map(|[x,y,width,height]|json!({"x":x,"y":y,"width":width,"height":height}));
            let mut result=json!({"layoutBounds":layout,"valueMin":range.map(|r|r.0),"valueMax":range.map(|r|r.1),"valueNow":range.and_then(|r|r.2),"id":key.map(|(_,m)|m.instance),"template":key.map(|(k,_)|k.0),"key":key.map(|(k,_)|k.row()),
                "type":key.map(|(k,_)|self.element_type(k.0)),"lang":key.and_then(|(k,_)|self.live.specs[k.0].language),"label":label,"text":self.inspect_text(h),"role":role,"level":level,"password":self.scene.editor(h).map(ui::Editor::is_password),"value":view.and_then(|v|v.value.as_ref()),"checked":checked,"ariaPressed":self.scene.aria_pressed(h),"expanded":expanded,"selected":selected,"orientation":self.scene.orientation_vertical(h).or_else(||key.and_then(|(_,m)|m.semantics.slider.map(|_|m.semantics.vertical))).map(|v| if v { "vertical" } else { "horizontal" }),"hasPopup":self.scene.has_popup(h),"controls":self.controlled_id(h),"disabled":/* @accessible_disabled_tree */ self.scene.control_state(h).is_ok_and(|s|s.disabled),
                "accessibilityHidden":self.scene.accessibility_hidden(h),"required":self.scene.required(h),"description":self.scene.accessible_description(h),
                "elementId":key.and_then(|(_,m)|m.semantics.element_id.as_deref()),
                "labelFor":key.and_then(|(_,m)|m.semantics.label_for.as_deref()),
                "href":key.and_then(|(_,m)|m.semantics.href.as_deref()),
                "labelledBy":key.and_then(|(_,m)|m.semantics.labelled_by.as_deref()),
                "describedBy":key.and_then(|(_,m)|m.semantics.described_by.as_deref()),
                "invalid":view.is_some_and(|v|v.invalid),"multiline":self.scene.editor(h).map(ui::Editor::is_multiline),"readOnly":view.is_some_and(|v|v.read_only),"placeholder":view.and_then(|v|v.placeholder.as_ref()),
                "focused":snapshot.focus==Some(h),"bounds":{"x":logical(x),"y":logical(y),"width":logical(r-x),"height":logical(b-y)}});
            result["ariaOrientation"]=json!(key.and_then(|(_,m)|m.semantics.data_attrs.as_deref()?.iter().find(|(k,_)|k=="aria-orientation").map(|(_,v)|v.as_str())));
            if view.is_none(){result["bounds"]=result["layoutBounds"].clone();}
            // @retained_semantic_bounds
            if let Some((_,role))=control {
                match role {
                    Role::Grid([rows,cols])=>{result["rowCount"]=json!(rows);result["columnCount"]=json!(cols);}
                    Role::Row(index)=>result["rowIndex"]=json!(index),
                    // @tree_grid_cell
                    _=>{}
                }
            }
            // @preview_tree_fields
        result["ariaMultiselectable"]=json!(/* @list_multi_read */ None::<bool>);
            if let Some(e)=self.scene.editor(h) {
                result["selection"]=json!({"text":if e.is_password(){""}else{e.selected()},"caret":e.text()[..e.position()].chars().count(),"composing":e.composing(),"display":e.display_text()});
                result["ariaAutoComplete"]=json!(/* @completion_read */ None::<&str>);
            }
            // @carousel_tree
            // @accessible_selected
            result["ariaOwns"]=json!(key.and_then(|(_,m)|m.semantics.owns.as_deref()));
            let active_id=key.and_then(|(_,m)|m.semantics.active_descendant.as_deref());
            result["ariaActiveDescendant"]=json!(active_id);
            result["ariaActiveDescendantId"]=json!(self.active_descendant_instance(active_id));
            result["activeDescendant"]=json!(self.active_descendant_id(h));
            result["ariaSort"] = json!(/* @sort_read */ None::<&str>);
            result["busy"] = json!(/* @aria_busy_read */ None::<bool>);
            result["ariaModal"] = json!(self.scene.aria_modal(h));
            result["current"] = json!(preview_current(self.scene.aria_current(h)));
            if let Some(spin) = spin {
                result["valueMin"]=json!(spin.min);
                result["valueMax"]=json!(spin.max);
                let attr=self.live.mounted.values().find(|m|m.handle==h).and_then(|m|m.spin_attr.as_ref());
            result["ariaValueNow"]=json!(attr.and_then(|a|a.raw.borrow().clone()));
            result["valueNow"]=json!(attr.map_or(spin.now,|a|a.number()));
            result["accessibleValueNow"]=json!(spin.now);
            result["accessibleValueText"]=json!(self.scene.accessible_value(h));
                result["valueText"]=json!(spin.value_text);
            }
            if let Some(failure)=key.and_then(|(k,_)| self.live.images.failure(k)){
                result["imageError"]=json!(failure);
            }
            if let Some(l)=self.scene.surface_layout(h) {
                if let Some(d)=self.scene.surface_diagnostics(h) {
                    result["surfaceDiagnostics"]=json!({"visible":d.visible,"clipped":d.clipped,"occluded":d.occluded,"overlap":d.overlap,"transformed":d.transformed,"translucent":d.translucent,"rounded":d.rounded});
                }
                result["surface"]=json!({"content":l.content,"fitted":l.fitted,"clip":l.clip,"scale":l.scale,"visible":l.visible,"intrinsic":l.intrinsic,"pixels":l.pixels(),"localClip":l.local_clip()});
            }
            result
        }).collect()
    }
    fn find(&self, label: &str) -> Option<Handle> {
        self.find_in(label, false).or_else(|| self.find_in(label, true))
    }
    fn find_in(&self, label: &str, hidden: bool) -> Option<Handle> {
        // A title or text child may paint above the control with the same name.
        // Preserve front-to-back order within each category.
        let mut fallback = None;
        for item in self.scene.display_list().iter().rev() {
            let h = item.node;
            if self.scene.accessibility_hidden(h) != hidden { continue; }
            if self.scene.semantics(h).is_some_and(|(name, _)| name == label) {
                return Some(h);
            }
            if fallback.is_none() && (self.text(h) == Some(label)
                || self.scene.editor(h).is_some_and(|e| !e.is_password() && e.text() == label)) {
                fallback = Some(h);
            }
        }
        fallback
    }
    fn click_action(&mut self, s: &str) -> Check<Option<Handle>> {
        let mut h = self
            .find(s)
            .ok_or_else(|| format!("No visible element labelled {s}"))?;
        // Labels delegate to their control through the same hit test as a pointer.
        if matches!(self.scene.semantics(h), None | Some((_, Role::Label))) {
            let [l, t, r, b] = self
                .scene
                .bounds(h)
                .ok()
                .flatten()
                .ok_or("Missing bounds")?
                .edges();
            // @logical_click
            h = self
                .scene
                .hit_test((l + r) / 2, (t + b) / 2)
                .ok_or("Element is not actionable")?;
        }
        let before=self.live.keys.borrow().len();
        let action=self.dispatch_activation(Input::Click(h),self.input.modifiers());
        if action.is_none() && self.live.keys.borrow().len()==before{return Err("Element is outside the active scope".into())}
        Ok(action)
    }
    fn step(&mut self, step: &Json) -> Check<Json> {
        let (op, arg) = step
            .as_object()
            .filter(|o| o.len() == 1)
            .and_then(|o| o.iter().next())
            .ok_or("Each step needs exactly one action")?;
        if op == "announcement" {
            if arg.as_bool() != Some(true) { return Err("Expected announcement: true".into()); }
            let last = self.scene.announcement().map(|(text,assertive,sequence)| {
                json!({"text":text,"assertive":assertive,"sequence":sequence})
            });
            return Ok(json!({"action":op,"ok":true,"announcement":last}));
        }
        if op == "tree" {
            if arg.as_bool() != Some(true) { return Err("Expected tree: true".into()); }
            let [width,height] = self.scene.logical_size();
            return Ok(json!({"action":op,"ok":true,"width":width,"height":height,"scale":self.scale,"elements":self.elements()}));
        }
        if let Some(result) = self.inspect_step(op, arg)? {
            return Ok(result);
        }
        if op == "assertImage" {
            return self.assert_image(arg);
        }
        if let Some(result) = self.event_step(op, arg)? {
            return Ok(result);
        }
        if self.input_step(op, arg)? {
            return Ok(json!({"action":op,"ok":true}));
        }
        if matches!(op.as_str(),"assertVisible"|"assertHidden") && arg.is_object() {
            let field=|key:&str| arg[key].as_str().filter(|s|!s.is_empty()).ok_or_else(||format!("Expected {key}"));
            if arg.as_object().unwrap().len()!=2 {return Err("Expected label and role".into());}
            let (label,role)=(field("label")?,field("role")?);
            let visible=self.inspect_in(label,Some(role),false)?.is_some()
                || self.inspect_in(label,Some(role),true)?.is_some();
            if visible!=(op=="assertVisible"){return Err(format!("{role} {label} visible: {visible}"));}
            return Ok(json!({"action":op,"ok":true}));
        }
        // @await_tasks
        if op == "setViewport" {
            if arg.as_object().map(|obj|obj.len())!=Some(3) {
                return Err("Expected logical width, height and scale".into());
            }
            let scale=arg["scale"].as_f64().filter(|s|(0.1..=16.).contains(s))
                .ok_or("Expected viewport scale from 0.1 to 16")? as f32;
            let dimension=|key:&str| -> Check<u32> {
                let pixels=(arg[key].as_f64().ok_or_else(||format!("Expected numeric {key}"))? * f64::from(scale)).round();
                if !(1.0..=32_000_000.).contains(&pixels) {return Err(format!("Invalid viewport {key}"));}
                Ok(pixels as u32)
            };
            self.scene.resize(dimension("width")?,dimension("height")?,scale)
                .map_err(|e|format!("Invalid viewport: {e:?}"))?;
            self.scale=scale;
            self.flush()?;
        } else if op == "setMotion" {
            let reduce = match arg.as_str() {
                Some("reduce") => true,
                Some("no-preference") => false,
                _ => return Err("Expected reduce or no-preference".into()),
            };
            if self.live.reduce_motion != reduce {
                self.live.reduce_motion = reduce;
                self.last_view = None;
                self.flush()?;
            }
        } else if op == "advanceMs" {
            self.advance(
                arg.as_u64()
                    .filter(|n| *n <= 3600000)
                    .ok_or("Expected 0..3600000 ms")?,
            )?;
        } else {
            let s = arg
                .as_str()
                .filter(|v| !v.is_empty())
                .ok_or("Expected nonempty text")?;
            match op.as_str() {
                "screenshot" => {
                    self.scene
                        .save(s)
                        .map_err(|e| format!("Cannot save {s}: {e:?}"))?;
                }
                "assertVisible" => {
                    self.find(s)
                        .ok_or_else(|| format!("No visible element labelled {s}"))?;
                }
                "assertHidden" => {
                    if self.find(s).is_some() {
                        return Err(format!("Still visible: {s}"));
                    }
                }
                "hover" | "press" | "release" | "assertDisabled" => {
                    let h = self
                        .scene
                        .display_list()
                        .iter()
                        .find(|d| {
                            self.scene
                                .semantics(d.node)
                                .is_some_and(|(name, _)| name == s)
                        })
                        .ok_or("Expected visible control label")?
                        .node;
                    let [l, t, r, b] = self
                        .scene
                        .bounds(h)
                        .ok()
                        .flatten()
                        .ok_or("Missing bounds")?
                        .edges();
                    let (x, y) = ((l + r) / 2, (t + b) / 2);
                    match op.as_str() {
                        "hover" => self.move_pointer(x, y),
                        "press" => {
                            self.scene.dispatch(Input::Down(x, y));
                        }
                        "release" => {
                            if let Some(action) = self.scene.dispatch(Input::Up(x, y)) {
                                self.activate(action)?;
                            }
                        }
                        _ => {
                            if !self.scene.control_state(h).is_ok_and(|c| c.disabled) {
                                return Err(format!("{s} is enabled"));
                            }
                        }
                    }
                    self.flush()?;
                }
                "click" => {
                    if let Some(action)=self.click_action(s)?{self.activate(action)?}else{self.flush()?}
                }
                _ => return Err(format!("Unknown action {op}")),
            }
        }
        Ok(json!({"action":op,"ok":true}))
    }
}
fn execute() -> Check<Json> {
    let opts: Json = serde_json::from_str(&std::env::args().nth(1).ok_or("Expected options")?)
        .map_err(|e| e.to_string())?;
    #[cfg(not(feature="native-view"))]
    return execute_options(opts,&mut None);
    #[cfg(feature="native-view")]
    ruvue_runtime::teardown::scoped(std::time::Duration::from_secs(2), || {
        execute_options(opts,&mut None)
    }).map(|(value,_)|value)
}
fn execute_options(opts: Json, closing: &mut Option<std::time::Instant>) -> Check<Json> {
    let start = std::time::Instant::now();
    // @preview_owner
    let mut app = Preview::new(&opts)?;
    if let Some(ms) = opts["advanceMs"].as_u64() {
        app.advance(ms)?;
    }
    if opts["command"] == "measure" {
        use std::io::Write;
        let report = |data: Json| -> Check<()> {
            let mut out = std::io::stdout().lock();
            writeln!(out, "{data}").and_then(|_| out.flush()).map_err(|e| e.to_string())
        };
        report(json!({"readyMs":start.elapsed().as_secs_f64()*1000.,"debug":cfg!(debug_assertions)}))?;
        for line in std::io::stdin().lines() {
            let steps: Vec<Json> = serde_json::from_str(&line.map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
            let mut samples = Vec::with_capacity(steps.len());
            for step in steps {
                app.reset_trace();
                app.damage_pixels = 0;
                let mut stalled = None::<bool>;
                let before = std::time::Instant::now();
                let mut scroll_ms = None::<f64>;
                if let Some(label) = step["clickAndScroll"].as_str() {
                    #[cfg(not(feature = "native-view"))]
                    return Err("Expected a script worker".into());
                    #[cfg(feature = "native-view")]
                    {
                        let action=app.click_action(label)?;
                        app.queue_activation(action)?;
                        let confirm = step["waitForWorker"].as_bool().unwrap_or(false);
                        if confirm {
                            let worker = &mut app.bridge.session.worker;
                            worker.set_profiling(true);
                            let (started,ready)=std::sync::mpsc::sync_channel(1);
                            worker.on_profile_start(move || {let _=started.try_send(());});
                            worker.submit().map_err(|e| e.to_string())?;
                            let remaining=std::time::Duration::from_secs(2).saturating_sub(before.elapsed());
                            ready.recv_timeout(remaining).map_err(|_|"No active script handler observed")?;
                        }
                        let scroll_start = if confirm { std::time::Instant::now() } else { before };
                        let [x,y] = app.scene.logical_size();
                        let delta = step["deltaY"].as_f64().ok_or("Missing deltaY")?;
                        if !app.scene.wheel_xy((x*app.scale/2.) as i32, (y*app.scale/2.) as i32, 0., delta) {
                            return Err("Native scroll did not move".into());
                        }
                        app.paint_frame()?;
                        scroll_ms = Some(scroll_start.elapsed().as_secs_f64()*1000.);
                        if confirm {
                            stalled = Some(app.bridge.session.worker.is_executing());
                        }
                        if app.damage_pixels == 0 {
                            return Err("Native scroll did not repaint".into());
                        }
                        app.flush()?;
                    }
                } else if step == "remount" {
                    drop(app);
                    app = Preview::new(&opts)?;
                } else {
                    app.step(&step)?;
                }
                let ms = before.elapsed().as_secs_f64()*1000.;
                let mut sample = json!({"ms":ms,"pixels":app.damage_pixels});
                if let Some(value) = scroll_ms {
                    sample["nativeScrollMs"] = json!(value);
                }
                if let Some(active) = stalled {
                    sample["workerStalled"] = json!(active);
                }
                if app.trace.is_some() {
                    sample["trace"] = app.action_trace();
                }
                // Diagnostics run outside the measured interval, never in the paired gate.
                if opts["verifyFrames"] == true {
                    use std::hash::{DefaultHasher, Hash, Hasher};
                    let mut hash = DefaultHasher::new();
                    app.scene.pixels().hash(&mut hash);
                    sample["frame"] = json!(hash.finish());
                    sample["elements"] = json!(app.elements());
                    sample["events"] = json!(app.events);
                    if opts["windowProbe"] == true {
                        sample["window"] = app.window_trace();
                    }
                }
                samples.push(sample);
            }
            report(json!(samples))?;
        }
        return Ok(json!({"done":true}));
    }
    let result=(|| {
    let (w, h) = (app.scene.logical_size()[0], app.scene.logical_size()[1]);
    match opts["command"].as_str() {
        Some("tree") => {
            Ok(json!({"width":w,"height":h,"scale":app.scale,"elements":app.elements()}))
        }
        Some("render") => {
            let path = opts["output"].as_str().ok_or("Expected output")?;
            app.scene
                .save(path)
                .map_err(|e| format!("Cannot save {path}: {e:?}"))?;
            let [width, height] = app.scene.snapshot().unwrap().size;
            Ok(json!({"path":path,"width":width,"height":height}))
        }
        Some("test") => {
            let src = std::fs::read(opts["scenario"].as_str().ok_or("Expected scenario")?)
                .map_err(|e| e.to_string())?;
            let scenario: Json = serde_json::from_slice(&src).map_err(|e| e.to_string())?;
            let steps = match &scenario {
                Json::Array(a) => a,
                Json::Object(o) if o.len() == 2 && scenario["version"] == 1 => {
                    scenario["steps"].as_array().ok_or("Expected steps array")?
                }
                _ => return Err("Expected a scenario array or {version:1,steps:[...]}".into()),
            };
            if steps.is_empty() {
                return Err("Expected nonempty steps".into());
            }
            let mut results = vec![];
            for (i, step) in steps.iter().enumerate() {
                match app.step(step) {
                    Ok(result) => results.push(result),
                    Err(error) => {
                        let action = step.as_object().and_then(|o| o.keys().next());
                        let mut failed = json!({"action":action,"ok":false,"step":i+1});
                        if let Some(report) = error.strip_prefix("Image mismatch: ") {
                            failed["comparison"] =
                                serde_json::from_str(report).map_err(|e| e.to_string())?;
                        }
                        results.push(failed);
                        return Ok(
                            json!({"ok":false,"version":1,"steps":results,"events":app.events,
                         "diagnostics":[{"code":"RV9401","severity":"error","step":i+1,"action":action,"message":format!("Step {} {step}: {error}",i+1)}]}),
                        );
                    }
                }
            }
            Ok(json!({"ok":true,"diagnostics":[],"version":1,"steps":results,"events":app.events}))
        }
        _ => Err("Unknown preview operation".into()),
    }
    })();
    *closing=Some(std::time::Instant::now());
    result
}
fn main() {
    match execute() {
        Ok(v) => println!("{v}"),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1)
        }
    }
}
