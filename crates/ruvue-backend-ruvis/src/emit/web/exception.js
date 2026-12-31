// Shared by all component scopes in the worker. The code follows the
// original exception name even if a caller shadows the public getter.
const exceptionState=new WeakMap(),codesByName=new Map();
class DOMException extends Error {
    constructor(message="",name="Error"){
        super();
        message=`${message}`;
        name=`${name}`;
        exceptionState.set(this,{message,name,code:codesByName.get(name)??0});
    }
}
for(const key of ["name","message","code"]){
    Object.defineProperty(DOMException.prototype,key,{
        enumerable:true,configurable:true,
        get(){
            const state=exceptionState.get(this);
            if(!state)throw TypeError("Expected a DOMException");
            return state[key]
        }
    });
}
Object.defineProperty(DOMException.prototype,Symbol.toStringTag,{value:"DOMException",configurable:true});
for(const [key,name,value] of exceptionCodes){
    if(name!==null)codesByName.set(name,value);
    for(const target of [DOMException,DOMException.prototype])
        Object.defineProperty(target,key,{value,enumerable:true});
}
