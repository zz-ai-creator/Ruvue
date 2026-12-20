// Native clocks own deadlines. Only the script worker invokes callbacks.
function __newTimers(observe) {
    const tasks = new Map();
    let serial = 0;
    const tick = id => {
        const task = tasks.get(id);
        if (!task) return;
        if (!task.repeat) task.clear(id);
        const result = task.fn();
        if (observe) observe(result);
    };
    if (!observe) globalThis.__rvClockTick = tick;
    const entries = () => Array.from(tasks, ([id, t]) => [id, t.ms, t.repeat]);
    return {
        tick, entries,
        snapshot: () => JSON.stringify(entries()),
        scope(dispose) {
            const owned = new Set();
            const exposed=new Set();
            const clearPublic=id=>{if(exposed.has(id))clear(id)};
            function timer(fn,ms,repeat){
                const id=add(fn,ms,repeat);
                exposed.add(id);
                return id
            }
            let live = true;
            function clear(id) {
                exposed.delete(id);
                if (owned.delete(id)) tasks.delete(id);
            }
            if (dispose) dispose(() => {
                for (const row of listeners.values()) detach(row);
                for(const observer of observers)observer.disconnect();
                if(textId){call("cancelText",textId);rejectText(Error("Component disposed"));textId=rejectText=undefined}
                if(animationScope)web("0",{releaseAnimations:animationScope});
                for(const id of frames.keys()) cancelAnimationFrame(id);
                live = false;
                for (const id of owned) clear(id);
                keyed.clear();
                references.clear();
            });
            function add(fn, ms, repeat) {
                if (!live || typeof fn !== "function" || !Number.isInteger(ms) || ms < 1 || ms > 2147483647)
                    throw TypeError("Expected a live component, callback and positive 32-bit delay in ms");
                const id = ++serial;
                owned.add(id);
                tasks.set(id, { fn, ms, repeat, clear });
                return id;
            }
            const call = (...args) => JSON.parse(__rvHost(...args));
            const send = (name, ...args) => live && call(name, ...args);
            const keyed = new Map();
            function schedule(key, fn, ms, throttle) {
                if (typeof key !== "string" || typeof fn !== "function") throw TypeError("Expected timer key and callback");
                if (throttle && keyed.has(key)) return false;
                const id = add(() => { keyed.delete(key); return fn(); }, ms, false);
                clear(keyed.get(key));
                keyed.set(key, id);
                return true;
            }
            function watch(read, update, ms) {
                if (!live || typeof read !== "function" || typeof update !== "function")
                    throw TypeError("Expected a live component and callbacks");
                let previous;
                const id = add(() => {
                    const value = read(), key = JSON.stringify(value);
                    if (key !== previous) { previous = key; update(value); }
                }, ms, true);
                return () => clear(id);
            }
            function web(token, op) {
                const value = live ? call("web", token, JSON.stringify(op)) : null;
                if (value?.error) throw RangeError(value.error);
                return value;
            }
            const listeners = new Map();
            let clock;
            function forget(row) {
                listeners.delete(row.id);
                if (!listeners.size) { clear(clock); clock = undefined; }
            }
            function detach(row) {
                call("unsubscribe",String(row.id));
                forget(row);
            }
            function deliver() {
                const [notices,retired] = call("events",JSON.stringify(Array.from(listeners.keys())));
                let error;
                for (const notice of notices) {
                    const row = listeners.get(notice.subscription);
                    if (!row) continue;
                    if (row.once) forget(row);
                    try { const {subscription,...event}=notice; row.fn.call(row.el,Object.freeze({...event,currentTarget:row.el})); }
                    catch (e) { error ??= e; }
                }
                for (const id of retired) {
                    const row = listeners.get(id);
                    if (row) forget(row);
                }
                if (error) throw error;
            }
            function listener(el,type,fn,options,remove) {
                let removed = false;
                const capture = typeof options === "boolean" ? options : !!options?.capture;
                for (const row of listeners.values()) {
                    if (row.el.token===el.token && row.type===type && row.fn===fn && row.capture===capture) {
                        if (remove) {
                            // There can be a pending once delivery and a newer
                            // registration of the same function at the same time.
                            detach(row);
                            removed = true;
                            continue;
                        }
                        if (!row.once || call("subscribed",String(row.id))) return true;
                    }
                }
                if (remove || fn==null) return removed;
                if (typeof fn!=="function") throw TypeError("Expected event callback");
                const once=!!options?.once, id=call("subscription");
                if (!web(el.token,{subscribe:[type,capture,once,id]}))
                    return false;
                listeners.set(id,{type,capture,once,el,fn,id});
                if (!clock) clock=add(deliver,16,true);
                return true;
            }
            // Identity is scoped to a component and an instance. Engines that
            // lack weak references release retired mounts on geometric sweeps.
            const references = new Map();
            const weak = typeof WeakRef === "function";
            let sweepAt = 128;
            class NativeElement {
                constructor(token) {Object.defineProperty(this,"token",{value:token})}
            }
            for (const key of ["collection","listen","canvas","drawing","profile","motion","measure","announce","pick"]) {
                NativeElement.prototype[key] = function(value) {
                    return live ? call("native",this.token,JSON.stringify({[key]:value})) : null;
                };
            }
            for (const key of ["report","nextFrame","cut","copy","paste"]) {
                NativeElement.prototype[key] = function() {
                    return live ? call("native",this.token,JSON.stringify(key)) : null;
                };
            }
            const collections=new WeakMap();
            const nativeHandles = new WeakMap();
            function collection(read,tokens) {
                const view={
                    get length(){return read().length},
                    item(i){return read()[i>>>0] ?? null},
                    [Symbol.iterator](){return read()[Symbol.iterator]()}
                };
                if(tokens) view.contains=name=>read().includes(String(name));
                return new Proxy(Object.freeze(view),{get(obj,key){
                    return typeof key==="string" && /^(0|[1-9][0-9]*)$/.test(key) ? read()[key] : obj[key]
                }});
            }
            const windowState=()=>live ? call("windowState") : null;
            const observers=new Set();
            class Observer {
                constructor(kind,fn){
                    if(typeof fn!=="function")throw TypeError("Expected observer callback");
                    this.targets=new Map();
                    this.fn=fn;
                    this.kind=kind;
                }
                observe(target,options){
                    if(!(target instanceof WebElement))throw TypeError("Expected a local element");
                    if(options!==undefined)throw TypeError("Observer options unsupported");
                    if(this.targets.has(target))return;
                    const id=web(target.token,{observe:this.kind});
                    if(id==null)throw Error("Observation unavailable");
                    this.targets.set(target,id);
                    observers.add(this);
                    if(this.targets.size===1)this.timer=add(()=>{
                        const batch=[];
                        for(const [target,id] of this.targets){
                            const record=web(target.token,{readObservation:id});
                            if(record===false){this.unobserve(target);continue}
                            if(record==null)continue;
                            const {rect,intersectionRect,intersectionRatio,isIntersecting}=record;
                            batch.push(this.kind==="resize"?{target,borderBoxSize:[{inlineSize:rect.width,blockSize:rect.height}]}:
                                {target,boundingClientRect:rect,intersectionRect,intersectionRatio,isIntersecting});
                        }
                        if(batch.length)this.fn(batch,this);
                    },16,true)
                }
                unobserve(target){
                    const id=this.targets.get(target);
                    if(!this.targets.delete(target))return;
                    web(target.token,{unobserve:id});
                    if(!this.targets.size){clear(this.timer);observers.delete(this)}
                }
                disconnect(){for(const target of this.targets.keys())this.unobserve(target)}
            }
            class ResizeObserver extends Observer{constructor(fn){super("resize",fn)}}
            class IntersectionObserver extends Observer{constructor(fn,options){
                super("intersection",fn);
                if(options!==undefined)throw TypeError("Observer options unsupported");
            }}
            let textId,rejectText,animationScope;
            function clipboardText(...args){
                return new Promise((resolve,reject)=>{
                    const id=live && call(...args);
                    if(!id)return reject(Error("Clipboard busy or unavailable"));
                    textId=id;rejectText=reject;
                    const clock=add(()=>{
                        const result=call("textResult",id);
                        if(!result)return;
                        clear(clock);
                        textId=rejectText=undefined;
                        if("Err" in result)reject(Error(result.Err));
                        else resolve(args[0]==="readText" ? result.Ok??"" : undefined);
                    },8,true)
                })
            }
            const frames=new Map();
            function cancelAnimationFrame(id){
                if(!frames.has(id))return;
                clear(frames.get(id));
                frames.delete(id);
                web("0",{cancelFrame:id});
            }
            function requestAnimationFrame(fn){
                if(typeof fn!=="function")throw TypeError("Expected a frame callback");
                const id=web("0","requestFrame");
                if(id==null)return null;
                // This clock only drains completed Scene callbacks.
                const clock=add(()=>{
                    const time=web("0",{takeFrame:id});
                    if(time==null)return;
                    clear(clock);
                    frames.delete(id);
                    return fn(time);
                },8,true);
                frames.set(id,clock);
                return id
            }
            const defaultView=Object.freeze({
                ResizeObserver,IntersectionObserver,requestAnimationFrame,cancelAnimationFrame,
                matchMedia(media){
                    if(typeof media!=="string")throw TypeError("Expected a media query");
                    if(web("0",{media})==null)return null;
                    return Object.freeze({media,get matches(){return web("0",{media})}})
                },
                performance:Object.freeze({now:()=>call("now")}),
                get innerWidth(){return web("0","width")},
                get innerHeight(){return web("0","height")},
                get devicePixelRatio(){return windowState()?.scale ?? null}
            });
            const contexts=new WeakMap();
            class CanvasRenderingContext2D{
                constructor(canvas){Object.defineProperty(this,"canvas",{value:canvas})}
                get fillStyle(){return web(this.canvas.token,"fillStyle")}
                set fillStyle(value){
                    if(typeof value!=="string"||!/^#[0-9a-f]{6}$/i.test(value))throw TypeError("Expected #rrggbb");
                    web(this.canvas.token,{context:{fillColor:[...value.slice(1).match(/../g).map(x=>parseInt(x,16)),255]}});
                }
                save(){return !!web(this.canvas.token,{context:"save"})}
                restore(){return !!web(this.canvas.token,{context:"restore"})}
                beginPath(){return !!web(this.canvas.token,{context:"begin"})}
                closePath(){return !!web(this.canvas.token,{context:"close"})}
                fill(){return !!web(this.canvas.token,{context:"fill"})}
                stroke(){return !!web(this.canvas.token,{context:"stroke"})}
                clip(){return !!web(this.canvas.token,{context:"clip"})}
                fillRect(x,y,width,height){return [x,y,width,height].every(n=>Number.isFinite(n)&&Number.isFinite(Math.fround(n))) && !!web(this.canvas.token,{context:{fillRect:[x,y,width,height]}})}
                strokeRect(x,y,width,height){return [x,y,width,height].every(n=>Number.isFinite(n)&&Number.isFinite(Math.fround(n))) && !!web(this.canvas.token,{context:{strokeRect:[x,y,width,height]}})}
                clearRect(x,y,width,height){return [x,y,width,height].every(n=>Number.isFinite(n)&&Number.isFinite(Math.fround(n))) && !!web(this.canvas.token,{context:{clearRect:[x,y,width,height]}})}
                rect(x,y,width,height){return [x,y,width,height].every(n=>Number.isFinite(n)&&Number.isFinite(Math.fround(n))) && !!web(this.canvas.token,{context:{rect:[x,y,width,height]}})}
                moveTo(x,y){return [x,y].every(n=>Number.isFinite(n)&&Number.isFinite(Math.fround(n))) && !!web(this.canvas.token,{context:{move:[x,y]}})}
                lineTo(x,y){return [x,y].every(n=>Number.isFinite(n)&&Number.isFinite(Math.fround(n))) && !!web(this.canvas.token,{context:{line:[x,y]}})}
                translate(x,y){return [x,y].every(n=>Number.isFinite(n)&&Number.isFinite(Math.fround(n))) && !!web(this.canvas.token,{context:{translate:[x,y]}})}
                scale(x,y){return [x,y].every(n=>Number.isFinite(n)&&Number.isFinite(Math.fround(n))) && !!web(this.canvas.token,{context:{scale:[x,y]}})}
                rotate(radians){return [radians].every(n=>Number.isFinite(n)&&Number.isFinite(Math.fround(n))) && !!web(this.canvas.token,{context:{rotate:radians}})}
            }
            class WebElement {
                getContext(type){
                    if(type!=="2d")return null;
                    if(!contexts.has(this)){
                        if(!web(this.token,{context:null}))return null;
                        contexts.set(this,new CanvasRenderingContext2D(this));
                    }
                    return contexts.get(this)
                }
                constructor(token) {Object.defineProperty(this,"token",{value:token,enumerable:true})}
                animate(frames,duration){
                    if(!Array.isArray(frames)||frames.length!==2||frames.some(k=>!k||Object.keys(k).length!==1||!Number.isFinite(k.opacity)||k.opacity<0||k.opacity>1)||
                        !Number.isInteger(duration)||duration<0||duration>4294967295)throw TypeError("Expected two opacity keyframes and unsigned duration in ms");
                    animationScope??=call("subscription");
                    const id=web(this.token,{animate:[frames,duration,animationScope]});
                    if(id==null)return null;
                    return Object.freeze({
                        pause:()=>!!web(this.token,{pauseAnimation:[id,true]}),
                        play:()=>!!web(this.token,{pauseAnimation:[id,false]}),
                        cancel:()=>!!web(this.token,{cancelAnimation:id})
                    });
                }
                get native(){
                    let value=nativeHandles.get(this);
                    if (!value) { value=new NativeElement(this.token); nativeHandles.set(this,value); }
                    return value;
                }
                querySelector(first){return reference(web(this.token,{first})?.[0])}
                querySelectorAll(all){return (web(this.token,{all}) || []).map(reference)}
                addEventListener(type,fn,options){return listener(this,type,fn,options,false)}
                removeEventListener(type,fn,options){return listener(this,type,fn,options,true)}
                get isConnected(){return !!web(this.token,"connected")}
                get parentElement(){return reference(web(this.token,"parent")?.[0])}
                get children(){return this._view("children")}
                get classList(){return this._view("classes")}
                _view(key){
                    let views=collections.get(this);
                    if(!views){views=Object.create(null);collections.set(this,views)}
                    return views[key]??=collection(()=>{
                        const values=web(this.token,key)||[];
                        return key==="children"?values.map(reference):values
                    },key==="classes")
                }
                get childElementCount(){return this.children.length}
                get firstElementChild(){return this.children.item(0)}
                get lastElementChild(){const a=web(this.token,"children")||[];return reference(a[a.length-1])}
                get previousElementSibling(){return reference(web(this.token,"previous")?.[0])}
                get nextElementSibling(){return reference(web(this.token,"next")?.[0])}
                get ownerDocument(){return document}
                isSameNode(node){return node===this}
                contains(node){return node===this || (node instanceof WebElement && !!web(this.token,{contains:node.token}))}
                get nodeType(){return 1}
                get localName(){return web(this.token,"localName")}
                get tagName(){return this.localName?.replace(/[a-z]/g,c=>c.toUpperCase()) ?? null}
                get nodeName(){return this.tagName}
                getAttribute(name){return web(this.token,{attribute:String(name)})}
                hasAttribute(name){return this.getAttribute(name)!==null}
                get id(){return this.getAttribute("id")??""}
                get className(){return this.getAttribute("class")??""}
                get disabled(){return !!web(this.token,"disabled")}
                get placeholder(){return web(this.token,"placeholder")}
                get value(){return web(this.token,"value")}
                get textLength(){return web(this.token,"textLength")}
                get selectionDirection(){return web(this.token,"direction")}
                get readOnly(){return !!web(this.token,"readOnly")}
                setPointerCapture(setPointerCapture){return !!web(this.token,{setPointerCapture})}
                hasPointerCapture(hasPointerCapture){return !!web(this.token,{hasPointerCapture})}
                releasePointerCapture(releasePointerCapture){return !!web(this.token,{releasePointerCapture})}
                set scrollTop(setScrollTop){web(this.token,{setScrollTop})}
                set scrollLeft(setScrollLeft){web(this.token,{setScrollLeft})}
                get offsetWidth(){return web(this.token,"offsetWidth")}
                get offsetHeight(){return web(this.token,"offsetHeight")}
                get scrollTop(){return web(this.token,"scrollTop")}
                get scrollLeft(){return web(this.token,"scrollLeft")}
                get selectionStart(){return web(this.token,"selection")?.[0] ?? null}
                get selectionEnd(){return web(this.token,"selection")?.[1] ?? null}
                get selectedText(){return web(this.token,"selectedText")}
                matches(matches){return !!web(this.token,{matches})}
                closest(closest){return reference(web(this.token,{closest})?.[0])}
                getBoundingClientRect(){return web(this.token,"rect")}
                observeLayout(){return web(this.token,"layout")}
                watchLayout(update,ms){return watch(() => this.observeLayout(),update,ms)}
                focus(){return !!web(this.token,"focus")}
                scrollTo(x,y){return !!web(this.token,{scrollTo:[x,y]})}
                scrollBy(x,y){return !!web(this.token,{scrollBy:[x,y]})}
                scrollIntoView(){return !!web(this.token,"scrollIntoView")}
                setSelectionRange(a,b,direction="none"){return !!web(this.token,{setSelectionRange:[a,b,direction]})}
                select(){return !!web(this.token,"select")}
                insertText(insertText){return !!web(this.token,{insertText})}
                undo(){return !!web(this.token,"undo")}
            }
            function reference(token) {
                if (!token) return null;
                const cached = references.get(token);
                if (cached) {
                    const previous = weak ? cached.deref() : cached;
                    if (previous) return previous;
                }
                if (references.size >= sweepAt) {
                    if (weak) {
                        for (const [key,ref] of references) if (!ref.deref()) references.delete(key);
                    } else {
                        const stale = web("0",{disconnected:Array.from(references.keys())});
                        for (const key of stale || []) references.delete(key);
                    }
                    sweepAt = Math.max(128,references.size*2);
                }
                const element = new WebElement(token);
                references.set(token,weak ? new WeakRef(element) : element);
                return element;
            }
            const document={
                    defaultView,
                    hasFocus:()=>windowState()?.focused ?? null,
                    get hidden(){
                        const w=windowState();
                        if(!w)return null;
                        if(w.visible===false||w.minimized===true)return true;
                        return w.visible==null||w.minimized==null?null:false
                    },
                    get visibilityState(){const h=this.hidden;return h==null?null:h?"hidden":"visible"},
                    querySelector: first => reference(web("0",{first})?.[0]),
                    querySelectorAll: all => (web("0",{all}) || []).map(reference),
                    getElementById: byId => reference(web("0",{byId})?.[0]),
                    get activeElement(){return reference(web("0","active")?.[0])}
            };
            return {
                takeWebError: () => live ? call("takeWebError") : null,
                document,
                getComputedStyle: el => web(el.token,"style"),
                watchHost: watch,
                takeResult: ticket => live ? call("takeResult", ticket) : null,
                get platform(){return call("env").platform}, get arch(){return call("env").arch},
                get family(){return call("env").family}, get debug(){return call("env").debug},
                windowInfo: () => live ? call("windowInfo") : null,
                windowState,
                queryWindow: () => send("queryWindow"),
                requestClose: () => send("requestClose"),
                resolveClose: (id,allow) => send("resolveClose",id,allow),
                guardClose: guard => send("guardClose",guard),
                openWindow: options => live ? call("openWindow",JSON.stringify(options)) : null,
                takeWindowEvents: () => live ? call("takeWindowEvents") : [],
                postWindow: (id,text) => send("postWindow",id,text),
                currentWindow: op => send("window", JSON.stringify(op)),
                navigator:Object.freeze({clipboard:Object.freeze({
                    readText:()=>clipboardText("readText"),
                    writeText:text=>clipboardText("writeText",String(text))
                })}),
                viewport: () => live ? call("viewport") : null,
                delay: (fn,ms) => timer(fn,ms,false), once: (fn,ms) => timer(fn,ms,false),
                debounce: (key,fn,ms) => schedule(key,fn,ms,false),
                throttle: (key,fn,ms) => schedule(key,fn,ms,true),
                cancel: key => { if (typeof key==="string") {clear(keyed.get(key)); keyed.delete(key);} else clearPublic(key); },
                setTimeout: (fn, ms) => timer(fn, ms, false),
                setInterval: (fn, ms) => timer(fn, ms, true),
                clearTimeout: clearPublic,
                clearInterval: clearPublic
            };
        }
    };
}
