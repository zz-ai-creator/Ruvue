class Observer {
    constructor(kind,fn){
        if(typeof fn!=="function")throw TypeError("Expected observer callback");
        const targets=new Map();
        const remove=target=>{
            if(!nodes.has(target))return;
            const id=targets.get(tokenOf(target));
            if(!targets.delete(tokenOf(target)))return;
            layouts.delete(id);
            if(!targets.size)observers.delete(this);
            web(tokenOf(target),{unobserve:id})
        };
        const disconnect=()=>{for(const id of targets.values())remove(layouts.get(id).target)};
        observation.set(this,{kind,fn,targets,remove,disconnect});
    }
    observe(target,options){
        if(!nodes.has(target))throw TypeError("Expected a local element");
        const state=observation.get(this);
        const box=state.kind==="resize"?(options?.box??"content-box"):undefined;
        const resize={"content-box":"resize","border-box":"borderBox","device-pixel-content-box":"devicePixelContentBox"}[box];
        if(state.kind==="resize" && typeof resize!=="string")throw TypeError("Invalid observed box");
        target=reference(tokenOf(target));
        if(state.targets.has(tokenOf(target))){
            if(state.kind!=="resize" || layouts.get(state.targets.get(tokenOf(target))).box===box)return;
            state.remove(target)
        }
        const id=web(tokenOf(target),{observe:[state.kind==="resize"?resize:{intersection:{root:this.root?tokenOf(this.root):null,thresholds:this.thresholds,margin:state.margin}},route()]});
        if(!id)throw Error("Observation unavailable");
        state.targets.set(tokenOf(target),id);
        observers.set(this,state.disconnect);
        layouts.set(id,{target,observer:this,box});

    }
    unobserve(target){
        if(!nodes.has(target))throw TypeError("Expected a local element");
        observation.get(this).remove(target)
    }
    disconnect(){observation.get(this).disconnect()}
}
class ResizeObserver extends Observer{constructor(fn){super("resize",fn)}}
class IntersectionObserver extends Observer{
    takeRecords(){
        const entries=[];
        for(const id of observation.get(this).targets.values()){
            const row=layouts.get(id),target=row.target;
            if(row.pending===null)continue;
            const record=row.pending??web(tokenOf(target),{readObservation:id});
            row.pending=undefined;
            if(record)entries.push(intersectionEntry(target,record))
        }
        return entries
    }
    constructor(fn,options){
    super("intersection",fn);
    if(options&&Object.keys(options).some(k=>!["root","threshold","rootMargin"].includes(k))||options?.root!=null&&!nodes.has(options.root))throw TypeError("Expected a local root element");
    const parts=String(options?.rootMargin??"0px").trim().split(/\s+/);
    if(parts.length>4)throw SyntaxError("Expected up to four margins");
    const [top,right=top,bottom=top,left=right]=parts;
    const expanded=[top,right,bottom,left];
    observation.get(this).margin=expanded.map(part=>{
        const match=/^(-?(?:\d+|\d*\.\d+))(px|%)$/.exec(part);
        if(!match)throw SyntaxError("Expected px or %");
        const n=Number(match[1]);
        if(Math.abs(n)>1e6)throw RangeError("Root margin exceeds 1000000");
        return match[2]==="px"?{px:n}:{percent:n}
    });
    Object.defineProperties(this,{root:{value:options?.root??null},rootMargin:{value:expanded.join(" ")}});
    const values=[].concat(options?.threshold??0);
    if(values.length>128||values.some(v=>!Number.isFinite(v)||v<0||v>1))throw RangeError("Invalid threshold");
    Object.defineProperty(this,"thresholds",{value:Object.freeze((values.length?values:[0]).sort((a,b)=>a-b))})
}}
