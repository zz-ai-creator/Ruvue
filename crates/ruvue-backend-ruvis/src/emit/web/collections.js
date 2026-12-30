// Identity is scoped to a component and an instance. Engines that
// lack weak references release retired mounts on geometric sweeps.
const references = new Map();
const weak = typeof WeakRef === "function";
let sweepAt = 128;
const nativeOwners=new WeakMap();
// One bounded packet per explicit submission. Standard methods remain synchronous.
const geometryOps = new Map([
    ["fillRect",[1,4]],["strokeRect",[2,4]],["clearRect",[3,4]],["rect",[4,4]],
    ["move",[5,2]],["line",[6,2]],["translate",[7,2]],["scale",[8,2]],["rotate",[9,1]],
    ["begin",[10,0]],["close",[11,0]],["fill",[12,0]],["stroke",[13,0]]
]);
class NativeElement {
    submitCanvas(commands) {
        if(!live || !Array.isArray(commands)) return false;
        const n=commands.length;
        if(!Number.isInteger(n) || n<1 || n>128) return false;
        const words=[];
        for(let i=0;i<n;i++){
            const row=commands[i], bare=typeof row==="string";
            if(!bare && (!row || typeof row!=="object" || Array.isArray(row))) return false;
            const keys=bare?[row]:Object.keys(row);
            const spec=keys.length===1 && geometryOps.get(keys[0]);
            if(!spec || bare!==(spec[1]===0)) return false;
            const [op,size]=spec;
            words.push(op);
            if(!size) continue;
            const data=row[keys[0]];
            if(size===1){
                if(!finite(data)) return false;
                words.push(data);
            }else{
                if(!Array.isArray(data) || data.length!==size) return false;
                for(let j=0;j<size;j++){
                    const v=data[j];
                    if(!finite(v)) return false;
                    words.push(v);
                }
            }
        }
        return live && __rvPaint(tokenOf(nativeOwners.get(this)),n,...words)
    }
    constructor(element){nativeOwners.set(this,element)}
}
for (const key of ["collection","listen","canvas","drawing","profile","motion","measure","announce","pick"]) {
    NativeElement.prototype[key] = function(value) {
        return live ? call("native",tokenOf(nativeOwners.get(this)),JSON.stringify({[key]:value})) : null;
    };
}
for (const key of ["report","nextFrame","cut","copy","paste"]) {
    NativeElement.prototype[key] = function() {
        return live ? call("native",tokenOf(nativeOwners.get(this)),JSON.stringify(key)) : null;
    };
}
function nodeList(ids){
    const items=(ids??[]).map(reference);
    const list={
        get length(){return items.length},
        item:i=>items[i>>>0]??null,
        keys:()=>items.keys(),values:()=>items.values(),entries:()=>items.entries(),
        forEach:(fn,receiver)=>items.forEach((v,i)=>fn.call(receiver,v,i,list)),
        [Symbol.iterator]:()=>items.values()
    };
    items.forEach((v,i)=>Object.defineProperty(list,i,{value:v,enumerable:true}));
    return Object.freeze(list)
}
const collections=new WeakMap();
const nativeHandles = new WeakMap();
function collection(read,tokens,token) {
    const length=()=>tokens?read().length:web(token,"childCount")??0;
    const at=i=>tokens?read()[i]:reference(web(token,{childAt:i})?.[0])??undefined;
    const view={
        get length(){return length()},
        item(i){return at(i>>>0) ?? null},
        [Symbol.iterator](){return read()[Symbol.iterator]()}
    };
    if(!tokens)view.namedItem=name=>reference(web(token,{namedItem:String(name)})?.[0]);
    if(tokens) Object.assign(view,{
        contains:name=>read().includes(String(name)),
        keys:()=>read().keys(),values:()=>read().values(),entries:()=>read().entries(),
        forEach:(fn,arg)=>read().forEach((v,i)=>fn.call(arg,v,i,proxy))
    });
    if(tokens)Object.defineProperty(view,"value",{get:()=>read().join(" ")});
    const index=key=>typeof key==="string" && /^(0|[1-9][0-9]*)$/.test(key);
    const proxy=new Proxy(view,{
        get:(obj,key)=>index(key)?at(Number(key)):obj[key],
        has:(obj,key)=>index(key)?Number(key)<length():key in obj,
        ownKeys:obj=>[...read().keys()].map(String).concat(Reflect.ownKeys(obj)),
        getOwnPropertyDescriptor(obj,key){
            if(!index(key))return Reflect.getOwnPropertyDescriptor(obj,key);
            const value=at(Number(key));
            if(value!==undefined)return {value,enumerable:true,configurable:true,writable:false}
        },
        set:()=>false,defineProperty:()=>false,deleteProperty:()=>false,preventExtensions:()=>false
    });
    return proxy;
}
