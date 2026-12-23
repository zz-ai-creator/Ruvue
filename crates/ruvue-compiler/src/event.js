// One identity domain per worker. Keep arbitrary detail values in this VM.
const __rvEventCore=(()=>{
const eventStates = new WeakMap();
// Only objects created by this worker can stand in for host interfaces.
// Weak keys must not extend element or dispatch-scoped store lifetimes.
const brands=new WeakMap();
function brand(value,name){
    brands.set(value,name);
    return value;
}
function isEventTarget(value){
    const kind=brands.get(value);
    return kind==="EventTarget" || kind==="Element" || kind==="Window";
}
function reference(value,name){
    if(value===null)return null;
    const actual=brands.get(value);
    if(actual===name || (name==="EventTarget" && isEventTarget(value)))return value;
    throw TypeError("Expected "+name);
}
function eventState(event) {
    const state=eventStates.get(event);
    if (!state) throw TypeError("Expected Event");
    return state;
}
function trust(event){
    Object.defineProperty(event,"isTrusted",{get(){return !!eventState(this).trusted},enumerable:true});
}
function platform(name){
    const Ctor=Object.hasOwn(interfaces,name)?interfaces[name]:Event;
    const event=Object.create(Ctor.prototype);
    eventStates.set(event,{});
    trust(event);
    return event;
}
class Event {
    constructor(type, init={}) {
        if (!arguments.length) throw TypeError("Missing event type");
        const eventType=`${type}`;
        if(init!=null && typeof init!=="object" && typeof init!=="function")
            throw TypeError("Expected event init dictionary");
        eventStates.set(this,{
            type:eventType, bubbles:!!init?.bubbles, cancelable:!!init?.cancelable,
            composed:!!init?.composed, timeStamp:JSON.parse(__rvHost("now")), target:null,
            currentTarget:null, phase:0, path:null, canceled:false,
            stopped:false, immediate:false, passive:false
        });
        trust(this);
    }
    get type(){return eventState(this).type}
    get bubbles(){return eventState(this).bubbles}
    get cancelable(){return eventState(this).cancelable}
    get composed(){return eventState(this).composed}
    get target(){return eventState(this).target}
    get currentTarget(){return eventState(this).currentTarget}
    get eventPhase(){return eventState(this).phase}
    get timeStamp(){return eventState(this).timeStamp}
    get defaultPrevented(){return eventState(this).canceled}
    composedPath(){return eventState(this).path?.slice()??[]}
    preventDefault(){
        const s=eventState(this);
        if(s.control)s.canceled=s.control("preventDefault");
        else if(s.cancelable && !s.passive)s.canceled=true;
    }
    stopPropagation(){
        const s=eventState(this);
        if(s.control)s.control("stopPropagation");
        else s.stopped=true;
    }
    stopImmediatePropagation(){
        const s=eventState(this);
        if(s.control)s.control("stopImmediatePropagation");
        else s.immediate=s.stopped=true;
    }
}
for(const [name,value] of Object.entries({NONE:0,CAPTURING_PHASE:1,AT_TARGET:2,BUBBLING_PHASE:3})){
    for(const object of [Event, Event.prototype]) Object.defineProperty(object,name,{value,enumerable:true});
}
class CustomEvent extends Event {
    constructor(type, init={}) {
        if (!arguments.length) throw TypeError("Missing event type");
        super(type,init);
        eventState(this).detail=init?.detail??null;
    }
    get detail(){return eventState(this).detail}
}
// Constructors and native dispatch use the same prototype chain in this worker.
// Keep projected fields in weak state so changing the current listener does
// not replace the event or leave own writable properties on it.
const interfaces={Event,CustomEvent};
function finite(value){
    const n=+value;
    if(!Number.isFinite(n))throw TypeError("Expected a finite event coordinate or duration");
    return n;
}
function convert(key,value,fallback){
    switch(key){
        case "relatedTarget":return reference(value,"EventTarget");
        case "submitter":case "source":return reference(value,"Element");
        case "view":return reference(value,"Window");
        case "dataTransfer":case "clipboardData":return reference(value,"DataTransfer");
        case "button":return (value<<16)>>16;
        case "buttons":return value&65535;
        case "detail":case "pointerId":case "movementX":case "movementY":return value|0;
        case "location":case "deltaMode":return value>>>0;
        case "pressure":return finite(Math.fround(value));
        case "data":if(fallback===null && value===null)return null;
            return `${value}`;
    }
    switch(typeof fallback){
        case "boolean":return Boolean(value);
        case "number":return finite(value);
        case "string":return `${value}`;
        default:return value;
    }
}
// Web IDL processes each base dictionary first, then its own members in
// lexicographical order. Mouse and keyboard share the modifier dictionary.
function define(name,Base,defaults,withModifiers=false){
    const keys=Object.keys(defaults).sort();
    if(withModifiers){
        keys.unshift(...Object.keys(modifiers).sort());
        defaults={...modifiers,...defaults};
    }
    const Ctor=class extends Base {
        constructor(type,init={}){
            if(!arguments.length)throw TypeError("Missing event type");
            super(type,init);
            const values=eventState(this).fields??={};
            for(const key of keys){
                const value=init?.[key],fallback=defaults[key];
                values[key]=value===undefined?fallback:convert(key,value,fallback);
            }
        }
    };
    Object.defineProperty(Ctor,"name",{value:name});
    for(const [key,fallback] of Object.entries(defaults)){
        Object.defineProperty(Ctor.prototype,key,{enumerable:true,configurable:true,
            get(){const fields=eventState(this).fields;
                return fields && Object.hasOwn(fields,key)?fields[key]:fallback}});
    }
    interfaces[name]=Ctor;
    return Ctor;
}
const modifiers={ctrlKey:false,shiftKey:false,altKey:false,metaKey:false};
const UI=define("UIEvent",Event,{view:null,detail:0});
const Mouse=define("MouseEvent",UI,{clientX:0,clientY:0,screenX:0,screenY:0,
    button:0,buttons:0,relatedTarget:null,movementX:0,movementY:0},true);
define("PointerEvent",Mouse,{pointerId:0,width:1,height:1,pressure:0,pointerType:"",isPrimary:false});
define("WheelEvent",Mouse,{deltaX:0,deltaY:0,deltaZ:0,deltaMode:0});
define("DragEvent",Mouse,{dataTransfer:null});
define("KeyboardEvent",UI,{key:"",code:"",location:0,repeat:false,isComposing:false},true);
define("InputEvent",UI,{data:null,inputType:"",isComposing:false,dataTransfer:null});
define("MediaQueryListEvent",Event,{matches:false,media:""});
define("FocusEvent",UI,{relatedTarget:null});
define("CompositionEvent",UI,{data:""});
define("ClipboardEvent",Event,{clipboardData:null});
define("SubmitEvent",Event,{submitter:null});
define("ToggleEvent",Event,{oldState:"",newState:"",source:null});
define("TransitionEvent",Event,{propertyName:"",elapsedTime:0,pseudoElement:""});
define("AnimationEvent",Event,{animationName:"",elapsedTime:0,pseudoElement:""});
class FormDataEvent extends Event {
    constructor(type,init){
        super(type,init);
        const formData=init?.formData;
        if(formData==null)throw TypeError("Missing formData");
        eventState(this).fields={formData:reference(formData,"FormData")};
    }
    get formData(){return eventState(this).fields.formData}
}
interfaces.FormDataEvent=FormDataEvent;
return {Event,CustomEvent,eventState,platform,brand,isEventTarget,interfaces:Object.freeze(interfaces)};
})();
