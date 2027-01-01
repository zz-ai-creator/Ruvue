// Resolve the runtime beside ui in the host. Prepared Cargo apps can
// import both through ruvue instead of having direct dependencies.
use ruvue_runtime::events;

// Both callback queries and ordinary host requests refer to the same pointer stream.
fn pointer_capture_action(router:&events::Router,el:events::Element,op:&ruvue_runtime::app::WebOp)->bool{
    use ruvue_runtime::app::WebOp as W;
    match *op{
        W::SetPointerCapture(id)=>router.set_pointer_capture(el,id).is_ok(),
        W::HasPointerCapture(id)=>router.has_pointer_capture(el,id),
        W::ReleasePointerCapture(id)=>router.release_pointer_capture(el,id).is_ok(),
        _=>false,
    }
}

// Static listeners and script listeners bound by name share one payload order.
// Rust dynamic listeners can only refer to common Event fields.
fn project_native_fields(
    router:&ruvue_runtime::events::Router, ctx:&ruvue_runtime::events::Context<'_>,
    binding:Option<&str>,
    values:&mut Vec<ruvue_runtime::Value>,
)->bool {
    use ruvue_runtime::{Value as V,events::{Data,Kind}};
    // addEventListener always uses the DOM payload, even in a Rust view.
    // Named handlers may instead require fixed Rust argument slots.
    let script_fields=/* @script_payload */true || binding.is_none_or(|name|name.starts_with("rvOnScriptDynamic"));
    let handler=binding.unwrap_or_default();
    let missing=||if script_fields { V::Null } else { V::String(String::new()) };
    match ctx.event.data(){
        Data::Toggle{old_state,new_state,..}=>{
            for state in [old_state,new_state] {
                values.push(V::String(if *state==ruvue_runtime::events::ToggleState::Open {"open"}else{"closed"}.into()));
            }
        }
        Data::Transition{property_name:name,elapsed_time,pseudo_element}|Data::Animation{animation_name:name,elapsed_time,pseudo_element}=>values.extend([V::String(name.clone()),V::Number(*elapsed_time),V::String(pseudo_element.clone())]),
        Data::Mouse(p)=>{
            values.extend([p.client_x,p.client_y,p.button as f64,p.buttons as f64].map(V::Number));
            values.extend([p.modifiers.shift_key,p.modifiers.ctrl_key,p.modifiers.alt_key,p.modifiers.meta_key].map(V::Bool));
            values.push(V::Number(p.detail as f64));
        }
        Data::Keyboard(k)=>{
            values.extend([V::String(k.key.clone()),V::String(k.code.clone())]);
            values.extend([k.repeat,k.is_composing,k.modifiers.shift_key,k.modifiers.ctrl_key,k.modifiers.alt_key,k.modifiers.meta_key].map(V::Bool));
            values.push(V::Number(f64::from(k.location)));
        }
        Data::Touch(t)=>{
            values.extend([t.modifiers.shift_key,t.modifiers.ctrl_key,t.modifiers.alt_key,t.modifiers.meta_key].map(V::Bool));
            values.extend([t.touches.len(),t.target_touches.len(),t.changed_touches.len()].map(|n|V::Number(n as f64)));
            if /* @script_payload */true {
                values.push(V::String(t.script_json(router)));
            }
        }
        Data::Pointer(p)=>{
            values.extend([p.client_x,p.client_y,p.pointer_id as f64,p.button as f64,p.buttons as f64].map(V::Number));
            values.extend([p.modifiers.shift_key,p.modifiers.ctrl_key,p.modifiers.alt_key,p.modifiers.meta_key].map(V::Bool));
            values.extend([V::String(p.pointer_type.into()),V::Bool(p.is_primary),V::Number(p.pressure as f64),V::Number(p.detail as f64)]);
        }
        Data::Wheel{mouse,delta,mode}=>{
            values.extend([mouse.client_x,mouse.client_y,delta[0],delta[1],*mode as u8 as f64,delta[2]].map(V::Number));
            values.extend([mouse.modifiers.shift_key,mouse.modifiers.ctrl_key,mouse.modifiers.alt_key,mouse.modifiers.meta_key].map(V::Bool));
        }
        Data::Input{target_value,input_type,is_composing,data}=>{
            if target_value.is_none() && ctx.event.kind()==Kind::Input{return false}
            values.extend([V::String(target_value.as_deref().unwrap_or_default().to_owned()),V::String(input_type.clone()),V::Bool(*is_composing),
                data.clone().map_or_else(missing,V::String)]);
        }
        Data::FormData(data)=>values.push(V::String(data.event_json())),
        Data::Submit{submitter}=>values.push(submitter.map_or_else(missing,|el|V::String(router.id(el).unwrap_or_default()))),
        Data::Base if matches!(ctx.event.kind(),Kind::Scroll|Kind::Scrollend)=>{
            for node in [ctx.target(),ctx.current_target]{
                values.extend(router.scroll_offset(node).unwrap_or_default().map(V::Number));
                values.push(V::String(router.id(node).unwrap_or_default()));
            }
        }
        Data::Base if matches!(ctx.event.kind(),Kind::Invalid|Kind::Load|Kind::Error|Kind::Abort)=>values.push(V::String(router.id(ctx.target()).unwrap_or_default())),
        Data::TextCommit(text) if ctx.event.kind()==Kind::Input && !(script_fields)=>{
            values.extend([V::String(text.clone()),V::String(String::new()),V::Bool(false),missing()]);
        }
        Data::SelectValue(text)|Data::TextCommit(text)=>values.push(V::String(text.clone())),
        Data::Composition(text)=>values.push(V::String(text.clone())),
        Data::Drag{mouse,..}=>{
            let Some(store)=ctx.data_transfer() else{return false};
            values.extend([mouse.client_x,mouse.client_y].map(V::Number));
            values.extend([V::String(store.event_json()),V::String(store.effect_allowed().into()),V::String(store.drop_effect().into())]);
            values.extend([mouse.modifiers.shift_key,mouse.modifiers.ctrl_key,mouse.modifiers.alt_key,mouse.modifiers.meta_key].map(V::Bool));
            values.extend([mouse.button as f64,mouse.buttons as f64,mouse.detail as f64].map(V::Number));
        }
        _=>{}
    }
    // A select or choice produces Event, not InputEvent. Rust still needs
    // fixed scalar offsets before the common event fields.
    let choice_value=if matches!(ctx.event.kind(),Kind::Click|Kind::Input|Kind::Change){
        router.choice_value(ctx.target())
    }else{None};
    if !(script_fields) && ctx.target()!=ctx.current_target {
        let abi=handler.strip_prefix("rvOnLive").or_else(||handler.strip_prefix("rvOnScript")).or_else(||handler.strip_prefix("rvOnScalar")).or_else(||handler.strip_prefix("rvOn")).unwrap_or("");
        if (abi.starts_with("Editor") || abi.starts_with("Value")) && let Some(value)=choice_value.as_deref() {
            values.push(V::String(value.into()));
        }
        if abi.starts_with("Editor") && !matches!(ctx.event.data(),Data::Input{..}|Data::TextCommit(_)){
            values.extend([V::String(String::new()),V::Bool(false),V::String(String::new())]);
        }
    }
    if handler.starts_with("rvOnScriptEditor"){
        values.push(V::Bool(matches!(ctx.event.data(),Data::Input{..})));
    }
    let reference=match ctx.event.data(){
        Data::Pointer(p)|Data::Mouse(p)=>Some(p.related_target),
        Data::Focus{related_target}=>Some(*related_target),
        Data::Toggle{source,..}=>Some(*source),
        _=>None,
    };
    if let Some(other)=reference{
        values.push(other.map_or_else(missing,|el|V::String(router.id(el).unwrap_or_default())));
    }
    if let Data::Pointer(p)|Data::Mouse(p)=ctx.event.data(){
        values.extend([p.movement_x,p.movement_y].map(V::Number));
    }
    // Only choice elements reserve these Rust scalar slots. Script listeners
    // also observe a descendant's checked state via the event target.
    // A delegated adapter has fixed operands even when the target changes
    // between a text editor, a choice and an ordinary element.
    let adapter_choice=handler.starts_with("rvOnScriptEditor") || handler.starts_with("rvOnScriptValue") || handler.starts_with("rvOnScriptChoice");
    if adapter_choice && choice_value.is_none(){
        values.extend([V::Bool(false),V::Bool(false),V::String(String::new()),V::String(String::new())]);
    }
    if (script_fields || adapter_choice || ctx.target()==ctx.current_target)
        && matches!(ctx.event.kind(),Kind::Click|Kind::Input|Kind::Change) {
        if let Some(state)=router.checkbox(ctx.target()){
            values.extend([V::Bool(state.checked),V::Bool(state.indeterminate)]);
        }else if let Some(checked)=router.radio_checked(ctx.target()){
            values.extend([V::Bool(checked),V::Bool(false)]);
        }
        if let Some(value)=choice_value{
            values.push(V::String(value.into()));
            if script_fields || adapter_choice {
                let kind=if router.checkbox(ctx.target()).is_some(){"checkbox"}else{"radio"};
                values.push(V::String(kind.into()));
            }
        }
    }
    true
}
fn dispatch_model(router:&ruvue_runtime::events::Router,ctx:&ruvue_runtime::events::Context<'_>,queue:&std::cell::RefCell<Vec<RoutedCall>>,port:&ruvue_runtime::ListenerPort,event:&str,row:&str,version:Option<&str>){
    let args=model_args(event,row,version);
    let result=port.invoke(router.listener_frame(ctx),handler(event),args);
    queue.borrow_mut().push(RoutedCall::Listener(result.map(|_|())));
}
struct RequiredControl {
    handle:Handle, instance:u64, editor:bool, missing:bool,
}
impl RequiredControl {
    fn invalid(&self)->bool {
        if self.editor {standard_input::editor_empty(self.handle).unwrap_or(self.missing)}
        else {self.missing}
    }
}
#[derive(Clone)]
struct FormTarget {
    button:Handle, owner:Handle, owner_id:u64, reset:bool, validate:bool,
    controls:std::rc::Rc<Vec<RequiredControl>>,
}
type FormTargets=std::rc::Rc<std::cell::RefCell<HashMap<u64,FormTarget>>>;
fn script_form_action(forms:&FormTargets,nav:&std::cell::RefCell<Navigation>,id:u64,op:&ruvue_runtime::app::WebOp)->ruvue_runtime::app::WebValue{
    use ruvue_runtime::app::{WebValue as V,WebOp as W};
    let Some(target)=forms.borrow().get(&id).cloned() else{return V::Missing};
    let mut invalid=target.controls.iter().filter(|control|control.invalid());
    match op {
        W::FormActivation=>{
            let mut result=vec![target.owner_id.to_string(),if target.reset{"reset"}else{"submit"}.into()];
            result.extend(invalid.map(|control|control.instance.to_string()));
            return V::Classes(result)
        }
        W::FormReport(instance)=>{
            if let Some(control)=invalid.find(|control|Some(control.instance)==instance.parse().ok()){
                nav.borrow_mut().pending.push(Route::Focus(control.handle,false));
            }
        }
        W::FormFinish(owner) if owner.parse::<u64>().ok()==Some(target.owner_id) && invalid.next().is_none()=>{
            nav.borrow_mut().pending.push(Route::Form(target.button,Some(target.owner)));
        }
        _=>{}
    }
    V::Missing
}
fn template_form_click(spec:&Template,id:u64,forms:&FormTargets,tree:&std::rc::Rc<standard_input::InputTree>,nav:&std::rc::Rc<std::cell::RefCell<Navigation>>,action:&str)->impl Fn()+use<>{
    let route=(matches!(spec.button_action,Some("submit"|"reset")) &&
        ruvue_runtime::events::event_binding::template_click(action,false).is_some()).then(||
        (std::rc::Rc::downgrade(nav),std::rc::Rc::downgrade(tree),forms.clone()));
    move ||{
        let Some((nav,tree,forms))=&route else{return};
        let (Some(nav),Some(tree))=(nav.upgrade(),tree.upgrade()) else{return};
        activate_form_button(forms,id,&tree,&nav);
    }
}
fn activate_form_button(forms:&FormTargets,id:u64,tree:&standard_input::InputTree,nav:&std::cell::RefCell<Navigation>){
    // Drop the registry borrow before any listener can dispatch again.
    let Some(target)=forms.borrow().get(&id).cloned() else{return};
    let accepted={
        let invalid:Vec<_>=target.controls.iter().filter(|c|c.invalid()).map(|c|c.handle).collect();
        if !invalid.is_empty(){
            let mut report=None;
            for h in invalid {
                if !dispatch_form(tree,h,ruvue_runtime::events::Kind::Invalid,None) && report.is_none(){report=Some(h);}
            }
            if let Some(h)=report{nav.borrow_mut().pending.push(Route::Focus(h,false));}
            return
        }
        use ruvue_runtime::events::Kind;
        let kind=if target.reset{Kind::Reset}else{Kind::Submit};
        if dispatch_form(tree,target.owner,kind,Some(target.button)){return}
        Some(target.owner)
    };
    nav.borrow_mut().pending.push(Route::Form(target.button,accepted));
}
fn editor_projection(spec:&Template,instance:u64)->Option<(u64,usize,Option<usize>)>{
    if !spec.value_property{return None}
    // Only direct bindings have a scalar slot. Row-local fields follow the
    // ordinary list publication and keep their identity checks.
    let bindings=&/* @projection_slots */SLOTS;
    let slot=|name:&str| bindings.iter().position(|n| *n==name);
    let value=slot(spec.editor?)?;
    let now=spec.value_now.and_then(|(dynamic,name)| if dynamic{slot(name)}else{None});
    Some((instance,value,now))
}
fn dispatch_listener(router:&ruvue_runtime::events::Router,ctx:&ruvue_runtime::events::Context<'_>,queue:&std::cell::RefCell<Vec<RoutedCall>>,port:Option<&ruvue_runtime::ListenerPort>,event:&str,row:&str,notification:bool,mut values:Vec<ruvue_runtime::Value>,editor:Option<(u64,usize,Option<usize>)>){
    use ruvue_runtime::Value as V;
    let active=event.starts_with("rvOnLive");
    // A script parent in a Rust host resolves the same mounted elements as
    // document.getElementById. Its composed path needs keys as well as IDs.
    if event.starts_with("rvOnScript") {
        router.project_script_listener(ctx,&mut values,true);
    } else {
        router./* @projection */project_listener(ctx,&mut values,!active && !event.starts_with("rvOnScalar"));
    }
    if active { values.push(V::String(String::new())); }
    if let Some(port)=port {
        let (method,mut args)=/* @dom_method */("__rvStandard",vec![V::String(event.into()),V::String(row.into())]);
        args.extend(values);
        if notification && (ctx.event.kind()==ruvue_runtime::events::Kind::Click || port.serving_request()) && ctx.target()==ctx.current_target && router.only_listener(ctx) {
            queue.borrow_mut().push(RoutedCall::Notification(method.into(),args,Box::new(router.listener_frame(ctx))));
            return;
        }
        let mut frame=router.listener_frame(ctx);
        if ctx.current_target==ctx.target() && ctx.event.kind()==ruvue_runtime::events::Kind::Keydown
            && matches!(ctx.event.data(),ruvue_runtime::events::Data::Keyboard(k) if !k.is_composing)
            && let Some((id,slot,now))=editor {
            frame.watch_editor(id,slot,now);
        }
        let result=port.invoke(frame,method,args);
        if let Ok(decision)=&result {decision.apply(ctx);}
        queue.borrow_mut().push(RoutedCall::Listener(result.map(|_|())));
    } else {
        queue.borrow_mut().push(RoutedCall::Listener(Err(ruvue_runtime::Error::Closed)));
    }
}
// Even elements without handlers need a stable EventTarget. Store a
// reconciliation snapshot only for elements with declared listeners.
struct BoundListeners {
    names:Box<[(String,String,Option<String>)]>,
    versions:std::rc::Rc<[Option<String>]>,
}
type BoundTarget = (Handle, u64, Option<Box<BoundListeners>>);
// In a dense preorder the index recovers the entire key. Verify this on
// every reconciliation, including the native epoch. On the first structural
// mismatch transfer even the removed rows to the keyed path, so retain()
// still detaches their listeners and preserves the original callback order.
enum BoundTargets {
    Dense(Vec<Option<BoundTarget>>),
    Keyed(BTreeMap<Key,BoundTarget>),
}
impl Default for BoundTargets {
    fn default()->Self { Self::Dense(Vec::new()) }
}
impl BoundTargets {
    fn key(i:usize)->Key {
        let mut key=Key::default();
        key.0=i;
        key
    }
    fn prepare(&mut self,order:&[Key]) {
        let Self::Dense(rows)=self else{return};
        if order.iter().enumerate().all(|(i,k)| *k==Self::key(i)) {
            if order.len()>rows.len() { rows.resize_with(order.len(),||None); }
        } else {
            *self=Self::Keyed(std::mem::take(rows).into_iter().enumerate()
                .filter_map(|(i,row)|Some((Self::key(i),row?))).collect());
        }
    }
    fn retain(&mut self,mut keep:impl FnMut(&Key,&mut BoundTarget)->bool){
        match self {
            Self::Keyed(map)=>map.retain(keep),
            Self::Dense(rows)=>for (i,row) in rows.iter_mut().enumerate(){
                if let Some(target)=row && !keep(&Self::key(i),target) { *row=None; }
            },
        }
    }
    fn is_empty(&self)->bool {
        match self {
            Self::Keyed(map)=>map.is_empty(),
            Self::Dense(rows)=>rows.iter().all(Option::is_none),
        }
    }
    fn contains_key(&self,k:&Key)->bool {
        match self {
            Self::Keyed(map)=>map.contains_key(k),
            Self::Dense(rows)=>rows[k.0].is_some(),
        }
    }
    fn remove(&mut self,k:&Key){
        match self {
            Self::Keyed(map)=>{map.remove(k);}
            Self::Dense(rows)=>rows[k.0]=None,
        }
    }
    fn insert(&mut self,k:&Key,value:BoundTarget){
        match self {
            Self::Keyed(map)=>{map.insert(k.clone(),value);}
            Self::Dense(rows)=>rows[k.0]=Some(value),
        }
    }
}
#[derive(Default)]
struct NativeEvents {
    document_current:bool,
    patch_document:bool,
    spin_attrs:std::rc::Rc<std::cell::RefCell<HashMap<u64,std::rc::Rc<SpinAttribute>>>>,
    spin_changes:std::rc::Rc<std::cell::RefCell<std::collections::BTreeSet<u64>>>,
    inline_document:bool,
    select_fields:HashMap<usize,(std::sync::Arc<[usize]>,Option<usize>)>,
    document_host:Option<ruvue_runtime::app::Host>,
    document_actions:BTreeMap<u64,(ruvue_runtime::events::Element,ruvue_runtime::events::Token)>,
    forms:FormTargets,
    // @range_state
    focus_requests:std::rc::Rc<std::cell::RefCell<Vec<(u64,ruvue_runtime::events::Element,bool)>>>,
    document:std::rc::Rc<std::cell::RefCell<ruvue_runtime::app::ListenerDocument>>,
    port:Option<ruvue_runtime::ListenerPort>,
    web_port:std::rc::Rc<std::cell::RefCell<Option<ruvue_runtime::ListenerPort>>>,
    tree:std::rc::Rc<standard_input::InputTree>,
    dynamic:bool,
    hooks:WebHooks,
    subscriptions:std::rc::Rc<std::cell::RefCell<BTreeMap<u64,ruvue_runtime::app::Registration>>>,
    bound:BoundTargets,
    dynamic_names:std::collections::HashMap<(Handle,usize),(String,ruvue_runtime::events::Site)>,
    sources:std::collections::HashMap<Handle,ui::ListenerId>,
    ready:bool,
    fullscreen_root:Option<ruvue_runtime::events::Element>,
    resize:Option<(ruvue_runtime::events::Element,Option<[f32;2]>)>,
    // @dialog_state
    proposals:std::collections::HashMap<ruvue_runtime::events::Element,(String,bool)>,
    selection_configured:bool,
    accepted_select:std::rc::Rc<std::cell::Cell<Option<ruvue_runtime::events::Element>>>,
    motions:standard_input::MotionQueue,
    pseudo_origins:std::collections::HashMap<Handle,(ruvue_runtime::events::Element,&'static str)>,
    toggles:standard_input::ToggleQueue,
    disclosures:std::collections::HashMap<ruvue_runtime::events::Element,bool>,
}
impl Template {
    fn document_classes(&self,switches:usize,classes:usize)->impl Iterator<Item=&str> {
        self.query_classes.iter().map(query_class_entry).filter_map(move |(name,g,l)|
            ((g==0 || switches & g != 0) && (l==0 || classes & l != 0)).then_some(name))
    }
}
impl NativeEvents {
    // Only patch data that does not change the event tree, control state or
    // listener bindings. A later mismatch still rebuilds the complete snapshot.
    fn patch_element(&mut self,switches:usize,t:&Template,prev:Option<&Mounted>,m:&Mounted,owner:impl FnOnce()->Option<u64>)->bool{
        let Some(p)=prev else{return false};
        if p.handle!=m.handle || p.instance!=m.instance || p.parent!=m.parent
            || p.versions!=m.versions || p.generation!=m.generation
            || p.semantics!=m.semantics || p.state!=m.state || p.disabled!=m.disabled
            || p.hidden!=m.hidden || p.ancestor_hidden!=m.ancestor_hidden || p.css_scroll!=m.css_scroll
            || p.readonly!=m.readonly || p.invalid!=m.invalid || p.placeholder!=m.placeholder
            || p.value_text!=m.value_text || p.label!=m.label || p.sections!=m.sections
            || !p.spans.is_empty() || !m.spans.is_empty() || p.spin_attr.is_some() || m.spin_attr.is_some()
            || t.html_rtl[p.variant]!=t.html_rtl[m.variant]
            || t.interaction[p.variant].1!=t.interaction[m.variant].1 {return false}
        if p.classes==m.classes && p.text==m.text {return true}
        // Anonymous text is appended to its logical owner. Only replace a
        // complete nonempty leaf. Mixed content and element children fall back.
        if t.source_tag.is_empty() && t.editor.is_none() && p.classes==m.classes
            && let (Some(before),Some(after))=(p.text.as_deref(),m.text.as_deref())
            && !before.is_empty() && !after.is_empty() && let Some(key)=owner()
        {
            return self.document.borrow_mut().replace_leaf_text(key,before,after)
        }
        t.source_element() && Self::write_content(&mut self.document.borrow_mut(),switches,t,p,m.classes,m.text.as_deref())
    }
    fn write_content(doc:&mut ruvue_runtime::app::ListenerDocument,switches:usize,t:&Template,p:&Mounted,classes:usize,text:Option<&str>)->bool{
        if p.classes!=classes && !doc.replace_classes(p.instance,t.document_classes(switches,classes)){
            return false
        }
        if p.text.as_deref()==text{return true}
        let (Some(old),Some(new))=(p.text.as_deref(),text) else{return false};
        doc.replace_leaf_text(p.instance,old,new)
    }
}
// Template and Web listeners share one native slot per element and event group.
#[derive(Default)]
struct WebHooks(std::collections::HashMap<(ruvue_runtime::events::Element,bool),(u64,bool,Vec<ui::ListenerId>)>);
impl WebHooks {
    fn group(kind:ruvue_runtime::events::Kind)->Option<bool>{
        use ruvue_runtime::events::Kind::*;
        match kind { Scroll|Scrollend=>Some(true),Dragenter|Dragleave|Dragover|Drop=>Some(false),_=>None }
    }
    fn ensure(&mut self,tree:&std::rc::Rc<standard_input::InputTree>,scene:&mut Scene,m:&Mounted,
        spec:&Template,kind:ruvue_runtime::events::Kind)->Result<(),String>{
        use ruvue_runtime::events::Kind;
        let el=tree.element(m.handle).ok_or("Missing Router element")?;
        if kind==Kind::Change && spec.editor.is_some(){tree.watch_change(el,false);}
        let Some(scroll)=Self::group(kind) else{return Ok(())};
        self.attach(tree,scene,m,el,scroll,false)
    }
    fn template(&mut self,tree:&std::rc::Rc<standard_input::InputTree>,scene:&mut Scene,m:&Mounted,
        el:ruvue_runtime::events::Element,scroll:bool,enabled:bool)->Result<(),String>{
        if enabled{return self.attach(tree,scene,m,el,scroll,true)}
        if let Some((_,needed,_))=self.0.get_mut(&(el,scroll)){*needed=false;}
        Ok(())
    }
    fn attach(&mut self,tree:&std::rc::Rc<standard_input::InputTree>,scene:&mut Scene,m:&Mounted,
        el:ruvue_runtime::events::Element,scroll:bool,template:bool)->Result<(),String>{
        if let Some((_,needed,_))=self.0.get_mut(&(el,scroll)){
            *needed|=template;
            return Ok(())
        }
        let ids=if scroll{
            tree.observe_scroll(scene,m.handle).map_err(|e|format!("Scroll: {e:?}"))?.to_vec()
        }else{
            vec![tree.observe_drop(scene,m.handle).map_err(|e|format!("Drop: {e:?}"))?]
        };
        self.0.insert((el,scroll),(m.instance,template,ids));
        Ok(())
    }
    fn prune(&mut self,scene:&mut Scene,tree:&standard_input::InputTree,subs:&BTreeMap<u64,ruvue_runtime::app::Registration>){
        self.0.retain(|&(el,scroll),(id,template,tokens)|{
            if tree.router.mounted(el) && (*template || subs.values().any(|reg|reg.instance==*id && Self::group(reg.kind)==Some(scroll))){return true}
            for token in tokens.drain(..){scene.unlisten(token);}
            false
        });
    }
}
impl NativeEvents {
    fn sample_window_size(&mut self, scene:&Scene) {
        use ruvue_runtime::events::{Kind,Data,Event};
        if let (Some(host),Some(el))=(&self.document_host,self.fullscreen_root) {
            for kind in host.take_fullscreen_events() {
                if !self.tree.router.mounted(el){break}
                let event=Event::new(kind,Data::Base,true,false).expect("fullscreen flags");
                let _=self.tree.router.dispatch(el,&event);
            }
        }
        let Some((el,previous))=&mut self.resize else{return};
        if !self.tree.router.mounted(*el){self.resize=None;return}
        let size=scene.logical_size();
        if previous.replace(size).is_some_and(|old|old!=size) {
            let event=Event::new(Kind::Resize,Data::Base,false,false).expect("resize flags");
            let _=self.tree.router.dispatch(*el,&event);
        }
    }
}
fn dispatch_form(tree:&standard_input::InputTree,h:Handle,kind:ruvue_runtime::events::Kind,submitter:Option<Handle>)->bool{
        use ruvue_runtime::events::{Kind,Event,Data};
        let Some(el)=tree.element(h) else{return true};
        let data=if kind==Kind::Submit{
            Data::Submit{submitter:submitter.and_then(|handle|tree.element(handle))}
        }else{Data::Base};
        let event=Event::new(kind,data,kind!=Kind::Invalid,true).expect("form event flags");
        !tree.router.dispatch(el,&event).is_ok_and(|o|o.target_alive&&!o.default_prevented)
    }
// A flat repeat is emitted one template at a time. Verify each column
// against the root keys before walking the rectangle in document order.
// Store one range per repeat, never a second set of rows or parent links.
fn document_blocks(order:&[Key],specs:&[Template],flat:&FlatRows)->Option<Vec<(usize,usize,usize)>> {
    let mut blocks=Vec::new();
    let mut i=0;
    while i<order.len() {
        let root=order[i].0;
        if order[i].row().is_empty(){i+=1;continue}
        let width=*flat.widths.get(specs[root].list?)?;
        let count=order[i..].iter().take_while(|k|k.0==root).count();
        let end=i.checked_add(count.checked_mul(width)?)?;
        let columns=order.get(i..end)?;
        if width==0 || columns[..count].iter().any(|k|k.row().is_empty()){return None}
        for (c,column) in columns.chunks_exact(count).enumerate().skip(1) {
            // Only direct children are known to be in source order here.
            if specs.get(root+c)?.parent!=Some(root) || column.iter().zip(columns).any(|(k,p)|
                k.0!=root+c || k.1!=p.1) {return None}
        }
        blocks.push((i,count,width));
        i=end;
    }
    Some(blocks)
}

impl Live {
    fn form_event(&self,h:Handle,kind:ruvue_runtime::events::Kind,submitter:Option<Handle>)->bool{
        self.native_events.ready && dispatch_form(&self.native_events.tree,h,kind,submitter)
    }
    fn before_toggle(&self,target:Handle,opening:bool,source:Option<Handle>)->bool {
        standard_input::ToggleQueue::before(&self.native_events.tree,target,opening,source)
    }
    fn queue_toggle(&self,target:Handle,opening:bool,source:Option<Handle>) {
        self.native_events.toggles.push(&self.native_events.tree,target,opening,source);
    }
    fn select_owner<'a>(&'a self,mut key:&'a Key)->&'a Key{
        while !self.specs[key.0].render_root {
            let Some(parent)=self.mounted.get(key).and_then(|m|m.parent.as_ref()) else {break};
            key=parent;
        }
        key
    }
    // A visible update in the same component patches a controlled select's
    // value even if the source stayed equal. An unobserved write does not.
    fn observe_select_render(&mut self,desired:&[Desired],partial:bool){
        if self.native_events.proposals.is_empty(){return}
        let pending:Vec<_>=self.native_events.proposals.iter().filter_map(|(&el,(phase,seen))|{
            if *seen || !phase.starts_with('>'){return None}
            let key=self.order.iter().find(|k|self.mounted.get(k).is_some_and(|m|self.native_events.tree.element(m.handle)==Some(el)))?;
            Some((el,self.select_owner(key).clone()))
        }).collect();
        for (el,owner) in pending {
            let updated=desired.iter().any(|d|{
                let Some(old)=self.mounted.get(&d.key) else {
                    return !self.specs[d.key.0].render_root && d.parent.as_ref().is_some_and(|p|self.select_owner(p)==&owner)
                };
                (old.text!=d.text || old.sections!=d.sections || old.classes!=d.classes || old.inline!=d.inline
                 || old.disabled!=d.disabled || old.state!=d.state || old.placeholder!=d.placeholder
                 || (self.specs[d.key.0].selection.is_none() && old.semantics!=d.semantics))
                    && self.select_owner(&d.key)==&owner
            }) || (!partial && self.order.len()!=desired.len() && {
                let kept=desired.iter().map(|d|&d.key).collect::<BTreeSet<_>>();
                self.order.iter().any(|k|!kept.contains(k) && self.select_owner(k)==&owner)
            });
            if updated && let Some(entry)=self.native_events.proposals.get_mut(&el){entry.1=true;}
        }
    }
    fn sync_standard(&mut self,scene:&mut Scene,model:&Model)->Result<(),String>{
        let switches=model.switches;
        use ruvue_runtime::events::{Data,Handler,Kind,Site,event_binding};
        use ruvue_runtime::Value as V;
        let listeners=self.native_events.document_host.as_ref().map(|app|app.document_listeners()).unwrap_or_default();
        let needs_input=self.native_events.ready || self.native_events.dynamic || !listeners.is_empty() || self.needs_standard_input();
        let state=&mut self.native_events;
        if !needs_input{return Ok(())}
        let tree=&state.tree;
        if !state.ready {
            tree.install(scene);
            // @drag_install
            // @dialog_install
            let dismissal=self.light_dismiss.clone();
            // @range_init
            tree.observe_raw(move |scene,event,reply|{
                use ui::{PointerPhase,RawInput};
                // @range_raw
                let mut state=dismissal.borrow_mut();
                if let RawInput::Key{event,..}=event && event.pressed && event.key=="Tab"
                    && !reply.prevent_default && !event.ctrl && !event.alt && !event.meta
                    && !state.order.is_empty() && scene.active_popup().is_none()
                    && let Some(at)=state.order.iter().position(|h|Some(*h)==scene.focused()){
                    let n=state.order.len();
                    let limit=if state.cycle {n}else if event.shift {at}else{n-at-1};
                    let next=(1..=limit).map(|delta|if event.shift {(at+n-delta)%n}else{(at+delta)%n})
                        .find(|i|!state.excluded.contains(&state.order[*i]));
                    if let Some(i)=next {
                        state.tab=Some(state.order[i]);
                        reply.prevent_default=true;
                    }
                }
                if state.stack.is_empty(){return}
                // @search_escape
                match event {
                    RawInput::Key{event,..} if event.pressed && event.key=="Escape" && !reply.prevent_default=>{
                        let target=*state.stack.last().unwrap();
                        state.queue.push((target,true));
                        reply.prevent_default=true;
                    }
                    RawInput::Pointer{hit,contact,buttons,..}=>{
                        let owner=hit.and_then(|h|state.owners.get(&h).copied());
                        match contact.phase {
                            PointerPhase::Start if buttons.count_ones()==1=>state.start=Some((contact.id,owner)),
                            PointerPhase::End if *buttons==0=>{
                                if state.start.take()==Some((contact.id,owner)){
                                    let close:Vec<_>=state.stack.iter().rev().copied().take_while(|h|Some(*h)!=owner).collect();
                                    state.queue.extend(close.into_iter().map(|h|(h,false)));
                                }
                            }
                            PointerPhase::Cancel=>state.start=None,
                            _=>{}
                        }
                    }
                    _=>{}
                }
            });
            tree.install_editor(scene);
            // @install_clipboard
            state.ready=true;
        }
        if !state.selection_configured {
            // @install_selection
            state.selection_configured=true;
        }
        state.motions.flush_removed(tree,scene);
        let patched=std::mem::take(&mut state.patch_document)
            && listeners.is_empty() && state.document_actions.is_empty()
            && state.subscriptions.borrow().is_empty() && state.hooks.0.is_empty();
        state.document_current=false;
        if !patched {
        let mut rebind_drop=std::collections::HashSet::new();
        state.bound.prepare(&self.order);
        state.bound.retain(|key,(h,id,binding)|{
            let (old,versions)=match binding.as_deref(){
                Some(b)=>(b.names.as_ref(),b.versions.as_ref()),
                None=>(&[][..],&[][..]),
            };
            let same=self.mounted.get(key).filter(|m|m.instance==*id && m.versions.starts_with(versions) && self.specs[key.0].standard.iter().copied().eq(old.iter().map(|(n,e,g)|(n.as_str(),e.as_str(),g.as_deref()))));
            if same.is_some_and(|m|m.handle==*h){return true}
            if let Some(token)=state.sources.remove(h){scene.unlisten(token);tree.drag_defaults_remove(*h);}
            // A physical reorder can replace the handle without replacing the EventTarget.
            if let Some(m)=same && let Some(el)=tree.rebind_handle(*h,m.handle){
                for scroll in [false,true]{
                    if let Some((_,template,ids))=state.hooks.0.remove(&(el,scroll)){
                        for id in ids{scene.unlisten(id);}
                        if template && !scroll{rebind_drop.insert(el);}
                    }
                }
                if let Some(origin)=state.pseudo_origins.remove(h){state.pseudo_origins.insert(m.handle,origin);}
                for i in 0..old.len(){
                    if let Some(binding)=state.dynamic_names.remove(&(*h,i)){
                        state.dynamic_names.insert((m.handle,i),binding);
                    }
                }
                *h=m.handle;
                return true
            }
            state.pseudo_origins.remove(h);
            state.dynamic_names.retain(|(owner,_),_|owner!=h);
            tree.remove(*h);
            false
        });
        state.proposals.retain(|el,_|tree.router.mounted(*el));
        let captures_scroll=self.specs.iter().any(|s|s.standard.iter().any(|(name,_,_)|{
            let mut parts=name.split('.');
            (name.starts_with('[') || matches!(parts.next(),Some("scroll"|"scrollend")))&&parts.any(|p|p=="capture")
        }));
        // A sibling editor may observe edits requested by the terminal click.
        // Its input listeners still run synchronously during the edit.
        let notifications=listeners.is_empty() && !state.dynamic && self.specs.iter().all(|s|
            s.standard.iter().all(|(name,_,_)|*name=="click" || (s.editor.is_some() && *name=="input")) &&
            !matches!(s.source_tag,"form"|"details"|"dialog"|"a"|"label") &&
            s.popover.is_none() && s.popup.is_none() && s.href.is_none() && s.href_field.is_none());
        let mut selected=Vec::new();
        // A mount without key reordering can visit the map sequentially
        // during both projections. Repeats and moves retain document order.
        let mounted=&self.mounted;
        let order=&self.order;
        let sequential=mounted.keys().eq(order);
        let ordered=|| {
            let mut values=mounted.values();
            order.iter().filter_map(move |key| {
                let node=if sequential { values.next() } else { mounted.get(key) }?;
                Some((key,node))
            })
        };
        {
            let mut document=state.document.borrow_mut();
            let mut forms=state.forms.borrow_mut();
            forms.clear();
            let mut constrained=HashMap::<Handle,std::rc::Rc<Vec<RequiredControl>>>::new();
            document.begin_with_capacity(self.order.len());
            let mut spins=state.spin_attrs.borrow_mut();
            spins.clear();
            state.inline_document=false;
            // Repeated templates can be mounted column first. The document
            // closes text ranges in preorder, so visit a row's descendants
            // before the next row. Keep the original listener binding order.
            let mut heads=HashMap::<Option<&Key>,usize>::new();
            let mut links=Vec::new();
            let repeats=order.iter().any(|k|!k.row().is_empty());
            let blocks=self.flat.as_ref().filter(|_|repeats)
                .and_then(|flat|document_blocks(order,&self.specs,flat));
            if repeats && blocks.is_none() {
                links.reserve(order.len());
                for key in order.iter().rev() {
                    let node=&mounted[key];
                    links.push((key,node,heads.insert(node.parent.as_ref(),links.len())));
                }
            }
            let mut pending=Vec::new();
            let mut cursor=heads.remove(&None);
            let mut direct=ordered();
            let mut offset=0;
            let mut ranges=blocks.as_deref().unwrap_or_default();
            let preorder=std::iter::from_fn(||{
                if blocks.is_some(){
                    let mut pos=offset;
                    if let Some(&(start,count,width))=ranges.first() && offset>=start {
                        let n=offset-start;
                        pos=start+(n%width)*count+n/width;
                        if n+1==count*width {ranges=&ranges[1..];}
                    }
                    let key=order.get(pos)?;
                    offset+=1;
                    return Some((key,&mounted[key]))
                }
                if links.is_empty(){return direct.next()}
                let (key,node,sibling)=links[cursor.take()?];
                pending.extend(sibling);
                cursor=heads.remove(&Some(key)).or_else(||pending.pop());
                Some((key,node))
            });
            for (key,m) in preorder {
                let spec=&self.specs[key.0];
                let parent=m.logical_parent(&self.mounted,&self.specs)
                    .filter(|(k,_)|self.specs[k.0].source_element()).map(|(_,m)|m.instance);
                let mut append_content=|document:&mut ruvue_runtime::app::ListenerDocument,owner:u64|{
                    if m.spans.is_empty(){
                        m.with_source_text(spec,|text|document.append_text(owner,text));
                        return;
                    }
                    state.inline_document=true;
                    let mut next=0;
                    let mut stack=Vec::new();
                    for pos in 0..=m.sections.len(){
                        while stack.last().is_some_and(|&(_,end)|end<=pos) { stack.pop(); }
                        while let Some(&(start,len,_,_,parent_index,classes))=spec.run_ids.get(next){
                            if start as usize!=pos{break}
                            let (key,id)=&m.spans[next];
                            let parent=if parent_index==0{owner}else{m.spans[parent_index as usize-1].0};
                            document.push(*key,Some(parent),"span",(!id.is_empty()).then_some(id.as_str()),None,classes.split_whitespace());
                            document.set_layout_flags(*key,spec.html_rtl[m.variant],m.hidden);
                            if len>0 {stack.push((*key,pos+len as usize));}
                            next+=1;
                        }
                        if let Some(piece)=m.sections.get(pos)
                            && spec.runs[pos].0!=GENERATED_RUN {
                            document.append_text(stack.last().map_or(owner,|v|v.0),piece);
                        }
                    }
                };
                if !spec.source_element(){
                    if spec.source_tag.is_empty() && let Some(owner)=parent {
                        append_content(&mut document,owner);
                    }
                    continue
                }
                if (m.semantics.required || matches!(spec.button_action,Some("submit"|"reset"))) &&
                    let Some(k)=Self::owner_key(&self.specs,&self.order,&self.mounted,key){
                    let owner=&self.mounted[k];
                    if m.semantics.required && !m.disabled && !m.readonly {
                        let missing=Self::required_missing(spec,m,scene,model,||self.order.iter().any(|other|
                            self.mounted.get(other).is_some_and(|node|node.state &&
                                node.semantics.radio_group()==m.semantics.radio_group() &&
                                Self::owner_key(&self.specs,&self.order,&self.mounted,other)==Some(k))));
                        std::rc::Rc::get_mut(constrained.entry(owner.handle).or_default()).unwrap().push(RequiredControl{
                            handle:m.handle,instance:m.instance,editor:spec.editor.is_some(),missing,
                        });
                    }
                    if matches!(spec.button_action,Some("submit"|"reset")) && !m.html_disabled(spec.source_tag){
                        let reset=spec.button_action==Some("reset");
                        forms.insert(m.instance,FormTarget{button:m.handle,owner:owner.handle,owner_id:owner.instance,reset,controls:Default::default(),
                            validate:!reset && !spec.no_validate && !self.specs[k.0].no_validate});
                    }
                }
                document.push(m.instance,parent,spec.source_tag,m.semantics.element_id.as_deref(),m.semantics.bound_role.or(spec.authored_role),
                    spec.document_classes(switches,m.classes));
                document.set_layout_flags(m.instance,spec.html_rtl[m.variant],m.hidden || spec.contents);
                document.control_attributes(m.instance,m.html_disabled(spec.source_tag),m.semantics.index);
                let selected=m.aria_selected(spec);
                if spec.active_descendant.is_some() || spec.checked_field.is_some(){
                    let checked=matches!(m.semantics.bound_role.or(spec.role),Some("menuitemcheckbox"|"radio")) && spec.checked_field.is_some();
                    document.composite_attributes(m.instance,m.semantics.active_descendant.as_deref(),checked.then_some(m.state));
                }
                document.aria_states(m.instance,m.semantics.accessible_disabled,selected,m.semantics.aria_multiselectable);
                if let Some(text)=m.placeholder.as_deref(){document.placeholder(m.instance,text);}
                if let Some(a)=&m.spin_attr{spins.insert(m.instance,a.clone());}
                if let Some(href)=m.semantics.href.as_deref(){document.anchor_href(m.instance,href);}
                if m.semantics.expanded.is_some() || m.semantics.tree_checked.is_some() || spec.value_text.is_some() || spec.aria_hidden.is_some() {
                    let mut attrs=m.semantics.data_attrs.as_deref().unwrap_or_default().to_vec();
                    if spec.value_text.is_some() && let Some(text)=&m.value_text {attrs.push(("aria-valuetext".into(),text.clone()));}
                    if spec.aria_hidden.is_some(){attrs.push(("aria-hidden".into(),m.semantics.aria_hidden.to_string()));}
                    if let Some(open)=m.semantics.expanded{attrs.push(("aria-expanded".into(),open.to_string()));}
                    if let Some(checked)=m.semantics.tree_checked{attrs.push(("aria-checked".into(),checked.map(|v|v.to_string()).unwrap_or_else(||"mixed".into())));}
                    document.data_attributes(m.instance,&attrs);
                }else if let Some(attrs)=m.semantics.data_attrs.as_deref(){document.data_attributes(m.instance,attrs);}
                if let Some(attrs)=m.semantics.button_attrs.as_ref(){document.button_attributes(m.instance,attrs);}
                append_content(&mut document,m.instance);
            }
            for target in forms.values_mut(){
                if target.validate && let Some(group)=constrained.get(&target.owner){target.controls=group.clone();}
            }
            if !heads.is_empty(){return Err("Unreachable document parent".into())}
            document.finish();
        }
        // @range_cleanup
        state.disclosures.retain(|el,_| tree.router.mounted(*el));
        let mut dynamic_targets=Vec::new();
        let rebinding=!state.bound.is_empty();
        if !rebinding {tree.reserve_elements(self.order.len());}
        for (key,m) in ordered(){
            let h=m.handle;
            if self.specs[key.0].source_tag=="summary"
                && let Some((parent,owner))=m.logical_parent(&self.mounted,&self.specs)
                && self.specs[parent.0].source_tag=="details"
                && let Some(el)=tree.element(owner.handle)
                && let Some(open)=m.semantics.expanded
                && state.disclosures.insert(el,open).unwrap_or(false)!=open
            {
                state.toggles.push(tree,owner.handle,open,None);
            }
            let spec=&self.specs[key.0];
            // @range_register
            let checkbox=spec.source_tag=="input" && matches!(spec.role,Some("checkbox"|"switch"));
            let radio=spec.source_tag=="input" && spec.role==Some("radio");
            let blocked=m.semantics.inert || m.hidden || (m.disabled && !m.semantics.focusable_disabled) || /* @focus_blocked */ false;
            let associate=|el|{
                state.document.borrow_mut().associate(m.instance,el,blocked);
            };
            let sync_disabled=|el|tree.router.set_disabled_control(el,m.html_disabled(spec.source_tag)).map_err(|e|format!("Disabled state: {e:?}"));
            let sync_choice=|el|->Result<(),String>{
                let fields=m.semantics.choice.as_ref().ok_or("Missing choice fields")?;
                tree.router.set_choice_value(el,&fields.value).map_err(|e|format!("Choice value: {e:?}"))?;
                if radio {
                    let name=m.semantics.radio_group().ok_or("Missing radio group")?;
                    let form=Self::owner_key(&self.specs,&self.order,&self.mounted,key).map(|k|self.mounted[k].handle);
                    let group=format!("{:?}",(name,radio_owner(name,key.row())?,form));
                    tree.router.set_radio(el,group.into(),m.state)
                } else {
                    tree.router.set_checkbox(el,ruvue_runtime::events::CheckboxState{
                        checked:m.state,indeterminate:m.semantics.mixed,
                    })
                }.map_err(|e|format!("Choice state: {e:?}"))
            };
            // @drag_source
            // A capture listener needs the descendant's native notification even
            // when no handler is declared on that scroller. Recheck changing CSS axes.
            let dynamic=&m.versions[spec.standard.len()..];
            if !dynamic.is_empty() {dynamic_targets.push((key,m));}
            let observe_scroll=dynamic.iter().any(|name|matches!(name.as_deref(),Some("scroll"|"scrollend"))) || spec.standard.iter().any(|(name,_,_)| matches!(name.split('.').next(),Some("scroll"|"scrollend")))
                || captures_scroll && (m.css_scroll || spec.editor.is_some() || m.semantics.element_id.is_some());
            // @dialog_register
            let existing=tree.element(h);
            if let Some(el)=existing && state.bound.contains_key(key){
                if spec.parent.is_some_and(|i| self.specs[i].source_tag=="$teleport") {
                    let parent=m.logical_parent(&self.mounted,&self.specs).and_then(|(_,p)|tree.element(p.handle));
                    tree.router.reparent(el,parent).map_err(|e|format!("Event parent: {e:?}"))?;
                }
                associate(el);
                sync_disabled(el)?;
                tree.router.set_instance(el,m.instance).map_err(|e|format!("Element instance: {e:?}"))?;
            tree.router.set_id(el,m.semantics.element_id.as_deref()).map_err(|e|format!("Element id: {e:?}"))?;
                state.hooks.template(tree,scene,m,el,true,observe_scroll)?;
                if rebind_drop.contains(&el){state.hooks.template(tree,scene,m,el,false,true)?;}
                if checkbox || radio {sync_choice(el)?;}
                continue
            }
            let fresh=existing.is_none();
            if rebinding {state.bound.remove(key);}
            let parent=m.logical_parent(&self.mounted,&self.specs).and_then(|(_,parent)|tree.element(parent.handle));
            let el=tree.mount(h,parent).map_err(|e|format!("Event tree: {e:?}"))?;
            if matches!(spec.source_tag,"body"|"$viewport") && parent.is_none() {
                state.fullscreen_root=Some(el);
                if let Some(host)=&state.document_host{host.bind_fullscreen_root(m.instance);}
            }
            associate(el);
            sync_disabled(el)?;
            if let Some(parent)=parent {
                if !spec.source_element(){tree.retarget_input(h,parent);}
                match spec.source_tag {
                    "$before"=>{state.pseudo_origins.insert(h,(parent,"::before"));},
                    "$after"=>{state.pseudo_origins.insert(h,(parent,"::after"));},
                    _=>{}
                }
            }
            tree.router.set_instance(el,m.instance).map_err(|e|format!("Element instance: {e:?}"))?;
            tree.router.set_id(el,m.semantics.element_id.as_deref()).map_err(|e|format!("Element id: {e:?}"))?;
            if checkbox || radio {
                sync_choice(el)?;

                // Vue installs the choice model on change, ahead of user bubble listeners.
                if let Some(action)=spec.event {
                    let action=action.to_owned();
                    let queue=self.keys.clone();
                    let at=key.clone();
                    let version=m.generation.clone();
                    let port=state.port.clone();
                    let resets=self.reset_choices.clone();
                    let choice_tree=std::rc::Rc::downgrade(tree);
                    tree.router.listen(el,Kind::Change,Default::default(),move|router,ctx|{
                        if ctx.target()==el {
                            let checked=router.checkbox(el).is_none_or(|state|state.checked);
                            // Make the model visible to subsequent synchronous change listeners.
                            if let Some(port)=&port && resets.borrow().is_empty() {
                                dispatch_model(router,ctx,&queue,port,&action,at.row(),version.as_deref());
                                return;
                            }
                            if let Some(h)=choice_tree.upgrade().and_then(|tree|tree.current_handle(el)){
                                queue.borrow_mut().push(RoutedCall::Choice(action.clone(),at.clone(),h,version.clone(),checked));
                            }
                        }
                    }).map_err(|e|format!("Choice model: {e:?}"))?;
                }
            }
            if let Some([_,accept,_])=spec.selection {
                let accept=accept.to_owned();
                let queue=self.keys.clone();
                let row=key.row().clone();
                let version=m.generation.clone();
                let port=state.port.clone();
                let accepted=state.accepted_select.clone();
                tree.router.listen(el,Kind::Change,Default::default(),move|router,ctx|{
                    if ctx.target()==el && matches!(ctx.event.data(),Data::SelectValue(_)){
                        if let Some(port)=&port {
                            dispatch_model(router,ctx,&queue,port,&accept,&row,version.as_deref());
                            accepted.set(Some(el));
                        }
                    }
                }).map_err(|e|format!("Select model: {e:?}"))?;
            }
            let editor_slots=editor_projection(spec,m.instance);
            // @seed_selection
            state.hooks.template(tree,scene,m,el,true,observe_scroll)?;
            let mut drop_target=false;
            for (index,&(name,event,_)) in spec.standard.iter().enumerate(){
                if name.starts_with('['){continue}
                let version=m.versions[index].clone();
                let plan=event_binding::lower(&format!("@{name}"),Handler::Any,0).map_err(|e|e.reason.to_string())?;
                if matches!(plan.kind,Kind::Change|Kind::Input) && spec.editor.is_some(){
                    tree.watch_change(el,plan.kind==Kind::Input && event.starts_with("__rvTextModel"));
                }
                if plan.kind==Kind::Resize {
                    if !matches!(spec.source_tag,"body"|"$viewport"){return Err("resize targets window only".into())}
                    state.resize=Some((el,None));
                }
                // @check_node_parent
                // @check_clipboard
                drop_target |= matches!(plan.kind,Kind::Dragenter|Kind::Dragleave|Kind::Dragover|Kind::Drop);
                let row=key.row().clone();
                let queue=self.keys.clone();
                let input_tree=matches!(plan.kind,Kind::Click|Kind::Input|Kind::Change).then(||std::rc::Rc::downgrade(tree));
                let mut site=Site::default();
                let notification=notifications && ((name=="click" && matches!(spec.source_tag,"button"|"div"|"span"))
                    || (name=="input" && spec.editor.is_some()))
                    && spec.event.is_none() && spec.switch.is_none() && spec.close.is_none()
                    && spec.selection.is_none() && !event.starts_with("rvOnLive") && !event.starts_with("rvOnScript");
                let action=event.to_owned();
                let port=state.port.clone();
                let form_click=template_form_click(spec,m.instance,&state.forms,tree,&self.navigation,&action);
                let focus_tree=std::rc::Rc::downgrade(tree);
                let pending_focus=state.focus_requests.clone();
                site.install(&tree.router,el,plan,move|router,ctx|{
                    let event=action.as_str();
                    if event.starts_with("__rvTextModel") && standard_input::provisional(ctx.event){return}
                    if router.apply_template_action(ctx,event,&form_click){return}
                    if let Data::Pointer(p)=ctx.event.data(){
                        match event {
                            "@setPointerCapture"=>{let _=router.set_pointer_capture(ctx.current_target,p.pointer_id);return;}
                            "@releasePointerCapture"=>{let _=router.release_pointer_capture(ctx.current_target,p.pointer_id);return;}
                            _=>{}
                        }
                    }
                    if let Some(cmd)=event.strip_prefix("@drag/"){
                        if let Some(store)=ctx.data_transfer(){
                            if let Some(v)=cmd.strip_prefix("effectAllowed:"){store.set_effect_allowed(v);}
                            else if let Some(v)=cmd.strip_prefix("dropEffect:"){store.set_drop_effect(v);}
                            else if let Some((ty,v))=cmd.strip_prefix("set:").and_then(|s|s.split_once('\0')){store.set_data(ty,v);}
                            else if cmd=="clear"{store.clear_data(None);}
                            else if let Some(ty)=cmd.strip_prefix("clear:"){store.clear_data(Some(ty));}
                        }
                        return
                    }
                    let mut values=Vec::new();
                    if let Some(version)=&version{values.extend([V::String(version.clone()),V::String(row.clone())]);}
                    if !project_native_fields(router,ctx,Some(event),&mut values){return}
                    if ctx.target()==el && ctx.event.kind()==Kind::Input && let Some(tree)=input_tree.as_ref().and_then(|t|t.upgrade()){tree.handled_edit(ctx.target());}
                    dispatch_listener(router,ctx,&queue,port.as_ref(),event,&row,notification,values,editor_slots);
                    if let Some(tree)=focus_tree.upgrade(){tree.publish_focus(&pending_focus,ctx.event.kind());}
                }).map_err(|e|format!("Listener: {e:?}"))?;
            }
            state.hooks.template(tree,scene,m,el,false,drop_target)?;
            if fresh && spec.popup.is_some_and(|(..,anchored)|anchored) && spec.close.is_none(){
                state.toggles.push(tree,h,true,None);
            }
            let binding=(!spec.standard.is_empty()).then(||Box::new(BoundListeners{
                names:spec.standard.iter().map(|&(n,e,g)|(n.to_owned(),e.to_owned(),g.map(str::to_owned))).collect(),
                versions:if dynamic.is_empty(){m.versions.clone()}else{m.versions[..spec.standard.len()].into()},
            }));
            state.bound.insert(key,(h,m.instance,binding));
        }
        // The path is complete now. Rebind in original order without
        // looking up every static listener a second time.
        for (key,m) in dynamic_targets {
            let spec=&self.specs[key.0];
            let Some(el)=tree.element(m.handle) else{continue};
            let editor_slots=editor_projection(spec,m.instance);
            let mut names=m.versions[spec.standard.len()..].iter().flatten();
            let mut drop_target=false;
            for (i,&(name,event,_)) in spec.standard.iter().enumerate(){
                let Some((_,byte,mods))=event_binding::dynamic_parts(name) else{
                    drop_target|=matches!(name.split('.').next(),Some("dragover"|"dragenter"|"dragleave"|"drop"));
                    continue
                };
                let ty=names.next().ok_or("Missing dynamic event binding")?;
                drop_target|=matches!(ty.as_str(),"dragover"|"dragenter"|"dragleave"|"drop");
                let (previous,site)=state.dynamic_names.entry((m.handle,i)).or_default();
                if ty==previous{continue}
                // Never leave a stale callback or a false cache hit after a failed rebind.
                site.clear(&tree.router);
                previous.clear();
                if ty.is_empty(){continue}
                let kind=Kind::parse(ty).ok_or_else(||format!("Unknown dynamic event {ty} at byte {byte}"))?;
                if kind==Kind::Resize && !matches!(spec.source_tag,"body"|"$viewport"){return Err(format!("resize targets window only at byte {byte}"))}
                let queue=self.keys.clone();
                let row=key.row().clone();
                let version=m.versions[i].clone();
                if matches!(kind,Kind::Change|Kind::Input) && spec.editor.is_some(){tree.watch_change(el,false);}

                let action=event.to_owned();
                let port=state.port.clone();
                let form_click=template_form_click(spec,m.instance,&state.forms,tree,&self.navigation,&action);
                let focus_tree=std::rc::Rc::downgrade(tree);
                let pending_focus=state.focus_requests.clone();
                site.bind(&tree.router,el,&format!("@{ty}{mods}"),Handler::Any,byte,move|router,ctx|{
                    let event=action.as_str();
                    if event.starts_with("__rvTextModel") && standard_input::provisional(ctx.event){return}
                    if router.apply_template_action(ctx,event,&form_click){return}
                    let mut values=Vec::new();
                    if let Some(version)=&version{values.extend([V::String(version.clone()),V::String(row.clone())]);}
                    if (/* @script_payload */true || event.starts_with("rvOnScriptDynamic"))
                        && !project_native_fields(router,ctx,Some(event),&mut values){return}
                    dispatch_listener(router,ctx,&queue,port.as_ref(),event,&row,false,values,editor_slots);
                    if let Some(tree)=focus_tree.upgrade(){tree.publish_focus(&pending_focus,ctx.event.kind());}
                }).map_err(|e|format!("Dynamic listener at byte {}: {}",e.byte,e.reason))?;
                if kind==Kind::Resize && state.resize.is_none(){state.resize=Some((el,None));}
                previous.clone_from(ty);
            }
            state.hooks.template(tree,scene,m,el,false,drop_target)?;
        }
        let mut subscriptions=state.subscriptions.borrow_mut();let registrations=&mut *subscriptions;
        registrations.retain(|_,registration|{
            if registration.instance==0 && registration.active(){return true}
            let target=Self::lookup_instance(&self.positions,&self.order,&self.mounted,registration.instance).map(|(_,m)|m)
                .and_then(|m|tree.element(m.handle));
            registration.bind(&tree.router,target)
        });
        state.hooks.prune(scene,tree,registrations);
        for reg in registrations.values(){
            if let Some((key,m))=Self::lookup_instance(&self.positions,&self.order,&self.mounted,reg.instance){
                state.hooks.ensure(tree,scene,m,&self.specs[key.0],reg.kind)?;
            }
        }
        // Finish mounting the path before publishing the two independent events.
        for key in &self.order {
            let Some([_,_,discard])=self.specs[key.0].selection else{continue};
            let Some(m)=self.mounted.get(key) else{continue};
            let Some(el)=tree.element(m.handle) else{continue};
            if let Some(text)=m.semantics.proposal.as_deref(){
                if !state.proposals.get(&el).is_some_and(|(old,_)|old==text){
                    let previous=state.proposals.insert(el,(text.into(),false));
                    selected.push((key,m,el,text,discard,previous));
                }
            }else{state.proposals.remove(&el);}
        }
        for (key,m,el,text,discard,previous) in selected {
            state.accepted_select.set(None);
            // Controlled values reproject between events. A model binding
            // writes at the change target and keeps its original proposal.
            let (kinds,value):(&[Kind],&str)=match text.as_bytes().first(){
                Some(b'+')=>(&[Kind::Input,Kind::Change],&text[1..]),
                Some(b'>')=>(&[Kind::Input],&text[1..]),
                Some(b'=')=>(&[Kind::Change],&text[1..]),
                Some(b'?')=>{
                    let old=previous.as_ref().filter(|(_,rendered)|!*rendered).and_then(|(s,_)|s.strip_prefix('>'));
                    (&[Kind::Change],old.unwrap_or(&text[1..]))
                },
                _=>return Err("Invalid selection phase".into()),
            };
            for &kind in kinds {
                if !tree.router.mounted(el){break;}
                let mut event=ruvue_runtime::events::Event::new(kind,Data::SelectValue(value.into()),true,false)
                    .map_err(|e|format!("Select event: {e:?}"))?;
                if kind==Kind::Change && !text.starts_with('+') {
                    let (slots,index)=state.select_fields.entry(key.0).or_insert_with(||{
                        let owner=|mut index:usize|{
                            while !self.specs[index].render_root {
                                let Some(parent)=self.specs[index].parent else{break};
                                index=parent;
                            }
                            index
                        };
                        let scope=owner(key.0);
                        let mut names=BTreeSet::new();
                        for (i,t) in self.specs.iter().enumerate(){
                            // A generated option label follows the proposed value. It
                            // cannot itself establish that the owner rendered.
                            if owner(i)!=scope || t.source_tag=="$select-value" || t.selection.is_some(){continue}
                            names.extend([t.text,t.condition,t.editor,t.label_field,t.list].into_iter().flatten());
                            names.extend(t.run_ids.iter().filter(|r|r.2).map(|r|r.3));
                            names.extend(t.runs.iter().filter(|r|r.0==1).map(|r|r.1));
                            names.extend(t.class_fields.iter().copied());
                        }
                        let bindings=&/* @projection_slots */SLOTS;
                        let slots=bindings.iter().enumerate().filter_map(|(i,n)|names.contains::<str>(n).then_some(i)).collect();
                        let index=bindings.iter().position(|n|*n==self.specs[key.0].selection.unwrap()[0]);
                        (slots,index)
                    });
                    if let Some(index)=*index { event.watch_select_render(slots.clone(),index); }
                }
                tree.router.dispatch(el,&event).map_err(|e|format!("Select dispatch: {e:?}"))?;
            }
            let mut queue=self.keys.borrow_mut();
            if state.accepted_select.take()!=Some(el) {
                queue.push(RoutedCall::DiscardSelect(discard.to_owned(),key.row().clone(),m.generation.clone()));
            }
        }
        }
        for (&h,clocks) in &self.css_clocks{
            let (Some(el),Some(plan))=(tree.element(h),&clocks.previous) else{continue};
            let origin=state.pseudo_origins.get(&h).copied();
            for (&id,a) in clocks.players.iter().zip(&plan.animations){
                state.motions.track_origin(id,el,a.timing.name.to_string(),false,origin);
            }
            for (prop,transition) in &clocks.running {
                if let Some((key,_))=plan.base.iter().find(|(k,_)|css_property(k)==*prop){
                    state.motions.track_origin(transition.id,el,key.to_string(),true,origin);
                }
            }
        }
        let document=(!listeners.is_empty()).then(||tree.router.environment_target(false));
        // Both snapshots are ordered by registration ID. Walk them once, even
        // when many components subscribe to the same document event.
        let mut active = listeners.iter().map(|entry| entry.0).peekable();
        state.document_actions.retain(|id, (element, token)| {
            while active.next_if(|candidate| candidate < id).is_some() {}
            if Some(*element) == document && active.peek() == Some(id) {
                return true;
            }
            tree.router.remove(*element, *token);
            false
        });
        if let Some(document)=document {
            for (id,kind,capture,passive) in listeners {
                if state.document_actions.contains_key(&id){continue}
                let port=state.port.clone();
                let queue=self.keys.clone();
                let focus_tree=std::rc::Rc::downgrade(tree);
                let pending_focus=state.focus_requests.clone();
                let token=tree.router.listen(document,kind,ruvue_runtime::events::Options{capture,passive,..Default::default()},move|router,ctx|{
                    let Some(port)=port.as_ref() else{return};
                    let result=port.invoke(router.listener_frame(ctx),"__rvDocumentListener",vec![V::String(id.to_string())]);
                    if let Ok(decision)=&result{decision.apply(ctx);}
                    queue.borrow_mut().push(RoutedCall::Listener(result.map(|_|())));
                    if let Some(tree)=focus_tree.upgrade(){tree.publish_focus(&pending_focus,ctx.event.kind());}
                }).map_err(|e|format!("Document listener: {e:?}"))?;
                state.document_actions.insert(id,(document,token));
            }
        }
        state.motions.flush(tree);
        // @reconcile_mouse
        tree.sync_focus(scene);
        state.document_current=true;
        Ok(())
    }
}
