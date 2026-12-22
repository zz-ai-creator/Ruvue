//! Specialize a host from the same capability snapshot used to lower its UI.
use serde::Serialize;
use std::borrow::Cow;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct RendererFeatures {
    pub run_styles: bool,
    pub paragraph_style: bool,
    pub run_typography: bool,
    pub editor_selectable: bool,
    pub editor_typography: bool,
    pub inline_direction: bool,
    pub inline_bidi: bool,
    pub run_paragraphs: bool,
    pub text_language: bool,
    pub visibility: bool,
    pub text_background: bool,
    pub scroll_axes: bool,
    pub pointer_events: bool,
    pub element_blur: bool,
    pub element_behavior: bool,
    pub raw_input: bool,
    pub slider: bool,
    pub clipboard: bool,
    pub selection: bool,
    pub parent: bool,
    pub popup: bool,
    pub drag: bool,
    pub drag_effects: bool,
    pub drag_empty: bool,
    pub drag_modifiers: bool,
    pub standard_input: bool,
    pub observer_geometry: bool,
}

impl RendererFeatures {
    pub fn assemble(self, source: &str) -> Cow<'_, str> {
        let mut source = Cow::Borrowed(source);
        if self.run_styles {
            source =
                Cow::Owned(source.replace("// @run_styles", include_str!("emit/run_styles.inc")));
        }
        if self.run_typography {
            source = Cow::Owned(source.replace(
                "// @run_typography",
                include_str!("emit/run_typography.inc"),
            ));
        }
        if self.paragraph_style {
            source = Cow::Owned(
                source
                    .replace("// @paragraph", include_str!("emit/paragraph.inc"))
                    .replace(
                        "// @decode_paragraph",
                        include_str!("emit/paragraph_helper.inc"),
                    ),
            );
        }
        if self.editor_typography {
            source=Cow::Owned(source.replace("// @editor_typography",r#"let (spacing,features,axes)=&t.typography[variant];
                scene.set_typography(h,ui::Typography{letter_spacing:*spacing,features:features.to_vec(),variations:axes.to_vec()}).map_err(|e|format!("Editor typography: {e:?}"))?;"#));
        }
        if self.editor_selectable {
            source=Cow::Owned(source.replace("// @editor_selection_style",r#"scene.set_editor_selectable(h, t.interaction[variant].1.unwrap_or(true)).map_err(|e|format!("Editor selection: {e:?}"))?;"#));
        }
        if self.run_paragraphs {
            source = Cow::Owned(source.replace(
                "// @run_paragraphs",
                include_str!("emit/run_paragraphs.inc"),
            ));
        }
        if self.inline_bidi {
            source =
                Cow::Owned(source.replace("// @inline_bidi", include_str!("emit/inline_bidi.inc")));
        }
        if self.inline_direction {
            source = Cow::Owned(source.replace(
                "// @inline_direction",
                include_str!("emit/inline_direction.inc"),
            ));
        }
        if self.text_language {
            source=Cow::Owned(source.replace("// @text_language",r#"if is_text_visual || t.editor.is_some(){scene.set_text_language(h,t.language.filter(|s|!s.is_empty())).map_err(|e|format!("Text language: {e:?}"))?;}"#));
        }
        if self.visibility {
            source = Cow::Owned(source.replace(
                "// @apply_visibility",
                r#"scene.set_visibility(h, visibility).map_err(|e|format!("Visibility: {e:?}"))?;"#,
            ));
        }
        if self.text_background {
            source=Cow::Owned(source.replace("/* @native_text_fill */ false","true").replace("// @apply_text_fill",r#"if is_text_visual {scene.set_text_background(h, fx.text_fill).map_err(|e|format!("Text background: {e:?}"))?;}"#));
        }
        if self.scroll_axes {
            source=Cow::Owned(source.replace("None /* @scroll_boundary */",r#"Some(self.scene.take_scroll_boundary(h).map_err(|e|format!("Scroll boundary: {e:?}"))?)"#)
            .replace("/* @scroll_axes */ scene.set_scroll_chain(h, if overscroll[0]!=0 { ui::ScrollChain::Contain } else { ui::ScrollChain::Edge }).map_err(err)?;",r#"scene.set_scroll_chain_axes(h, overscroll.map(|v| if v==0 {ui::ScrollChain::Edge} else {ui::ScrollChain::Contain})).map_err(err)?;
                        scene.set_scroll_feedback(h, overscroll.map(|v|v!=2)).map_err(err)?;"#));
        }
        if self.element_blur {
            source = Cow::Owned(element_blur_host(&source));
        }
        if self.pointer_events {
            source = Cow::Owned(pointer_events_host(&source));
        }
        if self.raw_input {
            source = Cow::Owned(media_scale_host(&source));
        }
        if self.slider && source.contains("// @slider_role") {
            source = Cow::Owned(
                source.replace("// @slider_role", r#"Role::Slider => ("Slider", None),"#),
            );
        }
        if self.standard_input {
            source = Cow::Owned(standard_input_host(&source, self));
        }
        for (enabled, begin, end, replacement) in [
            (
                self.element_behavior,
                "// @behavior_begin",
                "// @behavior_end",
                r#"
                    scene.set_focusable(h,Some(d.semantics.index.is_some())).map_err(|e|format!("Element focus: {e:?}"))?;
                    scene.set_keyboard_activation(h,false).map_err(|e|format!("Element keyboard activation: {e:?}"))?;
            "#,
            ),
            (
                self.observer_geometry,
                "// @layout_sample_begin",
                "// @layout_sample_end",
                include_str!("emit/observer_geometry.inc"),
            ),
            (
                self.standard_input && source.contains("mod standard_input {"),
                "// @dom_route_sync",
                "// @dom_route_sync_end",
                "self.sync_standard(scene)?;",
            ),
        ] {
            if enabled && let Some(start) = source.find(begin) {
                let stop =
                    start + source[start..].find(end).expect("closed host section") + end.len();
                source.to_mut().replace_range(start..stop, replacement);
            }
        }
        source
    }
}

/// Enable input preview only when the selected renderer advertises the complete hook set.
fn standard_input_host(source: &str, features: RendererFeatures) -> String {
    let RendererFeatures {
        clipboard,
        selection,
        parent,
        popup,
        drag,
        drag_effects,
        drag_empty,
        drag_modifiers,
        ..
    } = features;
    let drag_effects = (drag_effects, drag_empty, drag_modifiers);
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
    let scoped = source
        .lines()
        .find(|line| line.starts_with("struct Live ") || line.starts_with("struct Live<"))
        .is_some_and(|line| line.starts_with("struct Live<"));
    let standard = include_str!("emit/standard.inc").replace(
        "impl Live {",
        if scoped {
            "impl Live<'_> {"
        } else {
            "impl Live {"
        },
    );
    source.replace("// @dom_route_module",&format!("mod standard_input {{ {} {} {} {} }}\n{}",concat!(include_str!("emit/raw_input.rs"),"\n",include_str!("emit/toggle.rs")),clipboard_source,selection_source,format_args!("{transport}\n{drag_module}\n{callbacks}"),standard))
    .replace("/* @popover_listener_body */", "$($body)*")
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
            if let Some(el)=tree.input_target(node){return Some(el)}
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
                let hit=self.scene.hovered_node().and_then(|node|tree.input_target(node));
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
    .replace("// @prune_subscriptions",r#"{
        let state=&mut live.native_events;
        let count=state.subscriptions.len();
        state.subscriptions.retain(|_,reg|reg.active() || reg.bind(&state.tree.router,None));
        if count!=state.subscriptions.len(){state.hooks.prune(scene,&state.tree,&state.subscriptions);}
    }"#)
    .replace("// @web_listeners",include_str!("emit/web_listeners.inc"))
    .replace("fn needs_standard_input(&self)->bool {","fn needs_standard_input(&self)->bool {self.native_events.dynamic || ")
    .replace("// @dom_route_state","native_events: NativeEvents,")
    .replace("// @dom_route_init","native_events: Default::default(),")
    .replace("// @dom_route_variant","Standard(String,String,Vec<ruvue_runtime::Value>),")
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
    .replace("// @dom_route_dispatch",r#"RoutedCall::Standard(event,row,values)=>{
        let mut args=vec![Value::String(row)];
        args.extend(values);
        self.session.worker.push(&handler(&event),args,Policy::Ordered)?;
        continue;
    }"#)
    .replace("// @standard_rust",r#"RoutedCall::Standard(event,row,values)=>{
        let mut args=vec![Value::String(event.into()),Value::String(row)];
        args.extend(values);
        self.session.worker.push("__rvStandard",args,Policy::Ordered)?;
        continue;
    }"#)
    .replace(r#"Err("auxClick requires raw-input revision 1".into())"#,r#"
        for phase in [ui::PointerPhase::Start,ui::PointerPhase::End] {
            self.scene.preview_pointer(ui::Contact{id:u64::MAX,device:ui::PointerDevice::Mouse,phase,position:[_x as f64,_y as f64],pressure:None,tilt:None},_button,self.pointer_modifiers());
            self.flush()?;
        }
        Ok(())"#)
    .replace("impl ScenarioInput {", &"impl Preview { fn pointer_modifiers(&self)->ui::ActivationModifiers { let [shift,ctrl,alt,meta]=self.input.modifiers(); ui::ActivationModifiers{shift,ctrl,alt,meta} } } impl ScenarioInput {".replace("impl Preview {",if scoped {"impl Preview<'_> {"}else{"impl Preview {"}))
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

fn element_blur_host(source: &str) -> String {
    source
        .replace(
            "// @blur_closed_popover",
            "self.blur_closed_popover(scene)?;",
        )
        .replace(
            "// @blur_closing_focus",
            r#"scene.blur_if_focused(focus).map_err(|e|format!("Popover blur: {e:?}"))?;"#,
        )
}

/// Enable per-node hit testing only for pointer-events revision 1.
fn pointer_events_host(source: &str) -> String {
    source.replace(r#"/* @pointer_events */ if pointer_excluded { return Err("pointer-events requires renderer revision 1".into()); }"#,r#"scene.set_pointer_events(h,!pointer_excluded).map_err(|e|format!("Pointer events: {e:?}"))?;"#)
}

/// Raw-input revision 1 exposes the exact device scale before layout.
fn media_scale_host(source: &str) -> String {
    source.replace("/* @media_scale */ None", "Some(_scene.scale_factor())")
}
