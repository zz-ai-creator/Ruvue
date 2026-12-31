const pathIds=new Set();
function releasePath(id){if(pathIds.delete(id))web("0",{dropPath:id})}
const finalPaths=typeof FinalizationRegistry==="function"?new FinalizationRegistry(releasePath):null;
class Path2D{
    constructor(...args){
        if(args.length)throw TypeError("Only empty Path2D construction is supported");
        const id=web("0","newPath");
        if(!id)throw RangeError("Path unavailable or window limit reached");
        pathIds.add(id);paths.set(this,id);finalPaths?.register(this,id)
    }
    #command(cmd){return !!web("0",{pathCommand:[paths.get(this),cmd]})}
    rect(x,y,w,h){return finite(x,y,w,h)&&this.#command({rect:[x,y,w,h]})}
    moveTo(x,y){return finite(x,y)&&this.#command({move:[x,y]})}
    lineTo(x,y){return finite(x,y)&&this.#command({line:[x,y]})}
    quadraticCurveTo(x,y,u,v){return finite(x,y,u,v)&&this.#command({quadratic:[[x,y],[u,v]]})}
    bezierCurveTo(x,y,u,v,a,b){return finite(x,y,u,v,a,b)&&this.#command({cubic:[[x,y],[u,v],[a,b]]})}
    closePath(){return this.#command("close")}
}
const windowFunctions={
    getComputedStyle: el => web(tokenOf(el),"style"),
    setTimeout: (fn, ms) => timer(fn, ms, false),
    setInterval: (fn, ms) => timer(fn, ms, true),
    clearTimeout: clearPublic,
    clearInterval: clearPublic
};
const defaultView=Object.freeze({
    ...windowFunctions,
    get document(){return document},
    get self(){return defaultView},
    get window(){return defaultView},
    ...environmentEvents(["resize","focus","blur"],()=>{
        const v=call("viewport"),focused=environment()?.focused;
        return {resize:v?.logical.join(","),focus:focused,blur:focused==null?null:!focused}
    },undefined,VIEWPORT|WINDOW),
    ...__rvEventCore.interfaces,EventTarget,Path2D,DOMException,DOMRect,DOMRectReadOnly,DOMPoint,DOMPointReadOnly,DOMMatrixReadOnly,DOMMatrix,AbortSignal,AbortController,ResizeObserver,IntersectionObserver,PerformanceObserver,requestAnimationFrame,cancelAnimationFrame,
    matchMedia(media){
        if(typeof media!=="string")throw TypeError("Expected a media query");
        if(web("0",{media})==null)return null;
        const current=()=>{
            if(!mediaCache)return web("0",{media});
            if(!mediaCache.has(media))mediaCache.set(media,web("0",{media}));
            return mediaCache.get(media)
        };
        const query=__rvEventCore.brand(Object.freeze({media,get matches(){return current()},
            ...environmentEvents(["change"],()=>({change:current()}),v=>({matches:v.change,media}),VIEWPORT)
        }),"EventTarget");
        targetMethods.set(query,methodsOf(query));
        return query
    },
    performance,
    get innerWidth(){return web("0","width")},
    get innerHeight(){return web("0","height")},
    get devicePixelRatio(){return environment()?.scale ?? null}
});
__rvEventCore.brand(defaultView,"Window");

targetMethods.set(defaultView,methodsOf(defaultView));
