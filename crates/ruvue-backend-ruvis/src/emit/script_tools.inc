use super::*;
// @listener_api
use ruvue_runtime::app::{self, Action, Data, Listener, Reply as R, payload};
use std::{collections::VecDeque, rc::Rc};
type Inbox = Rc<RefCell<VecDeque<Data>>>;
fn push(q: &Inbox, msg: Data) {
    let mut q = q.borrow_mut();
    if q.len() == 128 {
        q.pop_front();
    }
    q.push_back(msg);
}

#[derive(Default)]
pub(super) struct Ports {
    slots: BTreeMap<u64, Slot>,
    waiting: Vec<(u64, u64)>,
    frame: u64,
    profiling: bool,
    requests: u64,
    failures: u64,
    report: Option<Data>,
}
#[derive(Default)]
struct Slot {
    collection: Option<Store>,
    registrations: Registrations,
    events: Inbox,
    motion: Option<ui::ClockId>,
    art: Option<Art>,
    drop_enabled: Rc<std::cell::Cell<bool>>,
}
impl Ports {
    pub(super) fn presented(&mut self, index: &[app::MountedElement], app: &app::Host) {
        self.frame += 1;
        if self.slots.is_empty() && self.waiting.is_empty() {
            return;
        }
        let mounted: BTreeSet<_> = index.iter().map(|n| n.node.instance).collect();
        self.slots.retain(|i, _| mounted.contains(i));
        for (i, t) in self.waiting.drain(..) {
            app.finish(
                t,
                if mounted.contains(&i) {
                    R::Data(payload!({"frame":self.frame}))
                } else {
                    R::Cancelled
                },
            );
        }
    }
    pub(super) fn pick(&self, s: &Scene, i: u64, position: [f32; 2]) -> Option<app::Pick> {
        let world = self.slots.get(&i)?.art.as_ref()?.world.as_ref()?;
        let point = world.viewport_point(s, position)?;
        Some(app::Pick {
            point,
            shape: world.hit(point).map(|id| id.to_string()),
        })
    }
    pub(super) fn wait(&mut self, i: u64, t: u64) {
        self.waiting.push((i, t));
    }
    pub(super) fn resize(&mut self, scene: &mut Scene) {
        for slot in self.slots.values_mut() {
            if let Some(art) = &mut slot.art
                && let Err(err) = art.sync(scene)
            {
                push(&slot.events, payload!({"kind":"graphicsError","error":err}));
            }
        }
    }
    pub(super) fn execute(
        &mut self,
        s: &mut Scene,
        h: Handle,
        i: u64,
        spec: &Template,
        reduce: bool,
        op: Action,
        ticket:u64,
    ) -> Option<(R, bool)> {
        let slot = self.slots.entry(i).or_default();
        match op {
            Action::Profile(enable) => {
                if self.profiling!=enable {self.requests=0;self.failures=0;}
                self.profiling=enable;
                s.set_render_timing(enable);
                if !enable { self.report=None; }
                Some((R::Applied,true))
            }
            Action::Report => Some((R::Data(self.report.clone()?),false)),
            Action::Collection(cmd) if spec.source_tag=="div" => collection(s,h,slot,cmd),
            Action::Motion(cmd) => motion(s, h, slot, reduce, cmd),
            Action::Listen(l) => listen(s, h, slot, spec, l,ticket).map(|r| (r, false)),
            Action::Canvas(_) | Action::Drawing(_) => art(s, h, slot, spec, op),
            _ => None,
        }
    }
}
fn listen(s: &mut Scene, h: Handle, slot: &mut Slot, spec: &Template, l: Listener,ticket:u64) -> Option<R> {
    let queue = slot.events.clone();
    let scope=match &l{
        Listener::Shortcut(c)=>format!("shortcut:{c:?}"),
        Listener::Unlisten(token)=>return Some(slot.registrations.remove(s,&token)),
        Listener::Gesture=>"gesture".into(),
        Listener::Touch(..)=>"touch".into(),
        Listener::Contact=>"contact".into(),
        Listener::Drop(_)=>"drop".into(),
        Listener::DragSource(_)=>"drag".into(),
        _=>String::new()
    };
    match l{
        Listener::Unlisten(_)=>unreachable!(),
        Listener::Events=>return Some(R::Data(Data::Array(queue.borrow_mut().drain(..).collect()))),
        Listener::Shortcut(c)=>{
            let key=if c.physical{ui::KeyMatch::Physical(c.key.clone())}else{ui::KeyMatch::Logical(c.key.clone())};
            let event=payload!({"kind":"shortcut","chord":c});
            register!(s,slot,scope,ticket,on_shortcut,listen_shortcut,h,ui::Shortcut{key,ctrl:c.ctrl,alt:c.alt,shift:c.shift,meta:c.meta,repeat:c.repeat},
                move |_|push(&queue,event.clone())).ok()?;
        }
        Listener::ClearShortcuts=>{s.clear_shortcuts(h);slot.registrations.clear_shortcuts();},
        Listener::Gesture=>{
            if spec.drag[0].is_some() || spec.gestures.is_some(){return None}
            register!(s,slot,scope,ticket,on_gesture,listen_gesture,h,move |target,g|{
                if target!=h{return false}
                use ui::Gesture::*;
                let (kind,point)=match g{
                    Context(x,y)=>("context",[*x,*y]),Double(x,y)=>("double",[*x,*y]),
                    Drag(x,y)=>("drag",[*x,*y]),Drop(x,y)=>("dragEnd",[*x,*y]),
                    Cancel=>("cancel",[0,0]),Shortcut(..)=>return false,
                };
                push(&queue,payload!({"kind":kind,"point":point}));
                matches!(g,Drag(..)|Drop(..)|Cancel)
            }).ok()?;
        }
        Listener::Contact=>register!(s,slot,scope,ticket,on_contact,listen_contact,h,move |c|push(&queue,payload!({
            "kind":"contact","device":format!("{:?}",c.device),"phase":format!("{:?}",c.phase),
            "id":c.id.to_string(),"point":c.position,"pressure":c.pressure,"tilt":c.tilt
        }))).ok()?,
        Listener::Touch(slop,delay)=>{
            let arena=ui::TouchArena::new(slop,std::time::Duration::from_millis(delay.into())).ok()?;
            register!(s,slot,scope,ticket,on_touch_gesture,listen_touch_gesture,h,arena,move |event|{
                use ui::TouchAction::*;
                push(&queue,match event{
                    Pan(delta)=>payload!({"kind":"pan","delta":delta}),
                    Transform{center,pan,scale,radians}=>payload!({"kind":"transform","center":center,"pan":pan,"scale":scale,"radians":radians}),
                    Hold(p)=>payload!({"kind":"hold","point":p}),
                    End=>payload!({"kind":"touchEnd"}),Cancel=>payload!({"kind":"touchCancel"})
                });
            }).ok()?;
        }
        Listener::DragSource(data)=>{
            let offer=data.map(|t|ui::DragOffer::new(ui::Transfer::Text(t),None)).transpose().ok()?;
            if let Some(data)=offer{
                register!(s,slot,scope,ticket,set_drag_source,listen_drag_source,h,data).ok()?;
            }else{
                s.set_drag_source(h,None).ok()?;
                slot.registrations.clear(s,&scope);
            }
        }
        Listener::Drop(enabled)=>{
            slot.drop_enabled.set(enabled);
            if !enabled {slot.registrations.clear(s,&scope);}
            if enabled{
                let active=slot.drop_enabled.clone();
                register!(s,slot,scope,ticket,on_drop,listen_drop,h,move |phase,p,data|{
                    let ui::Transfer::Text(t)=data else{return false};
                    if !active.get() || t.len()>65536{return false}
                    push(&queue,payload!({"kind":"drop","phase":format!("{phase:?}"),"point":p,"text":if matches!(phase,ui::DropPhase::Drop){Some(t)}else{None}}));
                    true
                }).ok()?;
            }
        }
    }
    Some(R::Applied)
}
