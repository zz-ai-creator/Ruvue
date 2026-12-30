// One identity domain per worker. Keep arbitrary detail values in this VM.
const __rvEventCore=(()=>{
// Checked at compile time against ruvue_web::events::Control.
const effects="001022226666";
function control(s,index,key){
    if(s.control){
        const result=s.control(key);
        if(index===0)s.canceled=result;
        return;
    }
    const mask=effects[index*4+(s.cancelable?2:0)+(s.passive?1:0)];
    if(mask&1)s.canceled=true;
    if(mask&2)s.stopped=true;
    if(mask&4)s.immediate=true;
}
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
// Web IDL checks the original interface, even after setPrototypeOf.
// Record inheritance once while creating the constructors, before user code.
const parents=new Map();
function receiver(event,required){
    const state=eventState(event);
    let actual=state.interfaceName;
    while(actual!==required){
        actual=parents.get(actual);
        if(!actual)throw TypeError("Expected "+required);
    }
    return state;
}
function isTrusted(){return !!eventState(this).trusted}
function trust(event){
    Object.defineProperty(event,"isTrusted",{get:isTrusted,enumerable:true});
}
function platform(name){
    const Ctor=Object.hasOwn(interfaces,name)?interfaces[name]:Event;
    const event=Object.create(Ctor.prototype);
    eventStates.set(event,{interfaceName:name});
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
            interfaceName:"Event", type:eventType, bubbles:!!init?.bubbles, cancelable:!!init?.cancelable,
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
    get srcElement(){return eventState(this).target}
    get currentTarget(){return eventState(this).currentTarget}
    get returnValue(){return !eventState(this).canceled}
    set returnValue(value){
        const s=eventState(this);
        if(!value)control(s,0,"preventDefault");
    }
    initEvent(type,bubbles=false,cancelable=false){
        const s=eventState(this);
        if(!arguments.length)throw TypeError("Missing event type");
        const name=`${type}`;
        if(s.path||s.control)return;
        Object.assign(s,{type:name,bubbles:!!bubbles,cancelable:!!cancelable,
            target:null,trusted:false,canceled:false,stopped:false,immediate:false});
    }
    get eventPhase(){return eventState(this).phase}
    get timeStamp(){return eventState(this).timeStamp}
    get defaultPrevented(){return eventState(this).canceled}
    composedPath(){return eventState(this).path?.slice()??[]}
    preventDefault(){
        control(eventState(this),0,"preventDefault");
    }
    stopPropagation(){
        control(eventState(this),1,"stopPropagation");
    }
    stopImmediatePropagation(){
        control(eventState(this),2,"stopImmediatePropagation");
    }
}
for(const [name,value] of Object.entries({NONE:0,CAPTURING_PHASE:1,AT_TARGET:2,BUBBLING_PHASE:3})){
    for(const object of [Event, Event.prototype]) Object.defineProperty(object,name,{value,enumerable:true});
}
class CustomEvent extends Event {
    constructor(type, init={}) {
        if (!arguments.length) throw TypeError("Missing event type");
        super(type,init);
        eventState(this).interfaceName="CustomEvent";
        eventState(this).detail=init?.detail??null;
    }
    get detail(){return receiver(this,"CustomEvent").detail}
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
        case "touches":case "targetTouches":case "changedTouches":return touchList(value);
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
    parents.set(name,Base.name);
    const keys=Object.keys(defaults).sort();
    if(withModifiers){
        keys.unshift(...Object.keys(modifiers).sort());
        defaults={...modifiers,...defaults};
    }
    const Ctor=class extends Base {
        constructor(type,init={}){
            if(!arguments.length)throw TypeError("Missing event type");
            super(type,init);
            const state=eventState(this);
            state.interfaceName=name;
            const values=state.fields??={};
            for(const key of keys){
                const value=init?.[key],fallback=defaults[key];
                values[key]=value===undefined?fallback:convert(key,value,fallback);
            }
        }
    };
    Object.defineProperty(Ctor,"name",{value:name});
    for(const [key,fallback] of Object.entries(defaults)){
        Object.defineProperty(Ctor.prototype,key,{enumerable:true,configurable:true,
            get(){const fields=receiver(this,name).fields;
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
class Touch {
    constructor(init){
        if(init?.identifier===undefined || init.target==null)throw TypeError("Expected identifier and target");
        this.identifier=init.identifier|0;
        this.target=reference(init.target,"EventTarget");
        for(const key of ["clientX","clientY","pageX","pageY","screenX","screenY","radiusX","radiusY","rotationAngle","force"]){
            this[key]=finite(init[key]===undefined ? 0 : init[key]);
        }
        brand(this,"Touch");
        Object.freeze(this);
    }
}
class TouchList {
    constructor(){throw TypeError("Illegal constructor")}
    item(index){
        if(!arguments.length)throw TypeError("Missing index");
        return this[index>>>0]??null;
    }
    [Symbol.iterator](){return Array.prototype.values.call(this)}
}
for (const ctor of [Touch, TouchList]) {
    Object.defineProperty(ctor.prototype, Symbol.toStringTag, {value:ctor.name, configurable:true});
}
function touchList(items){
    const list=Object.create(TouchList.prototype);
    let i=0;
    for(const t of items){
        if(brands.get(t)!=="Touch")throw TypeError("Expected Touch");
        list[i++]=t;
    }
    Object.defineProperty(list,"length",{value:i});
    return Object.freeze(list);
}
function touchFields(json,resolve){
    const data=JSON.parse(json), contacts=new Map();
    for(const name of ["touches","targetTouches","changedTouches"]){
        data[name]=touchList(data[name].map(sample=>{
            if(!contacts.has(sample.identifier)){
                const target=resolve(sample.target);
                const t=Object.assign(Object.create(Touch.prototype),{
                    radiusX:0,radiusY:0,rotationAngle:0
                },sample,{target});
                contacts.set(sample.identifier,Object.freeze(brand(t,"Touch")));
            }
            return contacts.get(sample.identifier);
        }));
    }
    return data;
}
interfaces.Touch=Touch;
interfaces.TouchList=TouchList;
const emptyTouches=touchList([]);
define("TouchEvent",UI,{touches:emptyTouches,targetTouches:emptyTouches,changedTouches:emptyTouches},true);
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
        eventState(this).interfaceName="FormDataEvent";
        eventState(this).fields={formData:reference(formData,"FormData")};
    }
    get formData(){return receiver(this,"FormDataEvent").fields.formData}
}
interfaces.FormDataEvent=FormDataEvent;
return {Event,CustomEvent,eventState,platform,brand,isEventTarget,touchFields,interfaces:Object.freeze(interfaces)};
})();
