//! Portable contract checks and static Rust generation for Ruvis.
mod emit;
mod style;
pub mod watch_wire;
pub use emit::{
    Program, StaticNode, StaticProperty, StaticUi, compile_development, compile_live,
    compile_program, compile_project, compile_static, compile_test_program, compile_watch,
    compile_with_switches,
};
mod validate;
use ruvue_compiler::{Access, Backend, Component, Contract, ValueType};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt, fs,
    path::{Path, PathBuf},
};

/// Adapter contract revision, independent of any engine package version.
pub const CAPABILITY_VERSION: u32 = 1;
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Primitive {
    pub contract: Contract,
    #[serde(default)]
    pub default_model: Option<String>,
    #[serde(default)]
    pub content: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Capabilities {
    pub version: u32,
    pub roots: BTreeSet<String>,
    pub primitives: BTreeMap<String, Primitive>,
}
pub struct Adapter {
    catalog: Capabilities,
}
fn concrete(ty: &ValueType) -> bool {
    match ty {
        ValueType::Inferred => false,
        ValueType::List(item) => concrete(item),
        ValueType::Named(name) => !name.trim().is_empty(),
        _ => true,
    }
}

impl Adapter {
    pub fn new(catalog: Capabilities) -> Result<Self, String> {
        if catalog.version != CAPABILITY_VERSION {
            return Err(format!(
                "Unsupported Ruvis capability version {} (expected {CAPABILITY_VERSION})",
                catalog.version
            ));
        }
        if catalog.roots.is_empty()
            || catalog
                .roots
                .iter()
                .any(|key| !catalog.primitives.contains_key(key))
        {
            return Err("Expected at least one root and a contract for every root".into());
        }
        for (name, p) in &catalog.primitives {
            if name.is_empty() || name == "slot" {
                return Err(format!("Invalid primitive name {name}"));
            }
            if let Some(key) = &p.default_model
                && p.contract.binding(key, true, 0).is_err()
            {
                return Err(format!("Invalid default model {name}.{key}"));
            }
            if let Some(key) = &p.content
                && p.contract.binding(key, false, 0).ok() != Some(&ValueType::String)
            {
                return Err(format!("Invalid content property {name}.{key}"));
            }
            for (key, args) in &p.contract.events {
                if key.trim().is_empty() || !args.iter().all(concrete) {
                    return Err(format!("Invalid event {name}.{key}"));
                }
            }
            for (key, prop) in &p.contract.properties {
                if matches!(prop.access, Access::Computed | Access::Private)
                    || key.trim().is_empty()
                    || !concrete(&prop.ty)
                    || prop.required && prop.access == Access::Output
                {
                    return Err(format!("Invalid public property {name}.{key}"));
                }
            }
        }
        Ok(Self { catalog })
    }
    /// Check the version before attempting to decode a potentially different schema.
    #[cfg(feature = "json")]
    pub fn from_json(bytes: &[u8]) -> Result<Self, String> {
        let data: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        if data["version"].as_u64() != Some(CAPABILITY_VERSION.into()) {
            return Err(format!(
                "Unsupported Ruvis capability version {} (expected {CAPABILITY_VERSION})",
                data["version"]
            ));
        }
        Self::new(serde_json::from_slice(bytes).map_err(|e| e.to_string())?)
    }
    pub fn resolve(&self, entry: &Path) -> Result<Graph, Diagnostic> {
        let root = entry
            .canonicalize()
            .map_err(|e| Diagnostic::new(entry, "", 0, e.to_string()))?;
        let mut loader = Loader {
            adapter: self,
            stack: vec![],
            graph: Graph {
                entry: root.clone(),
                modules: BTreeMap::new(),
            },
        };
        loader.load(&root)?;
        Ok(loader.graph)
    }
}
#[derive(Debug, Serialize)]
pub struct Diagnostic {
    pub file: PathBuf,
    pub byte: usize,
    pub line: usize,
    pub column: usize,
    pub message: String,
}
impl Diagnostic {
    fn new(path: &Path, src: &str, byte: usize, message: String) -> Self {
        let byte = src.floor_char_boundary(byte.min(src.len()));
        let prefix = &src[..byte];
        Self {
            file: path.into(),
            byte,
            line: prefix.bytes().filter(|b| *b == b'\n').count() + 1,
            column: prefix.rsplit('\n').next().unwrap().chars().count() + 1,
            message,
        }
    }
}
impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}:{} {}",
            self.file.display(),
            self.line,
            self.column,
            self.message
        )
    }
}
impl std::error::Error for Diagnostic {}
#[derive(Serialize)]
pub struct Graph {
    pub entry: PathBuf,
    pub modules: BTreeMap<PathBuf, Module>,
}
#[derive(Serialize)]
pub struct Module {
    pub imports: BTreeMap<String, PathBuf>,
    pub component: Component,
}
struct Loader<'a> {
    adapter: &'a Adapter,
    stack: Vec<PathBuf>,
    graph: Graph,
}
impl Loader<'_> {
    fn load(&mut self, path: &Path) -> Result<(), Diagnostic> {
        if self.graph.modules.contains_key(path) {
            return Ok(());
        }
        let src =
            fs::read_to_string(path).map_err(|e| Diagnostic::new(path, "", 0, e.to_string()))?;
        let dir = path.parent().unwrap_or(Path::new("."));
        let component = ruvue_compiler::compile_with_resolver(
            &src,
            dir,
            &ruvue_compiler::Resolver::standalone(self.graph.entry.parent().unwrap()),
        )
        .map_err(|e| Diagnostic::new(path, &src, e.offset, e.message))?;
        self.stack.push(path.into());
        let module = Target {
            path,
            src: &src,
            loader: self,
        }
        .lower(component)?;
        self.stack.pop();
        self.graph.modules.insert(path.into(), module);
        Ok(())
    }
}
struct Target<'a, 'b> {
    path: &'a Path,
    src: &'a str,
    loader: &'a mut Loader<'b>,
}
impl Backend for Target<'_, '_> {
    type Output = Module;
    type Failure = Diagnostic;
    fn lower(self, component: Component) -> Result<Module, Diagnostic> {
        let error = |at, msg| Diagnostic::new(self.path, self.src, at, msg);
        let mut imports = BTreeMap::new();
        let catalog = &self.loader.adapter.catalog;
        for site in &component.setup.component_imports {
            let bad = |msg| error(site.byte, msg);
            let source = &site.source;
            let Some(alias) = site.alias.as_ref().filter(|_| site.imported.is_none()) else {
                return Err(bad("Expected a default component import".into()));
            };
            if alias == "slot"
                || catalog.primitives.contains_key(alias)
                || imports.contains_key(alias)
            {
                return Err(bad(format!("Duplicate or reserved component name {alias}")));
            }
            let next =
                ruvue_compiler::Resolver::standalone(self.loader.graph.entry.parent().unwrap())
                    .resolve(
                        self.path.parent().unwrap(),
                        ruvue_compiler::ResourceKind::Component,
                        source,
                    )
                    .map_err(bad)?;
            if self.loader.stack.contains(&next) {
                return Err(bad(format!("Component import cycle through {source}")));
            }
            if self.loader.stack.len() >= 64 {
                return Err(bad("Component import depth exceeds 64".into()));
            }
            self.loader.load(&next)?;
            imports.insert(alias.clone(), next);
        }
        let locals = imports
            .iter()
            .map(|(key, path)| {
                (
                    key.as_str(),
                    &self.loader.graph.modules[path].component.interface,
                )
            })
            .collect();
        validate::check(
            &component,
            catalog,
            &locals,
            self.path == self.loader.graph.entry,
        )
        .map_err(|(at, msg)| error(at, msg))?;
        Ok(Module { imports, component })
    }
}

