const environmentHandlers=new Set();
function environmentEvents(types,read,details=()=>({}),sources=WINDOW){
    const rows=new Map();
    let previous;
    function cleanup(){
        for(const set of rows.values())for(const row of set.values())row.unlink?.();
        rows.clear();
        environmentHandlers.delete(cleanup);
        deliveries.delete(deliverEnvironment)
    }
    function deliverEnvironment(){
        const next=read();
        if(!live||!next)return;
        const before=previous;previous=next;
        if(!before)return;
        const batch=Array.from(rows,([type,set])=>[type,set,[...set]]);
        for(const [type,set,handlers] of batch){
            if(next[type]===before[type]||next[type]==null||before[type]==null)continue;
            if((type==="focus"||type==="blur")&&!next[type])continue;
            for(const [fn,row] of handlers){
                if(!live||rows.get(type)!==set||set.get(fn)!==row)continue;
                const {target}=row;
                if(row.once)target.removeEventListener(type,fn);
                invoke(()=>fn.call(target,Object.freeze({type,target,currentTarget:target,...details(next)})))
            }
        }

    }
    return {
        addEventListener(type,fn,options){
            const signal=cancellation(options),once=!!options?.once;
            if(signal?.aborted)return false;
            if(!live||!types.includes(type)||typeof fn!=="function")return false;
            if(!rows.size){previous=read();environmentHandlers.add(cleanup);deliveries.set(deliverEnvironment,sources);}
            if(!rows.has(type))rows.set(type,new Map());
            if(!rows.get(type).has(fn))rows.get(type).set(fn,{target:this,once,unlink:bindAbort(signal,()=>this.removeEventListener(type,fn))});
            return true
        },
        removeEventListener(type,fn){
            const set=rows.get(type);
            if(!set?.has(fn))return false;
            set.get(fn).unlink?.();
            set.delete(fn);
            if(!set.size)rows.delete(type);
            if(!rows.size)cleanup();
            return true
        }
    }
}
