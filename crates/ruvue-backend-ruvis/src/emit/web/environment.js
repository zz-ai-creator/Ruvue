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
            for(const row of set)row.unlink?.();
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
            const row=listenerOptions(arguments);
            if(!live||row.signal?.aborted||row.fn==null)return;
            environmentRows.set(this,rows);
            environmentHandlers.add(cleanup);
            const visibility=this===defaultView&&row.type==="visibilitychange";
            if(visibility&&!rows.has(row.type))document.addEventListener(row.type,observeVisibility);
            if(!rows.has(row.type))rows.set(row.type,new Set());
            const set=rows.get(row.type);
            if(findLocal(set,row.fn,row.capture))return;
            row.target=this;
            row.detach=()=>{
                if(!set.delete(row))return;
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
            findLocal(rows.get(row.type),row.fn,row.capture)?.detach();
        }
    }
}
