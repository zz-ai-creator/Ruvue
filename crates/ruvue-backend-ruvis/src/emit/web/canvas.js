const contexts=new WeakMap();
const integer=n=>Number.isInteger(n)&&n>=-2147483648&&n<=2147483647;
function imageData(w,h,data){
    if(!integer(w)||!integer(h)||w<=0||h<=0||w*h>MAX_PIXELS)return null;
    const bytes=new Uint8ClampedArray(data ?? w*h*4);
    return Object.freeze({width:w,height:h,data:bytes})
}
class CanvasBlob{
    #bytes
    constructor({format,data}){
        this.#bytes=new Uint8Array(data.length/2);
        for(let i=0;i<this.#bytes.length;i++)this.#bytes[i]=parseInt(data.slice(i*2,i*2+2),16);
        Object.defineProperties(this,{type:{value:format},size:{value:this.#bytes.length}})
    }
    arrayBuffer(){return Promise.resolve(this.#bytes.slice().buffer)}
    bytes(){return Promise.resolve(this.#bytes.slice())}
}
function exportCanvas(el,type,quality,url){
    const mime=String(type).toLowerCase();
    const format=["image/webp","image/jpeg"].includes(mime)?mime:"image/png";
    return web(tokenOf(el),{exportCanvas:[format,finite(quality)?quality:null,url]})
}
class CanvasRenderingContext2D{
    #gradients=new Map()
    #gradient(id){
        if(id==null)return null;
        if(!this.#gradients.has(id))this.#gradients.set(id,new CanvasGradient(gradients,this.canvas,id));
        return this.#gradients.get(id)
    }
    createLinearGradient(x,y,u,v){
        return finite(x,y,u,v)?this.#gradient(web(tokenOf(this.canvas),{createGradient:{linear:[[x,y],[u,v]]}})):null
    }
    createRadialGradient(x,y,r,u,v,s){
        return finite(x,y,r,u,v,s)&&r>=0&&s>=0?this.#gradient(web(tokenOf(this.canvas),{createGradient:{radial:[[x,y],r,[u,v],s]}})):null
    }
    createConicGradient(angle,x,y){
        return finite(angle,x,y)?this.#gradient(web(tokenOf(this.canvas),{createGradient:{conic:[angle,[x,y]]}})):null
    }
    get textAlign(){return web(tokenOf(this.canvas),"textAlign")}
    set textAlign(value){if(["left","center","right"].includes(value))web(tokenOf(this.canvas),{setTextAlign:value})}
    get textBaseline(){return web(tokenOf(this.canvas),"textBaseline")}
    set textBaseline(value){if(["top","middle","alphabetic","bottom"].includes(value))web(tokenOf(this.canvas),{setTextBaseline:value})}
    get font(){return web(tokenOf(this.canvas),"font")}
    set font(value){if(typeof value==="string")web(tokenOf(this.canvas),{setFont:value})}

    constructor(canvas){Object.defineProperty(this,"canvas",{value:canvas})}
    getTransform(){
        const m=web(tokenOf(this.canvas),"getTransform");
        if(!m)return null;
        return new DOMMatrix(m)
    }
    measureText(text){return web(tokenOf(this.canvas),{measureText:String(text)})}
    isPointInPath(x,y,rule="nonzero"){
        if(!["nonzero","evenodd"].includes(rule))throw TypeError("Invalid fill rule");
        return finite(x,y)&&!!web(tokenOf(this.canvas),{isPointInPath:[[x,y],rule==="evenodd"]})
    }
    isPointInStroke(x,y){return finite(x,y)&&!!web(tokenOf(this.canvas),{isPointInStroke:[x,y]})}
    getLineDash(){return web(tokenOf(this.canvas),"getLineDash")}
    get lineCap(){return web(tokenOf(this.canvas),"lineCap")}
    set lineCap(v){if(["butt","round","square"].includes(v))web(tokenOf(this.canvas),{setLineCap:v})}
    get lineJoin(){return web(tokenOf(this.canvas),"lineJoin")}
    set lineJoin(v){if(["miter","round","bevel"].includes(v))web(tokenOf(this.canvas),{setLineJoin:v})}
    get globalCompositeOperation(){return web(tokenOf(this.canvas),"globalCompositeOperation")}
    set globalCompositeOperation(v){if(["source-over","multiply","screen","darken","lighten","difference","exclusion"].includes(v))web(tokenOf(this.canvas),{setGlobalCompositeOperation:v})}
    get imageSmoothingEnabled(){return web(tokenOf(this.canvas),"imageSmoothingEnabled")}
    set imageSmoothingEnabled(v){if(typeof v==="boolean")web(tokenOf(this.canvas),{setImageSmoothingEnabled:v})}
    get miterLimit(){return web(tokenOf(this.canvas),"miterLimit")}
    set miterLimit(v){if(finite(v))web(tokenOf(this.canvas),{setMiterLimit:v})}
    get shadowBlur(){return web(tokenOf(this.canvas),"shadowBlur")}
    set shadowBlur(v){if(finite(v))web(tokenOf(this.canvas),{setShadowBlur:v})}
    get shadowOffsetX(){return web(tokenOf(this.canvas),"shadowOffsetX")}
    set shadowOffsetX(v){if(finite(v))web(tokenOf(this.canvas),{setShadowOffsetX:v})}
    get shadowOffsetY(){return web(tokenOf(this.canvas),"shadowOffsetY")}
    set shadowOffsetY(v){if(finite(v))web(tokenOf(this.canvas),{setShadowOffsetY:v})}
    get shadowColor(){
        const c=web(tokenOf(this.canvas),"shadowColor");
        return c?"#"+c.slice(0,c[3]===255?3:4).map(x=>hex[x]).join(""):null
    }
    set shadowColor(v){
        if(typeof v==="string"&&/^#[0-9a-f]{6}([0-9a-f]{2})?$/i.test(v))
            web(tokenOf(this.canvas),{setShadowColor:v.slice(1).padEnd(8,"f").match(/../g).map(x=>parseInt(x,16))})
    }
    get lineDashOffset(){return web(tokenOf(this.canvas),"lineDashOffset")}
    set lineDashOffset(offset){if(finite(offset))web(tokenOf(this.canvas),{setLineDashOffset:offset})}
    createImageData(w,h){
        if(arguments.length===1 && w?.data instanceof Uint8ClampedArray){
            h=w.height;w=w.width;
        }
        return live?imageData(Math.abs(w),Math.abs(h)):null
    }
    getImageData(x,y,w,h){
        if(![x,y,w,h].every(integer)||!w||!h||Math.abs(w*h)>MAX_PIXELS)return null;
        if(w<0){x+=w;w=-w}if(h<0){y+=h;h=-h}
        if(!integer(x)||!integer(y))return null;
        const buffer=live && __rvPixels(tokenOf(this.canvas),x,y,w,h);
        return buffer?imageData(w,h,buffer):null
    }
    putImageData(image,x,y){
        const {width,height,data}=image;
        if(![width,height,x,y].every(integer)||width<=0||height<=0||width*height>MAX_PIXELS||
            !(data instanceof Uint8ClampedArray)||data.length!==width*height*4)return false;
        if(!live || !(data.buffer instanceof ArrayBuffer))return false;
        // Both views share the caller's storage. Unaligned subarrays use bytes.
        const view=data.byteOffset%4===0
            ? new Uint32Array(data.buffer,data.byteOffset,width*height)
            : new Uint8Array(data.buffer,data.byteOffset,data.byteLength);
        return !!__rvPixels(tokenOf(this.canvas),x,y,width,height,view)
    }
    drawImage(source,...args){
        if(!nodes.has(source)||![2,4,8].includes(args.length)||!finite(...args))return false;
        const crop=args.length===8?args.splice(0,4):null;
        return !!web(tokenOf(this.canvas),{drawImage:[tokenOf(source),crop,args.slice(0,2),args.length===4?args.slice(2):null]})
    }
    #style(key){
        const style=web(tokenOf(this.canvas),key);
        return typeof style==="number"?this.#gradient(style):style
    }
    get fillStyle(){return this.#style("fillStyle")}
    set fillStyle(value){this.#color("fillColor",value)}
    get strokeStyle(){return this.#style("strokeStyle")}
    set strokeStyle(value){this.#color("strokeColor",value)}
    #color(key,value){
        if(gradients.has(value)){
            const {token,id}=gradients.get(value);
            if(token!==tokenOf(this.canvas))throw TypeError("Expected gradient from this canvas");
            if(web(tokenOf(this.canvas),{setGradient:[id,key==="strokeColor"]}))this.#gradients.set(id,value);
            return
        }
        if(typeof value!=="string")throw TypeError("Expected a canvas color");
        const rgba=/^rgba\(\s*(\d{1,3})\s*,\s*(\d{1,3})\s*,\s*(\d{1,3})\s*,\s*(\d+(?:\.\d+)?|\.\d+)\s*\)$/i.exec(value);
        let channels;
        if(rgba){
            channels=rgba.slice(1).map((x,i)=>Math.min(255,Math.round(Number(x)*(i===3?255:1))));
        }else{
            if(/^#[0-9a-f]{3}$/i.test(value))value="#"+value.slice(1).replace(/./g,"$&$&");
            if(!/^#[0-9a-f]{6}$/i.test(value))throw TypeError("Expected #rgb, #rrggbb or rgba()");
            channels=[...value.slice(1).match(/../g).map(x=>parseInt(x,16)),255];
        }
        web(tokenOf(this.canvas),{context:{[key]:channels}});
    }
    get lineWidth(){return web(tokenOf(this.canvas),"lineWidth")}
    set lineWidth(value){if(finite(value))web(tokenOf(this.canvas),{context:{lineWidth:value}})}
    get globalAlpha(){return web(tokenOf(this.canvas),"globalAlpha")}
    set globalAlpha(value){if(finite(value))web(tokenOf(this.canvas),{context:{alpha:value}})}
    arc(x,y,r,a,b,ccw=false){return finite(x,y,r,a,b)&&typeof ccw==="boolean"&&!!web(tokenOf(this.canvas),{context:{arc:[[x,y],r,a,b,ccw]}})}
    quadraticCurveTo(u,v,x,y){return finite(u,v,x,y)&&!!web(tokenOf(this.canvas),{context:{quadratic:[[u,v],[x,y]]}})}
    bezierCurveTo(a,b,c,d,x,y){return finite(a,b,c,d,x,y)&&!!web(tokenOf(this.canvas),{context:{cubic:[[a,b],[c,d],[x,y]]}})}
    fillText(text,x,y){return finite(x,y)&&!!web(tokenOf(this.canvas),{context:{fillText:[String(text),[x,y]]}})}
    strokeText(text,x,y){return finite(x,y)&&!!web(tokenOf(this.canvas),{context:{strokeText:[String(text),[x,y]]}})}
    reset(){return !!web(tokenOf(this.canvas),{context:"reset"})}
    resetTransform(){return !!web(tokenOf(this.canvas),{context:"resetTransform"})}
    setTransform(...m){
        if(!m.length||m.length===1&&(m[0]===undefined||typeof m[0]==="object")){
            const {a,b,c,d,e,f}=DOMMatrix.fromMatrix(m[0]);m=[a,b,c,d,e,f]
        }
        return m.length===6&&finite(...m)&&!!web(tokenOf(this.canvas),{context:{setTransform:m}})}
    transform(...m){return m.length===6&&finite(...m)&&!!web(tokenOf(this.canvas),{context:{transform:m}})}
    setLineDash(d){return Array.isArray(d)&&d.length<=MAX_DASH&&finite(...d)&&!!web(tokenOf(this.canvas),{context:{setLineDash:d}})}
    arcTo(x,y,u,v,r){return finite(x,y,u,v,r)&&!!web(tokenOf(this.canvas),{context:{arcTo:[[x,y],[u,v],r]}})}
    ellipse(x,y,u,v,t,a,b,ccw=false){return finite(x,y,u,v,t,a,b)&&typeof ccw==="boolean"&&!!web(tokenOf(this.canvas),{context:{ellipse:[[x,y],[u,v],t,a,b,ccw]}})}
    roundRect(x,y,w,h,r=0){
        const d=Array.isArray(r)?r:[r];
        if(!d.length||d.length>4||!finite(x,y,w,h,...d))return false;
        const [a,b=a,c=a,f=b]=d;
        return !!web(tokenOf(this.canvas),{context:{roundRect:[[x,y,w,h],[a,b,c,f]]}})
    }
    save(){return !!web(tokenOf(this.canvas),{context:"save"})}
    restore(){return !!web(tokenOf(this.canvas),{context:"restore"})}
    beginPath(){return live && __rvPaint(tokenOf(this.canvas),1,10)}
    closePath(){return live && __rvPaint(tokenOf(this.canvas),1,11)}
    #paint(kind,path,rule="nonzero"){
        if(typeof path==="string"&&kind!=="stroke"){rule=path;path=undefined}
        if(!["nonzero","evenodd"].includes(rule))throw TypeError("Invalid fill rule");
        if(path!==undefined&&!paths.has(path))throw TypeError("Expected local Path2D");
        const cmd=kind+(rule==="evenodd"?"EvenOdd":"");
        if(path===undefined && (cmd==="fill" || cmd==="stroke"))
            return live && __rvPaint(tokenOf(this.canvas),1,cmd==="fill"?12:13)
        return !!web(tokenOf(this.canvas),path?{paintPath:[paths.get(path),cmd]}:{context:cmd})
    }
    fill(path,rule){return this.#paint("fill",path,rule)}
    stroke(path){return this.#paint("stroke",path)}
    clip(path,rule){return this.#paint("clip",path,rule)}
    fillRect(x,y,width,height){return finite(x,y,width,height) && live && __rvPaint(tokenOf(this.canvas),1,1,x,y,width,height)}
    strokeRect(x,y,width,height){return finite(x,y,width,height) && live && __rvPaint(tokenOf(this.canvas),1,2,x,y,width,height)}
    clearRect(x,y,width,height){return finite(x,y,width,height) && live && __rvPaint(tokenOf(this.canvas),1,3,x,y,width,height)}
    rect(x,y,width,height){return finite(x,y,width,height) && live && __rvPaint(tokenOf(this.canvas),1,4,x,y,width,height)}
    moveTo(x,y){return finite(x,y) && live && __rvPaint(tokenOf(this.canvas),1,5,x,y)}
    lineTo(x,y){return finite(x,y) && live && __rvPaint(tokenOf(this.canvas),1,6,x,y)}
    translate(x,y){return finite(x,y) && live && __rvPaint(tokenOf(this.canvas),1,7,x,y)}
    scale(x,y){return finite(x,y) && live && __rvPaint(tokenOf(this.canvas),1,8,x,y)}
    rotate(radians){return finite(radians) && live && __rvPaint(tokenOf(this.canvas),1,9,radians)}
}
