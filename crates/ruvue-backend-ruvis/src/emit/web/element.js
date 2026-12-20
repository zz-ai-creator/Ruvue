function scroll(token,key,x,y){
    const options=typeof x==="object"&&x!==null?x:{left:x,top:y};
    const {left,top,behavior="auto"}=options;
    if((left!==undefined&&!Number.isFinite(left))||(top!==undefined&&!Number.isFinite(top))||
       !["instant","auto","smooth"].includes(behavior))return false;
    return !!web(token,{[key]:{left,top,behavior}})
}
class WebElement {
    toDataURL(type="image/png",quality){return exportCanvas(this,type,quality,true)}
    toBlob(callback,type="image/png",quality){
        if(typeof callback!=="function")throw TypeError("Expected callback");
        const snapshot=exportCanvas(this,type,quality,false);
        add(()=>callback(snapshot?new CanvasBlob(snapshot):null),1,false)
    }
    getContext(type){
        if(type!=="2d")return null;
        if(!web(tokenOf(this),{context:null}))return null;
        if(!contexts.has(this)){
            contexts.set(this,new CanvasRenderingContext2D(this));
        }
        return contexts.get(this)
    }
    constructor(key,token){if(key!==nodes)throw TypeError("Illegal constructor");nodes.set(this,token)}
    animate(frames,duration){
        if(!Array.isArray(frames)||frames.length<2||frames.length>128||frames.some(k=>!k||Object.keys(k).length!==1||!Number.isFinite(k.opacity)||k.opacity<0||k.opacity>1)||
            !Number.isInteger(duration)||duration<0||duration>4294967295)throw TypeError("Expected 2–128 opacity keyframes and unsigned duration in ms");
        animationScope??=call("subscription");
        const id=web(tokenOf(this),{animate:[frames,duration,animationScope]});
        if(!id)return null;
        const token=tokenOf(this);
        return Object.freeze({
            get currentTime(){return web(token,{animationTime:id})},
            get playState(){const p=web(token,{animationPaused:id});return p==null?null:p?"paused":"running"},
            pause:()=>!!web(tokenOf(this),{pauseAnimation:[id,true]}),
            play:()=>!!web(tokenOf(this),{pauseAnimation:[id,false]}),
            cancel:()=>!!web(tokenOf(this),{cancelAnimation:id})
        });
    }
    get native(){
        let value=nativeHandles.get(this);
        if (!value) { value=new NativeElement(this); nativeHandles.set(this,value); }
        return value;
    }
    querySelector(first){return reference(web(tokenOf(this),{first})?.[0])}
    querySelectorAll(all){return nodeList(web(tokenOf(this),{all}))}
    addEventListener(type,fn,options){return listener(this,type,fn,options,false)}
    removeEventListener(type,fn,options){return listener(this,type,fn,options,true)}
    get isConnected(){return !!web(tokenOf(this),"connected")}
    get parentElement(){return reference(web(tokenOf(this),"parent")?.[0])}
    get children(){return this.#view("children")}
    get classList(){return this.#view("classes")}
    #view(key){
        let views=collections.get(this);
        if(!views){views=Object.create(null);collections.set(this,views)}
        return views[key]??=collection(()=>{
            const values=web(tokenOf(this),key)||[];
            return key==="children"?values.map(reference):values
        },key==="classes",tokenOf(this))
    }
    get childElementCount(){return this.children.length}
    get firstElementChild(){return this.children.item(0)}
    get lastElementChild(){return reference(web(tokenOf(this),"lastChild")?.[0])}
    get previousElementSibling(){return reference(web(tokenOf(this),"previous")?.[0])}
    get nextElementSibling(){return reference(web(tokenOf(this),"next")?.[0])}
    get ownerDocument(){return document}
    isSameNode(node){return nodes.has(node)&&tokenOf(node)===tokenOf(this)}
    contains(node){return this.isSameNode(node) || (nodes.has(node) && !!web(tokenOf(this),{contains:tokenOf(node)}))}
    get nodeType(){return 1}
    get localName(){return web(tokenOf(this),"localName")}
    get tagName(){return this.localName?.replace(/[a-z]/g,c=>c.toUpperCase()) ?? null}
    get nodeName(){return this.tagName}
    getAttribute(name){return web(tokenOf(this),{attribute:String(name)})}
    hasAttribute(name){return this.getAttribute(name)!==null}
    get id(){return this.getAttribute("id")??""}
    get className(){return this.getAttribute("class")??""}
    get checked(){return web(tokenOf(this),"checked")}
    get indeterminate(){return web(tokenOf(this),"indeterminate")}
    get required(){return !!web(tokenOf(this),"required")}
    get disabled(){return !!web(tokenOf(this),"disabled")}
    get placeholder(){return web(tokenOf(this),"placeholder")}
    get value(){return web(tokenOf(this),"value")}
    get textLength(){return web(tokenOf(this),"textLength")}
    get selectionDirection(){return web(tokenOf(this),"direction")}
    get readOnly(){return !!web(tokenOf(this),"readOnly")}
    setPointerCapture(setPointerCapture){return !!web(tokenOf(this),{setPointerCapture})}
    hasPointerCapture(hasPointerCapture){return !!web(tokenOf(this),{hasPointerCapture})}
    releasePointerCapture(releasePointerCapture){return !!web(tokenOf(this),{releasePointerCapture})}
    set scrollTop(value){this.scrollTo({top:value})}
    set scrollLeft(value){this.scrollTo({left:value})}
    get offsetWidth(){return web(tokenOf(this),"offsetWidth")}
    get offsetHeight(){return web(tokenOf(this),"offsetHeight")}
    get scrollTop(){return web(tokenOf(this),"scrollTop")}
    get scrollLeft(){return web(tokenOf(this),"scrollLeft")}
    get selectionStart(){return web(tokenOf(this),"selection")?.[0] ?? null}
    get selectionEnd(){return web(tokenOf(this),"selection")?.[1] ?? null}
    get selectedText(){return web(tokenOf(this),"selectedText")}
    matches(matches){return !!web(tokenOf(this),{matches})}
    closest(closest){return reference(web(tokenOf(this),{closest})?.[0])}
    getBoundingClientRect(){return rectangle(web(tokenOf(this),"rect"))}
    focus(){return !!web(tokenOf(this),"focus")}
    scrollTo(x,y){return scroll(tokenOf(this),"scrollTo",x,y)}
    scrollBy(x,y){return scroll(tokenOf(this),"scrollBy",x,y)}
    scrollIntoView(options={}){
        if(typeof options==="boolean")options={block:options?"start":"end"};
        if(!options||typeof options!=="object"||Object.keys(options).some(k=>!["block","inline","behavior"].includes(k)))throw TypeError("Invalid scroll options");
        const {block="start",inline="nearest",behavior="auto"}=options;
        if(![block,inline].every(v=>["start","center","end","nearest"].includes(v))||!["auto","instant","smooth"].includes(behavior))throw TypeError("Invalid scroll alignment");
        return !!web(tokenOf(this),{scrollIntoView:{block,inline,behavior}})
    }
    setSelectionRange(a,b,direction="none"){return !!web(tokenOf(this),{setSelectionRange:[a,b,direction]})}
    select(){return !!web(tokenOf(this),"select")}
    insertText(insertText){return !!web(tokenOf(this),{insertText})}
    undo(){return !!web(tokenOf(this),"undo")}
}