/// Rust desktop host for a generated program.
pub fn desktop_host(script: bool) -> &'static str {
    if script {
        concat!(
            include_str!("emit/desktop.inc"),
            include_str!("emit/desktop_legacy.inc")
        )
    } else {
        include_str!("emit/native.inc")
    }
}

/// Select the compatibility runtime for the published Ruvis 0.2 dependency.
/// Native motion support is selected before hashing the generated host.
pub fn registry_02_host(source: &str) -> String {
    source.replace(
        include_str!("emit/motion.inc"),
        include_str!("emit/motion_compat.inc"),
    ).replace(include_str!("emit/script_motion.inc"),"fn motion(_: &mut Scene,_:Handle,_:&mut Slot,_:bool,_:app::Motion)->Option<(R,bool)>{Some((R::Unsupported,false))}")
}

/// Bind direct keyed navigation only for a renderer with list-navigation 1.
pub fn list_navigation_host(source: &str) -> String {
    source.replace(
        "/* @list_navigation */ return moved(s.scroll_to(h,*offset).ok()?)",
        r#"return moved(match cmd {
        SeekIndex(i)=>s.scroll_to_index(h,i,ui::ListAlign::Start),
        _=>s.scroll_to_key(h,u64::from(k),ui::ListAlign::Start)
    }.ok()?)"#,
    )
}

