const environmentRows=new WeakMap();
const environmentHandlers=new Set();
function dispatchEnvironment(target,event,trusted){
    const parent=target===document?defaultView:null;
    return dispatchLocal(target,event,trusted,(node,type)=>environmentRows.get(node)?.get(type),parent);
}
function environmentEvents(types,read,details=()=>({}),sources=WINDOW){
    const rows=new Map();
    let previous;
    // The document owns visibility tracking even for window-only listeners.
    const observeVisibility=()=>{};
    function refreshEnvironment(){
        if(types.some(type=>rows.has(type))){
            if(!deliveries.has(deliverEnvironment)){
                previous=read();
                deliveries.set(deliverEnvironment,sources);
            }
        }else deliveries.delete(deliverEnvironment);
    }
    function cleanup(){
        for(const set of rows.values()){
            for(const row of set){row.unroute?.();row.release?.();row.unlink?.();}
            set.clear();
        }
        rows.clear();
        environmentHandlers.delete(cleanup);
        deliveries.delete(deliverEnvironment)
    }
    function deliverEnvironment(){
        const next=read();
        if(!live||!next)return;
        const before=previous;previous=next;
        if(!before)return;
        for(const [type,set] of [...rows]){
            if(!types.includes(type)||!live||rows.get(type)!==set||next[type]===before[type]||next[type]==null||before[type]==null)continue;
            if((type==="focus"||type==="blur")&&!next[type])continue;
            const target=set.values().next().value.target;
            const kind=type==="change"?"MediaQueryListEvent":
                type==="focus"||type==="blur"?"FocusEvent":"Event";
            const init=type==="visibilitychange"?{bubbles:true}:type==="change"?details(next):{view:target};
            dispatchEnvironment(target,new __rvEventCore.interfaces[kind](type,init),true);
        }
    }
    return {
        dispatchEvent(event){return dispatchEnvironment(this,event,false)},
        addEventListener(type,fn){
            const row=listenerOptions(arguments,false,this===document||this===defaultView);
            if(!live||row.signal?.aborted||row.fn==null)return;
            environmentRows.set(this,rows);
            environmentHandlers.add(cleanup);
            const visibility=this===defaultView&&row.type==="visibilitychange";
            if(visibility&&!rows.has(row.type))document.addEventListener(row.type,observeVisibility);
            if(!rows.has(row.type))rows.set(row.type,new Set());
            const set=rows.get(row.type);
            // A consumed once token can still have a delivery in flight.
            // Only a live registration prevents adding the same callback.
            for(const current of set){
                if(current.fn===row.fn && current.capture===row.capture && !current.disposed?.())return;
            }
            row.target=this;
            // Local targets also participate in platform element dispatch.
            if((this===document || this===defaultView) &&
               typeof __rvDynamicInterfaces!=="undefined" && Object.hasOwn(__rvDynamicInterfaces,row.type) &&
               row.type!=="visibilitychange" && row.type!=="resize"){
                const id=call("subscription");
                const window=this===defaultView;
                const order=web("0",{subscribeEnvironment:[row.type,row.capture,row.once,id,row.passive,window]});
                if(order){
                    row.document=document;
                    row.id=id;
                    if(row.once)row.disposed=()=>!call("subscribed",String(id));
                    row.invoke=invoke;
                    row.notify=event=>invokeListener(row.fn,this,event);
                    const sites=environmentSites[Number(window)];
                    if(!sites.has(row.type))sites.set(row.type,new Map());
                    const group=sites.get(row.type);
                    group.set(order,row);
                    row.release=()=>{
                        group.delete(order);
                        if(!group.size)sites.delete(row.type);
                        platformRows.delete(String(id));
                        call("unsubscribe",String(id));
                    };
                    row.receive=event=>{
                        if(row.once)row.detach();
                        const state=__rvEventCore.eventState(event);
                        state.currentTarget=this;
                        invoke(()=>invokeListener(row.fn,this,event));
                    };
                    platformRows.set(String(id),row);
                }
            }
            if(!row.release && (this===document || this===defaultView)){
                const routes=globalRoutes[Number(this===defaultView)];
                if(!routes.has(row.type))routes.set(row.type,new Set());
                const group=routes.get(row.type);
                row.document=document;
                group.add(row);
                row.unroute=()=>{
                    group.delete(row);
                    if(!group.size)routes.delete(row.type);
                };
            }
            row.detach=()=>{
                if(!set.delete(row))return;
                row.unroute?.();
                row.release?.();
                row.unlink?.();
                if(!set.size){
                    rows.delete(row.type);
                    if(visibility)document.removeEventListener(row.type,observeVisibility);
                    refreshEnvironment();
                }
                if(!rows.size)cleanup();
            };
            row.unlink=bindAbort(row.signal,row.detach);
            set.add(row);
            refreshEnvironment();
        },
        removeEventListener(type,fn){
            const row=listenerOptions(arguments,true);
            if(row.fn==null)return;
            for(const current of rows.get(row.type)??[]){
                if(current.fn===row.fn && current.capture===row.capture)current.detach();
            }
        }
    }
}
