const signals=new WeakMap();
let abortOrder=0,signalOrder=0;
// Only a signal with consumers needs subscriptions. A passive any() keeps
// its sources, never the reverse. Source ordering preserves the first reason.
function refresh(s){
    if(!s)return;
    if(s.orphan&&s.events.size){
        const events=[...s.events.values()];
        s.events.clear();s.onabort=null;
        for(const row of events)row.unlink?.()
    }
    const active=!s.aborted&&(s.events.size||s.callbacks.size||s.dependents?.size);
    if(active&&!s.release&&s.sources){
        const release=s.sources.map(source=>{
            (source.dependents??=new Set()).add(s);
            return ()=>{source.dependents.delete(s);refresh(source)}
        });
        s.release=()=>{for(const unlink of release)unlink()}
    }else if(!active&&s.release){
        s.release();s.release=null
    }
    if(!active&&s.orphan)s.clear?.()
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
        for(const cancel of s.callbacks){
            try{cancel()}catch(e){report(e)}
        }
        s.callbacks.clear();
        const target=s.signal,event=Object.freeze({type:"abort",target,currentTarget:target});
        for(const [fn,row] of [...s.events])if(s.events.get(fn)===row){
            row.unlink?.();
            invoke(()=>(fn??s.onabort).call(target,event))
        }
        s.events.clear();
        s.retire?.()
    }
}
function cancellation(options){
    const signal=options?.signal;
    return signal==null?undefined:readSignal(signal)
}
function bindAbort(state,cancel){
    if(!state)return;
    state.callbacks.add(cancel);
    refresh(state);
    return ()=>{state.callbacks.delete(cancel);refresh(state)}
}
