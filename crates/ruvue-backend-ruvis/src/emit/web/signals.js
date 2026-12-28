function checkDispatch(event) {
    const s=eventState(event);
    if(s.path || s.control){
        const e=Error("Event already dispatching");
        e.name="InvalidStateError";
        throw e;
    }
    return s;
}
function finishDispatch(s){
    s.path=s.currentTarget=null;
    s.phase=0;
    s.stopped=s.immediate=s.passive=false;
}
// Only a signal with consumers needs subscriptions. A passive any() keeps
// its sources, never the reverse. Source ordering preserves the first reason.
function refresh(s){
    if(!s)return;
    if(s.orphan&&s.events.size){
        const events=[...s.events.values()];
        s.events.clear();
        for(const row of events)row.unlink?.()
    }
    const active=!s.aborted&&(s.abortListeners||s.callbacks.size||s.dependents?.size);
    if(active&&!s.release&&s.sources){
        const release=s.sources.map(source=>{
            (source.dependents??=new Set()).add(s);
            return ()=>{source.dependents.delete(s);refresh(source)}
        });
        s.release=()=>{for(const unlink of release)unlink()}
    }else if(!active&&s.release){
        s.release();s.release=null
    }
    if(!active&&s.orphan&&!s.borrowers?.size)s.clear?.()
}
function readSignal(signal){
    const s=signals.get(signal);
    if(!s)throw TypeError("Expected an AbortSignal from this window");
    if(!s.aborted&&s.sources){
        let first;
        for(const source of s.sources)if(source.aborted&&(!first||source.order<first.order))first=source;
        if(first)abort(s,first.reason)
    }
    return s
}
function abort(state,reason){
    if(state.aborted)return;
    const batch=[state,...[...(state.dependents??[])].sort((a,b)=>a.created-b.created)].filter(s=>!s.aborted);
    const cause=reason===undefined?Object.assign(Error("Aborted"),{name:"AbortError"}):reason;
    // Mark all reachable signals before invoking any user callback. any()
    // flattens source sets, so even deep dependency graphs take one pass.
    for(const s of batch){
        s.aborted=true;s.order=++abortOrder;s.reason=cause
    }
    for(const s of batch){
        refresh(s);
        s.sources=null;
        if(s.borrowers)for(const release of s.borrowers)release();
        for(const cancel of s.callbacks){
            try{cancel()}catch(e){report(e)}
        }
        s.callbacks.clear();
        if(s.events.size)dispatchLocal(s.signal,new __rvEventCore.interfaces.Event("abort"),true,()=>s.events);
        s.retire()
    }
}
function listenerOptions(args,remove=false,globalTarget=false){
    if(args.length<2)throw TypeError("Expected event type and callback");
    const type=`${args[0]}`,fn=args[1],options=args[2];
    if(fn!=null && typeof fn!=="function" && typeof fn!=="object")throw TypeError("Expected event callback");
    // Web IDL converts the inherited dictionary first, then own members
    // alphabetically. Getters can abort or remove a registration.
    const dict=options!=null && (typeof options==="object" || typeof options==="function");
    const capture=dict?!!options.capture:!!options;
    const once=!remove&&dict&&!!options.once;
    // DOM's default passive value applies only when the member is absent.
    // Read a dictionary getter exactly once, and never during removal.
    const explicit=!remove&&dict ? options.passive : undefined;
    const passive=explicit!==undefined ? !!explicit : !remove&&globalTarget&&defaultPassiveTypes.includes(type);
    const source=!remove&&dict?options.signal:undefined;
    const signal=source===undefined?undefined:readSignal(source);
    return {type,fn,capture,once,passive,signal};
}
// Invoke the callback itself, without consulting its user-defined .call.
function invokeListener(fn,target,event){
    if(typeof fn==="function")Reflect.apply(fn,target,[event]);
    else fn.handleEvent(event);
}
function findLocal(rows,fn,capture,type){
    if(rows && fn!=null)for(const row of rows)if((type===undefined||row.type===type)&&row.fn===fn&&row.capture===capture)return row;
}
// Take a fresh snapshot per phase. A once listener may replace the last
// registration for a type, so do not retain its Set across phases.
function localPhase(event,s,target,rows,capture){
    if(s.stopped||!rows)return;
    s.currentTarget=target;
    for(const row of [...rows]){
        if(s.immediate)break;
        if(row.type!==s.type||row.capture!==capture||!rows.has(row)||row.disposed?.())continue;
        if(row.once)row.detach();
        s.project?.(row.document);
        s.passive=row.passive;
        invoke(()=>invokeListener(row.fn??target.onabort,s.currentTarget,event));
        s.passive=false;
    }
}
// Rust supplies the complete phase plan for both kinds of target.
// Snapshot listeners at invocation time, never across the whole path.
function runDispatch(s,steps,visit,begin){
    try {
        begin?.();
        for(const [index,capture,phase] of steps){
            if(s.stopped)break;
            s.phase=phase;
            visit(index,capture);
        }
        return !s.canceled;
    } finally {
        finishDispatch(s);
    }
}
function dispatchLocal(target,event,trusted,rows,parent){
    const s=checkDispatch(event);
    if(parent&&!reachesWindow(s.type))parent=null;
    Object.assign(s,{target,path:parent?[target,parent]:[target],trusted});
    return runDispatch(s,localPropagation[parent?(s.bubbles?2:1):0],(index,capture)=>{
        const node=s.path[index];
        localPhase(event,s,node,rows(node,s.type),capture);
    });
}
