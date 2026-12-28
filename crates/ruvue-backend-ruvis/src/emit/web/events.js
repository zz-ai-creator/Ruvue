const listeners = new Map();
function forget(row) {
    row.unlink?.();
    const group=registrations.get(row.token);
    group.delete(row.order);
    if (!group.size) registrations.delete(row.token);
    listeners.delete(row.id);
    platformRows.delete(String(row.id));
    if (!listeners.size) {deliveries.delete(deliver);}
}
function detach(row) {
    call("unsubscribe",String(row.id));
    forget(row);
}
function deliver() {
    // The Router already invoked the listener synchronously. Only release
    // callbacks whose source disappeared between worker turns.
    const retired = call("retiredSubscriptions",JSON.stringify(Array.from(listeners.keys())));
    for (const id of retired) {
        const row = listeners.get(id);
        if (row) forget(row);
    }

}
function listener(el,args,remove) {
    const {type,fn,capture,once,passive,signal}=listenerOptions(args,remove);
    if(!live||signal?.aborted||fn==null)return;
    const token=tokenOf(el);
    for (const row of registrations.get(token)?.values()??[]) {
        if (tokenOf(row.el)===tokenOf(el) && row.type===type && row.fn===fn && row.capture===capture) {
            if (remove) {
                // There can be a pending once delivery and a newer
                // registration of the same function at the same time.
                row.detach(row);
                continue;
            }
            if (!row.once || call("subscribed",String(row.id))) return;
        }
    }
    if(remove)return;
    const id=call("subscription");
    const order=web(token,{subscribeScript:[type,capture,once,id,passive]});
    if (!order)
        return;
    const row={document,order,type,capture,once,el,fn,id,passive,detach,invoke,token,
        notify:e=>invokeListener(fn,__rvEventCore.eventState(e).currentTarget,e)};
    row.unlink=bindAbort(signal,()=>detach(row));
    row.receive=event=>{
        if(row.once)forget(row);
        invoke(()=>row.notify(event));
    };
    platformRows.set(String(id),row);
    listeners.set(id,row);
    if(!registrations.has(token))registrations.set(token,new Map());
    registrations.get(token).set(order,row);
    deliveries.set(deliver,INPUT);
}

// Keep nested dispatch in the originating VM, including the per-element
// click-in-progress guard. Explicit dispatchEvent remains independent.
const clicking=new Set();
function clickElement(el){
    const id=tokenOf(el);
    if(clicking.has(id)||web(id,"disabled"))return;
    clicking.add(id);
    try {
        dispatchScriptEvent(el,new __rvEventCore.interfaces.PointerEvent("click",{
            bubbles:true,cancelable:true,composed:true,pointerId:-1,width:1,height:1
        }));
    } finally {
        clicking.delete(id);
    }
}

