function numbers(target,values,writable){
    for(const [key,raw] of Object.entries(values)){
        let value=+raw;
        Object.defineProperty(target,key,{enumerable:true,get:()=>value,set:writable?v=>{value=+v}:undefined})
    }
}
class DOMRectReadOnly{
    constructor(x=0,y=0,width=0,height=0){
        numbers(this,{x,y,width,height},new.target===DOMRect)
    }
    static fromRect({x,y,width,height}={}){return new this(x,y,width,height)}
    get left(){return Math.min(this.x,this.x+this.width)}
    get top(){return Math.min(this.y,this.y+this.height)}
    get right(){return Math.max(this.x,this.x+this.width)}
    get bottom(){return Math.max(this.y,this.y+this.height)}
    toJSON(){const {x,y,width,height,left,top,right,bottom}=this;return {x,y,width,height,left,top,right,bottom}}
}
class DOMRect extends DOMRectReadOnly{}
class DOMPointReadOnly{
    constructor(x=0,y=0,z=0,w=1){
        numbers(this,{x,y,z,w},new.target===DOMPoint)
    }
    static fromPoint({x,y,z,w}={}){return new this(x,y,z,w)}
    matrixTransform(matrix={}){return DOMMatrix.fromMatrix(matrix).transformPoint(this)}
    toJSON(){const {x,y,z,w}=this;return {x,y,z,w}}
}
class DOMPoint extends DOMPointReadOnly{}
class DOMMatrix{
    constructor(init=[1,0,0,1,0,0]){
        if(typeof init==="string"||init?.length!==6)throw TypeError("Expected six 2D coefficients");
        const [a,b,c,d,e,f]=init; numbers(this,{a,b,c,d,e,f},true)
    }
    static fromMatrix(init={}){
        if(Object.keys(init).some(k=>!["a","b","c","d","e","f"].includes(k)))throw TypeError("Only a..f are supported");
        const {a=1,b=0,c=0,d=1,e=0,f=0}=init;
        return new DOMMatrix([a,b,c,d,e,f])
    }
    get is2D(){return true}
    get isIdentity(){const {a,b,c,d,e,f}=this;return a===1&&d===1&&b===0&&c===0&&e===0&&f===0}
    multiply(other={}){
        const m=DOMMatrix.fromMatrix(other),{a,b,c,d,e,f}=this;
        return new DOMMatrix([a*m.a+c*m.b,b*m.a+d*m.b,a*m.c+c*m.d,b*m.c+d*m.d,a*m.e+c*m.f+e,b*m.e+d*m.f+f])
    }
    translate(x=0,y=0){if(arguments.length>2)throw TypeError("2D translation only");return this.multiply({e:x,f:y})}
    scale(x=1,y=x){if(arguments.length>2)throw TypeError("2D origin scaling only");return this.multiply({a:x,d:y})}
    rotate(degrees=0){
        if(arguments.length>1)throw TypeError("2D rotation only");
        const r=degrees*Math.PI/180,s=Math.sin(r),c=Math.cos(r);
        return this.multiply({a:c,b:s,c:-s,d:c})
    }
    inverse(){
        const {a,b,c,d,e,f}=this,det=a*d-b*c;
        if(!Number.isFinite(det)||!det)throw RangeError("No representable 2D inverse");
        return new DOMMatrix([d/det,-b/det,-c/det,a/det,(c*f-d*e)/det,(b*e-a*f)/det])
    }
    toFloat64Array(){const {a,b,c,d,e,f}=this;return new Float64Array([a,b,0,0,c,d,0,0,0,0,1,0,e,f,0,1])}
    toFloat32Array(){return new Float32Array(this.toFloat64Array())}
    transformPoint({x=0,y=0,z=0,w=1}={}){
        return new DOMPoint(this.a*x+this.c*y+this.e*w,this.b*x+this.d*y+this.f*w,z,w)
    }
}
const rectangle=r=>r?DOMRect.fromRect(r):null;
const intersectionEntry=(target,{rect,intersectionRect,intersectionRatio,isIntersecting,time,rootBounds})=>({
    target,time,rootBounds:rectangle(rootBounds),boundingClientRect:rectangle(rect),intersectionRect:rectangle(intersectionRect),intersectionRatio,isIntersecting
});
