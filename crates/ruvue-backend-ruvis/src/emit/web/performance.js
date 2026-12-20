const timing=(key,a,b,c)=>live?call("performance",JSON.stringify([key,a,b,c])):null;
class PerformanceObserver{
    static get supportedEntryTypes(){return Object.freeze(["mark","measure"])}
    constructor(fn){
        if(typeof fn!=="function")throw TypeError("Expected observer callback");
        const state={};
        observation.set(this,state);
        state.take=()=>state.id?timing("takeRecords",state.id)??[]:[];
        state.disconnect=()=>{
            deliveries.delete(state.deliver);
            observers.delete(this);
            if(state.id)timing("disconnect",state.id);
            state.id=undefined
        };
        state.deliver=()=>{
            const entries=state.take();
            if(entries.length)return fn.call(this,{
                getEntries:()=>entries.slice(),
                getEntriesByName:(name,type)=>entries.filter(e=>e.name===name&&(type===undefined||e.entryType===type)),
                getEntriesByType:type=>entries.filter(e=>e.entryType===type)
            },this)
        }
    }
    observe(options){
        const types=options?.entryTypes;
        if(!Array.isArray(types)||!types.length||types.some(t=>t!=="mark"&&t!=="measure")||Object.keys(options).length!==1)throw TypeError("Expected mark or measure entryTypes");
        const state=observation.get(this);
        const id=timing("observe",new Set(types).size===2?"both":types[0],state.id);
        if(!id)throw Error("Performance observation unavailable");
        state.id=String(id);
        observers.set(this,state.disconnect);
        deliveries.set(state.deliver,PERFORMANCE)
    }
    takeRecords(){return observation.get(this).take()}
    disconnect(){observation.get(this).disconnect()}
}
const performance=Object.freeze({
    now:()=>call("now"),
    get timeOrigin(){return timing("timeOrigin")},
    mark(name,options={}){
        if(Object.keys(options).some(k=>k!=="detail"))throw TypeError("Only mark detail is supported");
        const detail=JSON.stringify(options.detail??null);
        if(detail===undefined)throw TypeError("Expected JSON detail");
        let bytes=0;
        for(const ch of detail){
            const n=ch.codePointAt(0);
            bytes+=n<128?1:n<2048?2:n<65536?3:4;
            if(bytes>MAX_DETAIL)return null
        }
        return timing("mark",name,detail)
    },
    measure:(name,start,end)=>timing("measure",name,start,end),
    getEntries:()=>timing("getEntries")??[],
    getEntriesByType:type=>timing("getEntriesByType",type)??[],
    getEntriesByName:(name,type)=>timing("getEntriesByName",name,type)??[],
    clearMarks(name){timing("clearMarks",name)},
    clearMeasures(name){timing("clearMeasures",name)}
});
