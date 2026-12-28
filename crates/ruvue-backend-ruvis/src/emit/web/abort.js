const signalOwners=new Set();
// Finished signals still support dispatchEvent. Keep listeners only while
// their signal is reachable, and drop the scope's table on unmount.
let signalRegistrations=new WeakMap();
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
// A parent can retain a target passed through CustomEvent.detail. Retire
// the scope's listeners without invalidating the receiver's identity.
let localTargets=new WeakMap();
function localRows(target){
    if(!localTargets.has(target))localTargets.set(target,new Set());
    return localTargets.get(target);
}
function registerLocal(rows,row,signal){
    if((signal&&!live)||row.fn==null||row.signal?.aborted||findLocal(rows,row.fn,row.capture,row.type))return;
    // A retained standalone target can acquire new listeners after its
    // original scope ends. In-flight snapshots from that scope still expire.
    const scoped=live;
    row.disposed=()=>scoped&&!live;
    row.detach=()=>{
        if(!rows.delete(row))return;
        row.unlink?.();
        if(signal)track(signal);
        else environmentHandlers.delete(row.detach);
    };
    row.unlink=bindAbort(row.signal,row.detach);
    rows.add(row);
    if(signal)track(signal);
    else if(scoped&&row.signal)environmentHandlers.add(row.detach);
}
class EventTarget {
    static [Symbol.hasInstance](value){
        return this===EventTarget ? __rvEventCore.isEventTarget(value)
            : Function.prototype[Symbol.hasInstance].call(this,value);
    }
    constructor(){
        targetMethods.set(this,localMethods);
        __rvEventCore.brand(this,"EventTarget");
    }
    addEventListener(type,fn){return targetCall(this,"addEventListener",arguments)}
    removeEventListener(type,fn){return targetCall(this,"removeEventListener",arguments)}
    dispatchEvent(event){return targetCall(this,"dispatchEvent",arguments)}
}
const localMethods={
    addEventListener(type,fn){
        registerLocal(localRows(this),listenerOptions(arguments));
    },
    removeEventListener(type,fn){
        const rows=localRows(this),row=listenerOptions(arguments,true);
        findLocal(rows,row.fn,row.capture,row.type)?.detach();
    },
    dispatchEvent(event){
        const rows=localRows(this);
        return dispatchLocal(this,event,false,()=>rows);
    }
};
class AbortSignal {
    static [Symbol.hasInstance](value){return signals.has(value)}
    constructor(key){
        if(key!==signals)throw TypeError("Use AbortController");
        __rvEventCore.brand(this,"EventTarget");
        targetMethods.set(this,signalMethods);
        signalRegistrations.set(this,new Set());
        const s={signal:this,created:++signalOrder,aborted:false,callbacks:new Set(),
            get events(){return signalRegistrations.get(this.signal)??new Set()},
            get abortListeners(){
                for(const row of this.events)if(row.type==="abort")return true;
                return false;
            }
        };
        s.retire=()=>track(s);
        signals.set(this,s)
    }
    get aborted(){return readSignal(this).aborted}
    get reason(){return readSignal(this).reason}
    throwIfAborted(){if(this.aborted)throw this.reason}
    get onabort(){
        return findHandler(readSignal(this))?.handler??null;
    }
    set onabort(fn){
        const s=readSignal(this);
        if(!live)return;
        const row=findHandler(s);
        if(typeof fn!=="function")s.events.delete(row);
        else if(row)row.handler=fn;
        else s.events.add({type:"abort",fn:null,handler:fn,capture:false,passive:false,disposed:()=>!live});
        track(s)
    }
    dispatchEvent(event){
        const s=readSignal(this);
        return dispatchLocal(this,event,false,()=>s.events);
    }
    addEventListener(type,fn){
        const s=readSignal(this),row=listenerOptions(arguments);
        registerLocal(s.events,row,s);
    }
    removeEventListener(type,fn){
        const s=readSignal(this),row=listenerOptions(arguments,true);
        findLocal(s.events,row.fn,row.capture,row.type)?.detach();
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
// Resolve the controller in the worker identity domain. A public signal
// property can be shadowed and must never decide which listeners to retire.
function controllerSignal(value){
    const signal=controllerSignals.get(value);
    if(!signal)throw TypeError("Expected an AbortController");
    return signal
}
class AbortController{
    constructor(){controllerSignals.set(this,new AbortSignal(signals))}
    get signal(){return controllerSignal(this)}
    abort(reason){abort(readSignal(controllerSignal(this)),reason)}
}
Object.defineProperty(AbortController.prototype,"signal",{enumerable:true});
function findHandler(s){
    for(const row of s.events)if(row.fn===null)return row;
}
function track(s){
    if(live&&(s.clear||(!s.aborted&&s.abortListeners)||[...s.events].some(row=>row.unlink)))signalOwners.add(s);
    else signalOwners.delete(s);
    refresh(s)
}

const signalMethods=methodsOf(AbortSignal.prototype);