// The host snapshots logical ancestors and computes the same phase sequence
// as Router. Clone each listener list only when entering that phase.
function dispatchScriptEvent(el,event,notification=null) {
    const s=checkDispatch(event);
    const route=web(tokenOf(el),{eventPath:[s.bubbles,s.type,s.interfaceName]});
    // An unmounted wrapper can outlive its native node. Its retired
    // listeners and any replacement with the same id are outside this path.
    if(!route)return dispatchLocal(el,event,false,()=>undefined,null);
    const [ids,steps,withWindow,activation]=route;
    const fields=s.fields;
    const guards={
        key:fields?.key??null,button:fields?.button??null,
        modifiers:[!!fields?.ctrlKey,!!fields?.shiftKey,!!fields?.altKey,!!fields?.metaKey]
    };
    s.trusted=notification!==null;
    s.target=el;
    s.path=ids.map(reference);
    s.path.push(document);
    if(withWindow)s.path.push(defaultView);
    // One dispatch state, with the same logical path projected into the
    // listening component's document. Nested dispatch owns its own cache.
    const original=s.path;
    const paths=new Map([[document,original]]);
    let cursor=0;
    s.project=owner=>{
        const scope=typeof __rvEventScopes==="undefined"?null:
            owner?__rvEventScopes.get(owner):__rvEventScopes.root;
        let path=original;
        if(scope){
            path=paths.get(scope.document);
            if(!path){
                path=ids.map(scope.reference);
                path.push(scope.document);
                if(withWindow)path.push(scope.defaultView);
                paths.set(scope.document,path);
            }
        }
        s.path=path;
        s.target=path[0];
        s.currentTarget=path[cursor];
    };
    let choice,completed=false;
    try {
        const allowed=runDispatch(s,steps,(index,capture)=>{
            cursor=index;
            s.project(document);
            const global=index>=ids.length;
            const offset=index-ids.length;
            const routed=global&&environmentSites[offset].get(s.type);
            if(global&&!routed){
                const node=s.path[index];
                if(node)localPhase(event,s,node,globalRoutes[offset].get(s.type),capture);
                return;
            }
            s.currentTarget=s.path[index];
            if(index===0 && !capture && notification?.model){
                invoke(()=>notification.generation==null
                    ? globalThis[notification.model](notification.row,event)
                    : globalThis[notification.model](notification.row,notification.generation));
            }
            const group=global?routed:registrations.get(ids[index]);
            // The Rust router snapshots both kinds of listener together.
            // Resolve each token at invocation time so removals are immediate.
            const sites=(global
                ? web("0",{environmentPhase:[s.type,capture,offset===1]})
                : web(ids[index],{scriptPhase:[s.type,capture]}))??[];
            for(const site of sites){
                if(s.immediate)break;
                const row=group?.get(site);
                if(row){
                    if(!call("subscribed",String(row.id)))continue;
                    if(row.once)row.detach(row);
                    s.passive=row.passive;
                    s.project(row.document);
                    row.invoke(()=>row.notify(event));
                    s.passive=false;
                    continue;
                }
                if(global)continue;
                const claim=web(ids[index],{templateClaim:[site,ids[0],[s.bubbles,s.cancelable,s.composed,s.canceled],guards]});
                if(!claim)continue;
                const [method,key,[stop,immediate,canceled,passive,click],generation]=claim;
                s.stopped ||= stop;
                s.immediate ||= immediate;
                s.canceled ||= canceled;
                if(click)clickElement(original[index]);
                if(method){
                    s.passive=passive;
                    invoke(()=>generation==null ? globalThis[method](key,event)
                        : globalThis[method](key,generation,key,event));
                    s.passive=false;
                }
            }
        },activation?()=>{choice=web(ids[0],"choiceBegin")}:null);
        completed=true;
        return allowed;
    } finally {
        s.project=null;
        s.target=el;
        if(choice && web(ids[0],{choiceFinish:!completed || s.canceled})){
            const [model,row,generation]=choice;
            dispatchScriptEvent(el,new Event("input",{bubbles:true,composed:true}),{});
            dispatchScriptEvent(el,new Event("change",{bubbles:true}),{model,row,generation});
        } else if(activation && !choice && completed && !s.canceled){
            const form=web(ids[0],"formActivation");
            if(form){
                const [owner,type,...invalid]=form;
                if(invalid.length){
                    let report;
                    for(const id of invalid){
                        const allowed=dispatchScriptEvent(reference(id),new Event("invalid",{cancelable:true}));
                        if(allowed && report===undefined)report=id;
                    }
                    if(report!==undefined)web(ids[0],{formReport:report});
                }else{
                    const init={bubbles:true,cancelable:true};
                    const action=type==="reset" ? new Event(type,init)
                        : new __rvEventCore.interfaces.SubmitEvent(type,{...init,submitter:el});
                    if(dispatchScriptEvent(reference(owner),action))web(ids[0],{formFinish:owner});
                }
            }
        }
    }
}
