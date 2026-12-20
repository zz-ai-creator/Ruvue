const signalOwners=new Set();
// A passive composite must not be kept alive by its source. Retain just
// one deadline per borrowed timeout per scope until expiry or disposal.
const borrowed=new Map();
function borrowDeadline(s){
    if(!live||!s.clear||s.owner===signalOwners)return;
    if(borrowed.has(s))return borrowed.get(s);
    let mirror;
    if(s.clock!==tasks){
        // Mixed instances have separate native task routes. Subscribe while
        // both are live so disposal cannot restart the original delay.
        mirror=++serial;
        const ms=Math.min(s.ms,Math.max(1,Math.ceil(s.deadline-call("now"))));
        tasks.set(mirror,{ms,repeat:false,clear:()=>{},fn:s.expire});
        cachedTimers=cachedSnapshot=undefined
    }
    const release=()=>{
        if(mirror!==undefined){tasks.delete(mirror);cachedTimers=cachedSnapshot=undefined}
        borrowed.delete(s);s.borrowers.delete(release);
        if(!s.aborted)refresh(s)
    };
    (s.borrowers??=new Set()).add(release);
    const lease={release,passive:false,listeners:0};
    borrowed.set(s,lease);
    return lease
}
function bindAbort(state,cancel){
    if(!state)return;
    const leases=(state.sources??[state]).map(borrowDeadline).filter(Boolean);
    for(const lease of leases)lease.listeners++;
    state.callbacks.add(cancel);
    refresh(state);
    return ()=>{
        if(!state.callbacks.delete(cancel))return;
        for(const lease of leases)if(!--lease.listeners&&!lease.passive)lease.release();
        refresh(state)
    }
}
class AbortSignal {
    static [Symbol.hasInstance](value){return signals.has(value)}
    constructor(key){
        if(key!==signals)throw TypeError("Use AbortController");
        const s={signal:this,created:++signalOrder,aborted:false,callbacks:new Set(),events:new Map(),onabort:null};
        s.retire=()=>signalOwners.delete(s);
        signals.set(this,s)
    }
    get aborted(){return readSignal(this).aborted}
    get reason(){return readSignal(this).reason}
    throwIfAborted(){if(this.aborted)throw this.reason}
    get onabort(){return readSignal(this).onabort}
    set onabort(fn){
        const s=readSignal(this);
        s.onabort=typeof fn==="function"?fn:null;
        if(!s.onabort)s.events.delete(null);
        else if(live&&!s.aborted&&!s.events.has(null))s.events.set(null,{});
        track(s)
    }
    addEventListener(type,fn,options){
        const s=readSignal(this),source=cancellation(options);
        if(!live||type!=="abort"||typeof fn!=="function"||s.aborted||source?.aborted||s.events.has(fn))return false;
        s.events.set(fn,{unlink:bindAbort(source,()=>this.removeEventListener(type,fn))});
        track(s);
        return true
    }
    removeEventListener(type,fn){
        const s=readSignal(this);
        if(type!=="abort"||typeof fn!=="function"||!s.events.has(fn))return false;
        s.events.get(fn).unlink?.();
        s.events.delete(fn);
        track(s);
        return true
    }
    static abort(reason){const c=new AbortController();c.abort(reason);return c.signal}
    static timeout(ms){
        if(!live||!Number.isInteger(ms)||ms<0||ms>2147483647)throw RangeError("Invalid timeout");
        const signal=new AbortSignal(signals),s=readSignal(signal),id=++serial;
        s.ms=Math.max(1,ms);s.clock=tasks;s.owner=signalOwners;
        if(observe)s.deadline=call("now")+s.ms;
        s.clear=()=>{tasks.delete(id);s.clear=null;cachedTimers=cachedSnapshot=undefined};
        s.expire=()=>{
            s.clear?.();
            abort(s,Object.assign(Error("Timed out"),{name:"TimeoutError"}))
        };
        signalOwners.add(s);
        tasks.set(id,{ms:s.ms,repeat:false,clear:s.clear,fn:s.expire});
        cachedTimers=cachedSnapshot=undefined;
        return signal
    }
    static any(inputs){
        const states=[...inputs].map(readSignal);
        const first=states.find(s=>s.aborted);
        if(first)return AbortSignal.abort(first.reason);
        const signal=new AbortSignal(signals);
        const sources=[...new Set(states.flatMap(s=>s.sources??[s]))];
        for(const source of sources){
            const lease=borrowDeadline(source);
            if(lease)lease.passive=true
        }
        readSignal(signal).sources=sources;
        return signal
    }
}
class AbortController{
    constructor(){Object.defineProperty(this,"signal",{value:new AbortSignal(signals)})}
    abort(reason){abort(readSignal(this.signal),reason)}
}
function track(s){
    if(s.events.size||s.clear)signalOwners.add(s);
    else signalOwners.delete(s);
    refresh(s)
}
