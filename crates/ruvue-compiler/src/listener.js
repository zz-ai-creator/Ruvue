// Preserve the FormData identity across listener calls for one event.
// Only the current callback may write to the native submission.
function __rvListenerFormData(pairs) {
    const store = {active:false, refresh(entries){pairs=entries}};
    function update(op,key,value) {
        if (store.active) {
            pairs = JSON.parse(op==="delete" ? __rvFormControl(op,key) : __rvFormControl(op,key,value));
            return;
        }
        // Retained FormData remains mutable, independently of later events.
        if(op==="delete") pairs=pairs.filter(p=>p[0]!==key);
        else if(op==="append") pairs.push([key,value]);
        else {
            const first=pairs.findIndex(p=>p[0]===key);
            if(first<0) pairs.push([key,value]);
            else {
                pairs[first]=[key,value];
                pairs=pairs.filter((p,i)=>i===first || p[0]!==key);
            }
        }
    }
    store.data = __rvEventCore.brand({
        get(key){return pairs.find(p=>p[0]===String(key))?.[1] ?? null},
        getAll(key){return pairs.filter(p=>p[0]===String(key)).map(p=>p[1])},
        has(key){return pairs.some(p=>p[0]===String(key))},
        append(key,value){update("append",String(key),String(value))},
        set(key,value){update("set",String(key),String(value))},
        delete(key){update("delete",String(key))},
        *entries(){for(let i=0;i<pairs.length;i++) yield pairs[i].slice()},
        *keys(){for(const [key] of this) yield key},
        *values(){for(const [,value] of this) yield value},
        forEach(fn,self){for(const [key,value] of this) fn.call(self,value,key,this)},
        [Symbol.iterator](){return this.entries()}
    },"FormData");
    return store;
}
function __rvListenerClipboard(active) {
    return __rvEventCore.brand({
        get types(){return Object.freeze(active() && __rvClipboardControl() ? ["text/plain"] : [])},
        getData(name){return active() ? __rvClipboardControl(String(name)) : ""},
        setData(name,value){if(active()) __rvClipboardControl(String(name), String(value))}
    },"DataTransfer");
}
// A retained transfer cannot borrow the store of a later dispatch.
function __rvListenerTransfer(active) {
    return __rvEventCore.brand({
        get types(){return Object.freeze(active() ? JSON.parse(__rvDragControl("types")) : [])},
        getData(name){return active() ? __rvDragControl("getData", String(name)) : ""},
        setData(name,value){if(active()) __rvDragControl("setData", String(name), String(value))},
        clearData(name){if(active()) {
            if (name === undefined) __rvDragControl("clearData");
            else __rvDragControl("clearData", String(name));
        }},
        get effectAllowed(){return active() ? __rvDragControl("effectAllowed") : "uninitialized"},
        set effectAllowed(value){if(active()) __rvDragControl("effectAllowed", String(value))},
        get dropEffect(){return active() ? __rvDragControl("dropEffect") : "none"},
        set dropEffect(value){if(active()) __rvDragControl("dropEffect", String(value))}
    },"DataTransfer");
}
// The same object may be forwarded only while its native listener is active.
const __rvLiveEvents = new WeakMap();
function __rvCheckEvent(type, value, check) {
    if (!type.startsWith("event:")) return check(type, value);
    const actual = __rvLiveEvents.get(value);
    const expected = type.slice(6);
    if (actual && (actual === expected || expected === "Event" ||
        (expected === "MouseEvent" && ["PointerEvent", "WheelEvent", "DragEvent"].includes(actual)))) return;
    throw TypeError("Expected an active " + expected);
}

