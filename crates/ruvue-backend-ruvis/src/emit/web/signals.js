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
function listenerOptions(args,remove=false){
    if(args.length<2)throw TypeError("Expected event type and callback");
    const type=`${args[0]}`,fn=args[1],options=args[2];
    if(fn!=null && typeof fn!=="function" && typeof fn!=="object")throw TypeError("Expected event callback");
    // Web IDL converts the inherited dictionary first, then own members
    // alphabetically. Getters can abort or remove a registration.
    const dict=options!=null && (typeof options==="object" || typeof options==="function");
    const capture=dict?!!options.capture:!!options;
    const once=!remove&&dict&&!!options.once;
    const passive=!remove&&dict&&!!options.passive;
    const source=!remove&&dict?options.signal:undefined;
    const signal=source===undefined?undefined:readSignal(source);
    return {type,fn,capture,once,passive,signal};
}
function findLocal(rows,fn,capture,type){
    if(rows && fn!=null)for(const row of rows)if((type===undefined||row.type===type)&&row.fn===fn&&row.capture===capture)return row;
}
// Take a fresh snapshot per phase. A once listener may replace the last
// registration for a type, so do not retain its Set across phases.
function localPhase(event,s,target,rows,capture,phase){
    if(s.stopped||!rows)return;
    s.currentTarget=target;
    s.phase=phase;
    for(const row of [...rows]){
        if(s.immediate)break;
        if(row.type!==s.type||row.capture!==capture||!rows.has(row)||row.disposed?.())continue;
        if(row.once)row.detach();
        s.passive=row.passive;
        invoke(()=>{
            const fn=row.fn??target.onabort;
            if(typeof fn==="function")fn.call(target,event);
            else fn.handleEvent(event);
        });
        s.passive=false;
    }
}
function dispatchLocal(target,event,trusted,rows,parent){
    const s=checkDispatch(event);
    if(s.type==="load")parent=null;
    Object.assign(s,{target,path:parent?[target,parent]:[target],trusted});
    try {
        if(parent)localPhase(event,s,parent,rows(parent,s.type),true,1);
        localPhase(event,s,target,rows(target,s.type),true,2);
        localPhase(event,s,target,rows(target,s.type),false,2);
        if(parent&&s.bubbles)localPhase(event,s,parent,rows(parent,s.type),false,3);
        return !s.canceled;
    } finally {
        finishDispatch(s);
    }
}