/// Enable input preview only when the selected renderer advertises the complete hook set.
pub fn standard_input_host(
    source: &str,
    clipboard: bool,
    selection: bool,
    parent: bool,
    popup: bool,
    drag: bool,
    drag_effects: (bool, bool, bool),
) -> String {
    if !source.contains("// @dom_route_module")
        || !(source.contains("// @standard_rust") || source.contains("// @dom_route_dispatch"))
    {
        return source.to_owned();
    }
    let clipboard_source = if clipboard {
        include_str!("emit/clipboard.rs")
    } else {
        ""
    };
    let selection_source = if selection {
        include_str!("emit/selection.rs")
    } else {
        ""
    };
    let transport = match (drag, drag_effects) {
        (true, (true, true, _)) => include_str!("emit/drag_empty.rs"),
        (true, (true, false, _)) => concat!(
            include_str!("emit/drag_primary.rs"),
            include_str!("emit/drag_required.rs")
        ),
        (true, _) => include_str!("emit/drag_primary.rs"),
        _ => "",
    };
    let callbacks = if !drag {
        ""
    } else if drag_effects.0 && drag_effects.2 {
        include_str!("emit/drag_native.rs")
    } else if drag_effects.0 {
        concat!(
            include_str!("emit/drag_callbacks.rs"),
            "\n",
            include_str!("emit/drag_end_effect.rs")
        )
    } else {
        include_str!("emit/drag_callbacks.rs")
    };
    let drag_module = if drag && drag_effects.0 {
        concat!(
            include_str!("emit/drag.rs"),
            "\n",
            include_str!("emit/drag_effects.rs")
        )
    } else if drag {
        concat!(
            include_str!("emit/drag.rs"),
            "\n",
            include_str!("emit/drag_bool.rs"),
            "\n",
            include_str!("emit/drag_target.rs")
        )
    } else {
        include_str!("emit/drag_target.rs")
    };
    source.replace("// @dom_route_module",&format!("mod standard_input {{ {} {} {} {} }}\n{}",concat!(include_str!("emit/raw_input.rs"),"\n",include_str!("emit/toggle.rs")),clipboard_source,selection_source,format_args!("{transport}\n{drag_module}\n{callbacks}"),include_str!("emit/standard.inc")))
    .replace("// @anchored_toggle_close",r#"if self.native_events.ready && self.specs[k.0].popup.is_some_and(|(..,anchored)|anchored) && self.specs[k.0].close.is_none(){
        self.before_toggle(h,false,None);
        self.queue_toggle(h,false,None);
        self.native_events.toggles.flush_target(&self.native_events.tree,h);
    }"#)
    .replace("/* @auto_drag */",if drag {" || s.href.is_some() || s.image.is_some()"}else{""})
    .replace("// @drag_source", if drag {include_str!("emit/drag_source.inc")}else{r#"if m.semantics.draggable==Some(true){return Err("draggable requires Ruvis drag-events revision 1".into())}"#})
    .replace("// @drag_install",if drag{"tree.install_drag(scene);"}else{""})
    .replace("// @dialog_state",if popup{"dialogs:std::rc::Rc<std::cell::RefCell<std::collections::HashSet<Handle>>>,"}else{""})
    .replace("// @dialog_install",if popup{include_str!("emit/dialog_events.inc")}else{r#"
        if self.specs.iter().any(|t|t.standard.iter().any(|(name,..)|matches!(name.split('.').next(),Some("cancel"|"close")))){
            return Err("Dialog events require Ruvis popup-events revision 1".into());
        }"#})
    .replace("// @dialog_register",if popup{r#"if spec.source_tag=="dialog" && spec.popup.is_some_and(|(..,anchored)|!anchored){state.dialogs.borrow_mut().insert(h);}"#}else{""})
    .replace("// @check_node_parent", if parent {""} else {r#"if spec.graphics.is_some() && matches!(plan.kind,Kind::Dblclick|Kind::Click){return Err("Graphics activation requires Ruvis node-parent revision 1".into())}"#})
    .replace("// @node_parent", if parent {r#"
        let mut cursor=h;
        while let Some(node)=cursor {
            if let Some(el)=tree.element(node){return Some(el)}
            cursor=scene.node_parent(node);
        }"#}else{""})
    .replace("// @logical_click",r#"
        let (x,y)=((l+r)/2,(t+b)/2);
        if self.scene.hit_test(x,y).is_none() {
            let tree=&self.live.native_events.tree;
            if let Some(el)=tree.element(h)
                && tree.router.listens_on_path(el,&[ruvue_runtime::events::Kind::Click]) {
                self.move_pointer(x,y);
                let tree=&self.live.native_events.tree;
                let hit=self.scene.hovered_node().and_then(|node|tree.element(node));
                if hit.and_then(|at|tree.router.common_target(at,el))!=Some(el){
                    return Err("Click target is outside the visible input scope".into())
                }
                self.press_pointer(x,y);
                self.flush()?;
                self.release_pointer(x,y,true)?;
                return Ok(None)
            }
        }"#)
    .replace("} else if require_action {","} else if require_action && !self.live.native_events.tree.logical_activation() {")
    .replace("// @selection_config_changed","self.native_events.selection_configured=false;")
    .replace("// @install_selection",if selection {r#"
            let observe=self.specs.iter().flat_map(|s|s.standard.iter()).any(|(name,_,_)|
                matches!(name.split('.').next(),Some("select"|"selectionchange")));
            tree.observe_selection(scene,observe);
    "#}else{""})
    .replace("// @seed_selection",if selection {"tree.seed_selection(scene,h,el);"}else{""})
    .replace("// @install_clipboard",if clipboard {"tree.install_clipboard(scene);"}else{""})
    .replace("// @check_clipboard",if clipboard {""}else{r#"if matches!(plan.kind,Kind::Copy|Kind::Cut|Kind::Paste){return Err("Clipboard events require Ruvis clipboard-preview revision 1".into())}"#})
    .replace("// @clipboard_command",if clipboard {r#"
        if matches!(name.as_str(),"c"|"x"|"v") {
            use ui::{Clipboard,ClipboardCommand};
            let mut memory=ui::MemoryClipboard::default();
            memory.write(ui::Transfer::Text(self.input.clipboard.clone()))?;
            let command=match name.as_str(){"c"=>ClipboardCommand::Copy,"x"=>ClipboardCommand::Cut,_=>ClipboardCommand::Paste};
            self.scene.dispatch_clipboard(command,&mut memory)?;
            if let ui::Transfer::Text(text)=memory.read("text/plain")?{self.input.clipboard=text;}
            return Ok(());
        }
    "#}else{""})
    .replace("// @dom_route_start","if !self.native_events.ready && self.needs_standard_input(){self.native_events.motions.install(scene);}")
    .replace("// @resource_events",r#"if self.native_events.ready {
            use ruvue_runtime::events::{Kind,Event,Data};
            let tree=&self.native_events.tree;
            for &(h,loaded) in &events {
                let Some(target)=tree.element(h) else {continue};
                let kind=if loaded {Kind::Load}else{Kind::Error};
                let event=Event::new(kind,Data::Base,false,false).expect("resource flags");
                let _=tree.router.dispatch(target,&event);
            }
        }"#)
    .replace("// @dom_route_focus","if live.native_events.ready{live.native_events.tree.sync_focus(scene);}")
    .replace("// @dom_route_flush","if live.native_events.ready{live.native_events.sample_window_size(scene);live.native_events.motions.flush(&live.native_events.tree);live.native_events.toggles.flush(&live.native_events.tree);live.native_events.tree.sync_focus(scene);/* @flush_selection */sent|=!live.keys.borrow().is_empty();}")
    .replace("/* @flush_selection */",if selection {"live.native_events.tree.flush_selection();"}else{""})
    .replace("// @dom_choice_model",r#"if self.native_events.ready && spec.source_tag=="input" && matches!(spec.role,Some("checkbox"|"radio")){return false;}"#)
    .replace("// @dom_route_state","native_events: NativeEvents,")
    .replace("// @dom_route_init","native_events: Default::default(),")
    .replace("// @dom_route_variant","Standard(&'static str,String,&'static str,Vec<ruvue_runtime::Value>),")
    .replace("false /* @invalid_event */","live.form_event(m.handle,ruvue_runtime::events::Kind::Invalid,None)")
    .replace("false /* @unhandled_edit */",r#"t.editor.is_some() && t.standard.iter().any(|(name,_,_)|name.split('.').next()==Some("input")) && prev.as_ref().is_some_and(|p|self.native_events.tree.unhandled_edit(p.handle))"#)
    .replace("// @skip_unhandled_edit","if live.native_events.tree.unhandled_edit(node.handle){continue;}")
    .replace("// @clear_change_baseline","live.native_events.tree.reset_editor(node.handle);")
    .replace("// @dispatch_form_event",r#"if live.form_event(form.handle,if reset{ruvue_runtime::events::Kind::Reset}else{ruvue_runtime::events::Kind::Submit},submitter){return Ok(());}
        if !reset {
            let tree=&live.native_events.tree;
            if let Some(el)=tree.element(form.handle)
                && tree.router.listens_on_path(el,&[ruvue_runtime::events::Kind::Formdata]){
                let entries=controls.iter().filter_map(|&k|{
                    let t=&live.specs[k.0];
                    let m=&live.mounted[k];
                    let name=t.entry_name?;
                    if name.is_empty() || m.disabled{return None}
                    let value=if t.editor.is_some(){scene.editor(m.handle)?.text().to_owned()}
                    else if t.button_action==Some("submit") && submitter==Some(m.handle){t.entry_value.unwrap_or_default().to_owned()}
                    else if t.native_choice && matches!(t.role,Some("radio"|"checkbox")) && m.state{t.entry_value.unwrap_or("on").to_owned()}
                    else if t.native_choice && t.role==Some("combobox"){self.model.fields.get(t.entry_value?)?.strip_prefix('+')?.to_owned()}
                    else{return None};
                    Some((name.to_owned(),value))
                });
                tree.router.construct_form_data(el,entries).map_err(|e|ScriptError::Script(format!("Form data: {e:?}")))?;
            }
        }"#)
    // Rust projects optional target IDs as strings. Script listeners keep the nullable object.
    .replace("/* @script_payload */true",if source.contains("// @standard_rust"){"false"}else{"true"})
    .replace("/* @missing_target */V::Null",if source.contains("// @standard_rust"){"V::String(String::new())"}else{"V::Null"})
    .replace("// @dom_route_dispatch",r#"RoutedCall::Standard(event,row,_name,values)=>{
        let mut args=vec![Value::String(row)];
        args.extend(values);
        self.session.worker.push(handler(event),args,Policy::Ordered)?;
        continue;
    }"#)
    .replace("// @standard_rust",r#"RoutedCall::Standard(event,row,_name,values)=>{
        let mut args=vec![Value::String(event.into()),Value::String(row)];
        args.extend(values);
        self.session.worker.push("__rvStandard",args,Policy::Ordered)?;
        continue;
    }"#)
    .replace(r#"if self.needs_standard_input(){return Err("Standard events require Ruvis raw-input, edit-preview, activation-preview and motion-events revision 1".into())}"#,"self.sync_standard(scene)?;")
    .replace(r#"Err("auxClick requires raw-input revision 1".into())"#,r#"
        for phase in [ui::PointerPhase::Start,ui::PointerPhase::End] {
            self.scene.preview_pointer(ui::Contact{id:u64::MAX,device:ui::PointerDevice::Mouse,phase,position:[_x as f64,_y as f64],pressure:None,tilt:None},_button,self.pointer_modifiers());
            self.flush()?;
        }
        Ok(())"#)
    .replace("impl ScenarioInput {", "impl Preview { fn pointer_modifiers(&self)->ui::ActivationModifiers { let [shift,ctrl,alt,meta]=self.input.modifiers(); ui::ActivationModifiers{shift,ctrl,alt,meta} } } impl ScenarioInput {")
    .replace("// @drag_modifiers", if drag && drag_effects.0 {"self.scene.set_drag_modifiers(self.pointer_modifiers());"} else {""})
    .replace("false /* @contact_preview */", "self.scene.preview_pointer(sample,if phase==ui::PointerPhase::Move{-1}else{0},self.pointer_modifiers())")
    .replace("None /* @wheel_preview */",r#"Some({
                    let [shift,ctrl,alt,meta]=keys;
                    let scale=if lines {1.}else{f64::from(self.scale)};
                    self.scene.preview_wheel([f64::from(x),f64::from(y)],[dx*scale,dy*scale],lines,ui::ActivationModifiers{shift,ctrl,alt,meta})
                })"#)
    .replace("self.scene.pointer_move(x, y);","if self.scene.preview_pointer(ui::Contact{id:u64::MAX,device:ui::PointerDevice::Mouse,phase:ui::PointerPhase::Move,position:[x as f64,y as f64],pressure:None,tilt:None},-1,self.pointer_modifiers()){return;} self.scene.pointer_move(x,y);")
    .replace("fn press_pointer(&mut self, x: i32, y: i32) {","fn press_pointer(&mut self, x: i32, y: i32) { if self.scene.preview_pointer(ui::Contact{id:u64::MAX,device:ui::PointerDevice::Mouse,phase:ui::PointerPhase::Start,position:[x as f64,y as f64],pressure:None,tilt:None},0,self.pointer_modifiers()){return;}")
    .replace("fn release_pointer(&mut self, x: i32, y: i32, require_action: bool) -> Check<()> {","fn release_pointer(&mut self, x: i32, y: i32, require_action: bool) -> Check<()> { if self.scene.preview_pointer(ui::Contact{id:u64::MAX,device:ui::PointerDevice::Mouse,phase:ui::PointerPhase::End,position:[x as f64,y as f64],pressure:None,tilt:None},0,self.pointer_modifiers()){self.scene.cancel_pointer_action();return Ok(());}")
}

/// Upgrade generated input bindings only for renderers advertising listener-lifecycle 1.
pub fn listener_host(source: &str) -> String {
    source.replace(
        include_str!("emit/listeners_legacy.inc"),
        include_str!("emit/listeners_native.inc"),
    )
}

/// Bind native desktop observations only on renderers with desktop-events revision 1.
pub fn desktop_events_host(source: &str) -> String {
    source.replace(
        include_str!("emit/desktop_legacy.inc"),
        include_str!("emit/desktop_events.inc"),
    )
}

/// Install committed layout measurements only when explicitly available.
pub fn layout_boxes_host(source: &str) -> String {
    source
        .replace(
            "// @size_index",
            "size_index:ruvue_runtime::app::SizeIndex<Key>,",
        )
        .replace("// @size_init", "size_index:Default::default(),")
        .replace("// @enable_boxes", "app.enable_layout_boxes();")
        .replace("// @measure_boxes", include_str!("emit/observe_size.inc"))
}

pub fn intersection_geometry_host(source: &str) -> String {
    source
        .replace(
            "// @ix_size_index",
            "intersection_index:ruvue_runtime::app::SizeIndex<Key>,",
        )
        .replace("// @ix_size_init", "intersection_index:Default::default(),")
        .replace("// @ix_enable_boxes", "app.enable_intersections();")
        .replace(
            "// @ix_measure_boxes",
            include_str!("emit/observe_intersection.inc"),
        )
}
