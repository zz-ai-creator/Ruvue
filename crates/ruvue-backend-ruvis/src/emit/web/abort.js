const signalOwners=new Set();
class AbortSignal {
    static [Symbol.hasInstance](value){return signals.has(value)}
    constructor(key){
        if(key!==signals)throw TypeError("Use AbortController");
        const s={signal:this,aborted:false,callbacks:new Set(),events:new Map(),onabort:null};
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
        s.clear=()=>{tasks.delete(id);signalOwners.delete(s);cachedTimers=cachedSnapshot=undefined};
        signalOwners.add(s);
        tasks.set(id,{ms:Math.max(1,ms),repeat:false,clear:s.clear,fn:()=>abort(s,Object.assign(Error("Timed out"),{name:"TimeoutError"}))});
        cachedTimers=cachedSnapshot=undefined;
        return signal
    }
    static any(inputs){
        if(typeof inputs?.[Symbol.iterator]!=="function")throw TypeError("Expected iterable");
        const states=Array.from(inputs,readSignal);
        const first=states.find(s=>s.aborted);
        if(first)return AbortSignal.abort(first.reason);
        const signal=new AbortSignal(signals);
        readSignal(signal).sources=[...new Set(states.flatMap(s=>s.sources??[s]))];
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
