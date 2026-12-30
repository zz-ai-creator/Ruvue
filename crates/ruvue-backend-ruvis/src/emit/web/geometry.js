function numbers(target,values,writable){
    for(const [key,raw] of Object.entries(values)){
        let value=+raw;
        Object.defineProperty(target,key,{enumerable:true,get:()=>value,set:writable?v=>{value=+v}:undefined})
    }
}
class DOMRectReadOnly{
    constructor(x=0,y=0,width=0,height=0){
        numbers(this,{x,y,width,height},this instanceof DOMRect)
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
        numbers(this,{x,y,z,w},this instanceof DOMPoint)
    }
    static fromPoint({x,y,z,w}={}){return new this(x,y,z,w)}
    matrixTransform(matrix={}){return DOMMatrix.fromMatrix(matrix).transformPoint(this)}
    toJSON(){const {x,y,z,w}=this;return {x,y,z,w}}
}
class DOMPoint extends DOMPointReadOnly{}
const matrixFields=["m11","m12","m13","m14","m21","m22","m23","m24","m31","m32","m33","m34","m41","m42","m43","m44"];
class DOMMatrixReadOnly{
    constructor(init=[1,0,0,1,0,0]){
        if(typeof init==="string"||init?.length!==6)throw TypeError("Expected six 2D coefficients");
        const [a,b,c,d,e,f]=init; numbers(this,{a,b,c,d,e,f},this instanceof DOMMatrix)
    }
    static fromMatrix(init={}){
        if(init==null)init={};
        if(typeof init!=="object"&&typeof init!=="function")throw TypeError("Expected a matrix dictionary");
        // Ignore unrelated application fields, but never silently flatten a matrix.
        if(init.is2D===false)throw TypeError("Only 2D matrices are supported");
        const {a=1,b=0,c=0,d=1,e=0,f=0}=init;
        if(init instanceof DOMMatrixReadOnly){
            const expected=[a,b,0,0,c,d,0,0,0,0,1,0,e,f,0,1];
            if(matrixFields.some((key,i)=>!Object.is(init[key],expected[i])))
                throw TypeError("Inconsistent 2D matrix");
        }else{
            for(const key of matrixFields)if(key in init)throw TypeError("Only a..f are supported");
        }
        return new this([a,b,c,d,e,f])
    }
    // The 4x4 embedding of a 2D transform. Never discard non-2D inputs.
    get m11(){return this.a} get m12(){return this.b} get m13(){return 0} get m14(){return 0}
    get m21(){return this.c} get m22(){return this.d} get m23(){return 0} get m24(){return 0}
    get m31(){return 0} get m32(){return 0} get m33(){return 1} get m34(){return 0}
    get m41(){return this.e} get m42(){return this.f} get m43(){return 0} get m44(){return 1}
    get is2D(){return true}
    get isIdentity(){const {a,b,c,d,e,f}=this;return a===1&&d===1&&b===0&&c===0&&e===0&&f===0}
    multiply(other={}){
        const m=DOMMatrix.fromMatrix(other),{a,b,c,d,e,f}=this;
        return new DOMMatrix([a*m.a+c*m.b,b*m.a+d*m.b,a*m.c+c*m.d,b*m.c+d*m.d,a*m.e+c*m.f+e,b*m.e+d*m.f+f])
    }
    translate(x=0,y=0){if(arguments.length>2)throw TypeError("2D translation only");return this.multiply({e:x,f:y})}
    scale(x=1,y=x,z=1,ox=0,oy=0,oz=0){
        if(+z!==1||+oz!==0||arguments.length>6)throw TypeError("2D scaling only");
        ox=+ox;oy=+oy;
        if(ox===0&&oy===0)return this.multiply({a:x,d:y})
        return this.translate(ox,oy).multiply({a:x,d:y}).translate(-ox,-oy)
    }
    flipX(){return this.multiply({a:-1})}
    flipY(){return this.multiply({d:-1})}
    skewX(degrees=0){return this.multiply({c:Math.tan(degrees*(Math.PI/180))})}
    skewY(degrees=0){return this.multiply({b:Math.tan(degrees*(Math.PI/180))})}
    rotate(degrees=0){
        if(arguments.length>1)throw TypeError("2D rotation only");
        const r=degrees*(Math.PI/180),s=Math.sin(r),c=Math.cos(r);
        return this.multiply({a:c,b:s,c:-s,d:c})
    }
    inverse(){
        const {a,b,c,d,e,f}=this,det=a*d-b*c;
        if(!Number.isFinite(det)||!det)throw RangeError("No representable 2D inverse");
        const result=[d/det,-b/det,-c/det,a/det,(c*f-d*e)/det,(b*e-a*f)/det];
        if(!result.every(Number.isFinite))throw RangeError("No representable 2D inverse");
        return new DOMMatrix(result)
    }
    toFloat64Array(){const {a,b,c,d,e,f}=this;return new Float64Array([a,b,0,0,c,d,0,0,0,0,1,0,e,f,0,1])}
    toFloat32Array(){return new Float32Array(this.toFloat64Array())}
    transformPoint({x=0,y=0,z=0,w=1}={}){
        return new DOMPoint(this.a*x+this.c*y+this.e*w,this.b*x+this.d*y+this.f*w,z,w)
    }
}
class DOMMatrix extends DOMMatrixReadOnly{
    multiplySelf(other){return Object.assign(this,this.multiply(other))}
    preMultiplySelf(other){return Object.assign(this,DOMMatrix.fromMatrix(other).multiply(this))}
    translateSelf(...args){return Object.assign(this,this.translate(...args))}
    scaleSelf(...args){return Object.assign(this,this.scale(...args))}
    rotateSelf(...args){return Object.assign(this,this.rotate(...args))}
    skewXSelf(degrees){return Object.assign(this,this.skewX(degrees))}
    skewYSelf(degrees){return Object.assign(this,this.skewY(degrees))}
    invertSelf(){return Object.assign(this,this.inverse())}
}
const rectangle=r=>r?DOMRect.fromRect(r):null;
function resizeEntry(target,{rect,contentRect,deviceContentSize}){
    const size=(inlineSize,blockSize)=>[Object.freeze({inlineSize,blockSize})];
    const entry={target,borderBoxSize:size(rect.width,rect.height)};
    if(contentRect){
        entry.contentRect=rectangle(contentRect);
        entry.contentBoxSize=size(contentRect.width,contentRect.height);
    }
    if(deviceContentSize)entry.devicePixelContentBoxSize=size(...deviceContentSize);
    return entry;
}
const intersectionEntry=(target,{rect,intersectionRect,intersectionRatio,isIntersecting,time,rootBounds})=>({
    target,time,rootBounds:rectangle(rootBounds),boundingClientRect:rectangle(rect),intersectionRect:rectangle(intersectionRect),intersectionRatio,isIntersecting
});