// A worker runs listeners serially. Retain at most the last identity, weakly
// where supported. Route objects live only as long as the script event.
let __rvLastIdentity, __rvLastEvent, __rvLastForm;
const __rvEventScopes = new WeakMap();
const __rvEventNodes = new WeakMap();
function __rvInvokeListener(method,id,fields,targetId,currentId,pathJSON,interfaceName,scopeDocument) {
    const identity = __rvEventControl("identity");
    const weak = typeof WeakRef === "function";
    if(identity!==__rvLastIdentity)__rvLastForm=undefined;
    let e = identity === __rvLastIdentity ? (weak ? __rvLastEvent.deref() : __rvLastEvent) : undefined;
    const {type,eventPhase} = fields;
    const name=type==="input" ? (Object.hasOwn(fields,"inputType")?"InputEvent":"Event") : interfaceName;
    if (!e) {
        e = __rvEventCore.platform(name);
        __rvLastIdentity = identity;
        __rvLastEvent = weak ? new WeakRef(e) : e;
    }
    const owner=method.__rvDocument?.(id) ?? scopeDocument;
    const scope=owner ? __rvEventScopes.get(owner) : __rvEventScopes.root;
    let path = scope?.paths.get(e);
    let index;
    if(pathJSON !== null){
        if(path){
            // Rust emits [index,ids,keys,...]. Only the decimal index changes
            // the projection of a frozen route in the same document scope.
            index=Number(pathJSON.slice(1,pathJSON.indexOf(",")));
        }else{
            const [at,ids,keys,connected=true] = JSON.parse(pathJSON);
            index=at;
            path = ids.map((id,i)=>scope?.reference(keys[i]) ?? {id});
            if(connected && scope){path.push(scope.document);if(scope.reachesWindow(type))path.push(scope.defaultView);}
            scope?.paths.set(e,path);
        }
    }
    // Native edits can precede reconciliation. Expose the projected values
    // only for this call and restore the outer view after nested dispatch.
    const restore=[];
    function expose(node, values, id){
        const props={...values,id};
        if(!node || Object.getPrototypeOf(node)===Object.prototype)
            return Object.assign(node || {},props);
        restore.push([node,__rvEventNodes.get(node)]);
        __rvEventNodes.set(node,props);
        return node;
    }
    const state=__rvEventCore.eventState(e);
    const target=expose(path?.[0] ?? state.target,fields.target,targetId);
    const currentTarget=eventPhase===2?target:expose(path?.[index],fields.currentTarget,currentId);
    let active = true;
    if(name==="TouchEvent"){
        // Keep the same immutable lists and target objects through all phases.
        const contacts=state.contacts??=__rvEventCore.touchFields(fields.__contacts,key=>
            scope?.reference(key) ?? (key===JSON.parse(pathJSON)?.[2]?.[0]?target:null));
        delete fields.__contacts;
        Object.assign(fields,contacts);
    }
    if(type==="formdata"){
        // A listener may retain only formData. The weak event wrapper can
        // already have been collected when the next listener starts.
        const store=state.formStore=(weak ? __rvLastForm?.deref() : __rvLastForm)
            ?? __rvListenerFormData(fields.formData);
        __rvLastForm=weak ? new WeakRef(store) : store;
        store.refresh(fields.formData);
        fields.formData=store.data;
    }
    if(type==="copy"||type==="cut"||type==="paste")fields.clipboardData=__rvListenerClipboard(()=>active);
    if(fields.dataTransfer===true)fields.dataTransfer=__rvListenerTransfer(()=>active);
    // The event interface belongs to its dispatch identity. Later listeners
    // may see a frozen wrapper or a user-provided prototype. Only update
    // the private field values then, without probing the wrapper again.
    if(!state.fields){
        const proto=Object.getPrototypeOf(e);
        for(const key of Object.keys(fields)){
            if(key==="isTrusted" || key in proto)continue;
            Object.defineProperty(e,key,{enumerable:true,get(){return state.fields[key]}});
        }
    }
    Object.assign(state,{fields,type,target,currentTarget,phase:eventPhase,path,
        bubbles:fields.bubbles,cancelable:fields.cancelable,composed:fields.composed,
        timeStamp:fields.timeStamp,trusted:fields.isTrusted,canceled:fields.defaultPrevented,
        control:key=>__rvEventControl(key)});
    if(state.formStore)state.formStore.active=true;
    __rvLiveEvents.set(e,name);
    try{return method.__rvRow ? method.__rvRow(id,e) : method(e)}
    finally{
        if(state.formStore)state.formStore.active=false;
        __rvLiveEvents.delete(e);active=false;state.currentTarget=state.path=state.control=null;state.phase=0;
        for(const [node,old] of restore.reverse()){
            if(old)__rvEventNodes.set(node,old);
            else __rvEventNodes.delete(node);
        }
    }
}
