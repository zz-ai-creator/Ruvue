class CanvasGradient{
    constructor(key,canvas,id){
        if(key!==gradients)throw TypeError("Use a canvas gradient factory");
        gradients.set(this,{token:tokenOf(canvas),id})
    }
    addColorStop(offset,color){
        const {token,id}=gradients.get(this);
        if(!Number.isFinite(offset)||offset<0||offset>1)throw RangeError("Invalid color stop");
        if(typeof color!=="string"||!/^#[0-9a-f]{6}([0-9a-f]{2})?$/i.test(color))throw TypeError("Expected #rrggbb or #rrggbbaa");
        const rgba=color.slice(1).padEnd(8,"f").match(/../g).map(x=>parseInt(x,16));
        if(call("web",token,JSON.stringify({colorStop:[id,offset,rgba]}))!==true)throw RangeError("Gradient unavailable or full")
    }
}
