
mod system_windows {
    use super::*;
    use desktop::{CloseDecision,DesktopEvent};
    use ruvue_runtime::app::{Host as Port,WindowEvent as Event,WindowSnapshot,Monitor};
    pub fn driver()->ruvue_runtime::app::DesktopCapabilities{
        let d=desktop::capabilities();
        ruvue_runtime::app::DesktopCapabilities{popup:d.popup,tray:d.tray,frame:d.frame,cursor:d.cursor,hidden_frame:d.hidden_frame,properties:d.properties,icon:d.icon,topmost:d.topmost,taskbar:d.taskbar}
    }
    // Opened precedes the first presentation. Keep only the latest observation until binding.
    #[derive(Default)]
    struct Routes{
        pending:BTreeMap<usize,WindowSnapshot>,
        live:BTreeMap<usize,Port>,
    }
    thread_local!{static ROUTES:RefCell<Routes>=RefCell::default();}
    pub fn attach(w:&desktop::Wake,port:Port){
        let Some(i)=w.window_index() else{return};
        ROUTES.with_borrow_mut(|routes|{
            if let Some(state)=routes.pending.remove(&i){port.observe_window(state,Event::Opened)}
            routes.live.insert(i,port);
        })
    }
    pub fn command(w:&desktop::Wake,cmd:DesktopCommand)->bool{
        match cmd{
            DesktopCommand::Shell(cmd)=>{
                use ruvue_runtime::app::ShellCommand as R;
                use desktop::ShellCommand as S;
                w.shell(match cmd {
                    R::Popup(items)=>S::Popup(items),
                    R::Install(id,pixels)=>S::Install(id,pixels),
                    R::Tip(id,text)=>S::Tip(id,text),
                    R::Context(id,items)=>S::Context(id,items),
                    R::Remove(id)=>S::Remove(id),
                })
            }
            DesktopCommand::Query=>w.query_window(),
            DesktopCommand::RequestClose=>w.request_close(),
            DesktopCommand::Resolve(id,ok)=>w.resolve_close(id,ok),
            _=>false
        }
    }
    fn snapshot(s:desktop::WindowState)->WindowSnapshot{
        WindowSnapshot{
            index:s.index,owner:s.owner,modal:s.modal,blocked:s.blocked,focused:s.focused,
            maximized:s.maximized,fullscreen:s.fullscreen,visible:s.visible,minimized:s.minimized,title:s.title,resizable:s.resizable,topmost:s.topmost,
            dark:s.dark,position:s.position,outer_size:s.outer_size,client_position:s.client_position,cursor:s.cursor,size:s.size,scale:s.scale,current_monitor:s.current_monitor,
            monitors:s.monitors.into_iter().map(|m|Monitor{id:m.id,work_area_supported:desktop::capabilities().work_area,work_area:m.work_area,name:m.name,position:m.position,size:m.size,scale:m.scale,primary:m.primary}).collect()
        }
    }
    fn observe(w:&desktop::Wake,event:DesktopEvent)->CloseDecision{
        let Some(i)=w.window_index() else{return CloseDecision::Allow};
        ROUTES.with_borrow_mut(|routes|{
            let (state,event)=match event{
                DesktopEvent::Shell(ev)=>{
                    use desktop::ShellEvent as S;
                    if let Some(port)=routes.live.get(&i){
                        port.observe_shell(match ev{
                            S::Closed(tray,selection)=>Event::MenuClosed{tray,selection},
                            S::PopupFailed(tray)=>Event::MenuFailed{tray},
                            S::Installed(id)=>Event::TrayReady{id},
                            S::Failed(id)=>Event::TrayFailed{id},
                            S::Click(id)=>Event::TrayClick{id},
                            S::Removed(id)=>Event::TrayRemoved{id},
                        });
                    }
                    return CloseDecision::Allow;
                }
                DesktopEvent::Opened(s)=>(s,Event::Opened),
                DesktopEvent::Changed(s)=>(s,Event::Changed),
                DesktopEvent::Snapshot(s)=>(s,Event::Snapshot),
                DesktopEvent::CloseRequested(id)=>{
                    if let Some(p)=routes.live.get(&i) {
                        if p.prevent_window_close(id){return CloseDecision::Cancel;}
                        if p.close_requested(id){
                        w.update(Vec::new);
                        return CloseDecision::Defer;
                        }
                    }
                    return CloseDecision::Allow;
                }
                DesktopEvent::Closed=>{
                    routes.live.remove(&i);routes.pending.remove(&i);return CloseDecision::Allow;
                }
            };
            let state=snapshot(state);
            if let Some(port)=routes.live.get(&i){port.observe_window(state,event);}
            else{routes.pending.insert(i,state);}
            CloseDecision::Allow
        })
    }
    pub fn run(spec:desktop::WindowSpec)->Result<(),String>{
        let result=desktop::run_windows_with_events(vec![spec],observe);
        ROUTES.with_borrow_mut(|r|*r=Routes::default());
        result
    }
}
