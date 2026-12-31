/// <reference path="./dispatch.d.ts" />
/** Built-in modules for .rv setup scripts. No JavaScript package is needed. */
declare module "ruvue/host" {
  export const platform: string, arch: string, family: string, debug: boolean
  type Pair = [number, number]
  export type WindowCommand =
    | "restore" | "focus" | "close" | "drag" | "redraw"
    | {title: string} | {minimize: boolean} | {maximize: boolean}
    | {visible: boolean} | {fullscreen: boolean} | {decorations: boolean}
    | {resizable: boolean} | {resize: Pair} | {limits: [Pair | null, Pair | null]}
    | {monitor: [number, Pair]} | {updateInterval: number}
  /** Queue acceptance only. */
  export function currentWindow(command: WindowCommand): boolean
  export interface OpenWindow { title: string; size: Pair; owned?: boolean; modal?: boolean; data?: string }
  export interface WindowInfo {
    id: string; opener: string | null; owned: boolean; modal: boolean; data: string
    desktopEvents: boolean; pendingClose: string | null
  }
  export interface Monitor { name: string | null; position: Pair; size: Pair; scale: number; primary: boolean }
  export interface WindowSnapshot {
    index: number; owner: number | null; modal: boolean; blocked: boolean; focused: boolean
    maximized: boolean; fullscreen: boolean; visible: boolean | null; minimized: boolean | null
    dark: boolean | null; position: Pair | null; size: Pair; scale: number
    currentMonitor: number | null; monitors: Monitor[]
  }
  export type WindowEvent = {kind:"ready"|"opened"|"changed"|"snapshot"}
    | {kind:"childReady"|"childClosed"|"openFailed"; id:string}
    | {kind:"closeRequested"; request:string}
    | {kind:"message"; from:string; body:string}
  export function windowInfo(): WindowInfo | null
  export function windowState(): WindowSnapshot | null
  export function queryWindow(): boolean
  export function takeWindowEvents(): WindowEvent[]
  export function openWindow(options: OpenWindow): string | null
  export function postWindow(id: string, text: string): boolean
  export function requestClose(): boolean
  export function guardClose(enabled: boolean): boolean
  export function resolveClose(request: string, allow: boolean): boolean
  export const navigator:{readonly clipboard:{readText():Promise<string>,writeText(text:string):Promise<void>}}
  export interface Viewport {
    logical: Pair
    physical: Pair
    scale: number
    dark: boolean
    reducedMotion: boolean
    mounted: number
  }
  export function viewport(): Viewport | null
  type Rect = [number,number,number,number]
  export interface Chord { key:string; physical?:boolean; ctrl?:boolean; alt?:boolean; shift?:boolean; meta?:boolean; repeat?:boolean }
  export type Listener = {shortcut:Chord} | {unlisten:string} | "clearShortcuts" | "gesture" | "contact"
    | {touch:Pair} | {dragSource:string|null} | {drop:boolean} | "events"
  export type Paint = "save" | "restore" | "begin" | "close" | "fill" | "stroke" | "clip"
    | {translate:Pair} | {scale:Pair} | {rotate:number} | {alpha:number}
    | {fillColor:Rect} | {strokeColor:Rect} | {lineWidth:number}
    | {fillRect:Rect} | {strokeRect:Rect} | {clearRect:Rect} | {rect:Rect}
    | {move:Pair} | {line:Pair} | {arc:[Pair,number,number,number,boolean]}
    | {quadratic:[Pair,Pair]} | {cubic:[Pair,Pair,Pair]}
    | {fillText:[string,Pair]} | {strokeText:[string,Pair]}
  export type Draw = {rect:[number,Rect,number]} | {polygon:[number,Pair[],number]} | {remove:number}
    | "clear" | {pan:Pair} | {zoomAt:[Pair,number]} | {project:Pair} | {unproject:Pair}
    | {hit:Pair} | {export:[Rect,number]}
  export interface Keyframe {offset:number; easing?:Rect; opacity?:number; translate?:Pair; rotate?:number; scale?:Pair}
  export interface Animation {duration:number; delay?:number; iterations?:number; alternate?:boolean;
    reverse?:boolean; fill?:"none"|"forwards"|"backwards"|"both"; frames:Keyframe[]}
  export type Motion = {play:Animation} | {update:Animation} | "sample" | "presented" | "pause" | "resume" | "cancel" | "freeze"
  export interface MotionSample {phase:"Before"|"Active"|"After"; elapsedMs:number; values:Partial<Pick<Keyframe,"opacity"|"translate"|"rotate"|"scale">>}
  export interface InputEvent {kind:string; phase?:string; point?:Pair; text?:string|null; chord?:Chord; pressure?:number|null; tilt?:Pair|null; device?:string; id?:string; delta?:Pair; center?:Pair; pan?:Pair; scale?:number; radians?:number}
  export interface DrawingExport {size:Pair; png:number[]}
  export interface Submission {paths?:number; bitmap?:boolean; vectorTiles?:number; bitmapTiles?:number}
  export interface DrawingResult {submission:Submission|null; count:number; results:(number|null|Pair|DrawingExport)[]}
  export type Collection =
    | {rows:[number,number,string][]} | {measureRows:[number,number][]} | {row:number} | {seek:number} | {seekIndex:number}
    | {grid:{name:string,size:Pair,tracks:Pair}} | {mergedGrid:{name:string,size:Pair,tracks:Pair,merges:[Pair,Pair][]}} | {cells:[Pair,string][]} | {freeze:Pair}
    | {resize:[number,number,number]} | {select:[Pair,Pair]|null} | {reveal:Pair} | {cell:Pair} | {hit:Pair}
  export interface FrameReport {
    frame:number; requests:number; failures:number; mounted:number; resources:{textEntries:Pair; softwareBytes:number; pendingImages:boolean}
    layoutPasses:number; collected:number; ns:{layout:number;compute:number;collect:number;paint:number;textPaint:number;present:number|null}
  }
  export type HostData = FrameReport | {key:number,index:number,offset:number,height:number,mounted:boolean}
    | {address:Pair,label:string,mounted:boolean,selection:[Pair,Pair]|null,frozen:Pair,tracks:Pair}
    | {hit:Pair|null} | MotionSample | InputEvent[] | DrawingResult | {frame:number}
  export type CanvasStep = Extract<Paint, "begin" | "close" | "fill" | "stroke"
    | {fillRect:Rect} | {strokeRect:Rect} | {clearRect:Rect} | {rect:Rect}
    | {move:Pair} | {line:Pair} | {translate:Pair} | {scale:Pair} | {rotate:number}>
  export interface NativeElement {
    submitCanvas(commands: readonly CanvasStep[]): boolean
    announce(value: [string,boolean]): string | null
    canvas(value: Paint[]): string | null
    collection(value: Collection): string | null
    copy(): string | null
    cut(): string | null
    drawing(value: Draw[]): string | null
    listen(value: Listener): string | null
    measure(value: number | null): string | null
    motion(value: Motion): string | null
    nextFrame(): string | null
    paste(): string | null
    pick(value: Pair): string | null
    profile(value: boolean): string | null
    report(): string | null
  }
  export type Reply = {status:"applied"|"unchanged"|"rejected"|"cancelled"|"unsupported"}
    | {status:"pick",value:{point:Pair,shape:string|null}}
    | {status:"point",value:Pair} | {status:"metrics",value:[number,number,number]}
    | {status:"text",value:string} | {status:"data",value:HostData}
  export interface DOMPoint {x:number;y:number;z:number;w:number;matrixTransform(matrix?:MatrixInit):DOMPoint;toJSON():PointValues}
  type PointValues=Pick<DOMPoint,"x"|"y"|"z"|"w">
  type MatrixInit=Partial<Pick<DOMMatrix,"a"|"b"|"c"|"d"|"e"|"f">>
  export interface DOMMatrix extends DOMMatrixReadOnly {
    a:number;b:number;c:number;d:number;e:number;f:number
    multiplySelf(other?:MatrixInit):this
    preMultiplySelf(other?:MatrixInit):this
    translateSelf(x?:number,y?:number):this
    scaleSelf(x?:number,y?:number,z?:1,ox?:number,oy?:number,oz?:0):this
    rotateSelf(degrees?:number):this
    skewXSelf(degrees?:number):this
    skewYSelf(degrees?:number):this
    invertSelf():this
  }
  export interface DOMMatrixReadOnly {
    readonly a:number;readonly b:number;readonly c:number;readonly d:number;readonly e:number;readonly f:number
    readonly m11:number;readonly m12:number;readonly m13:number;readonly m14:number;readonly m21:number;readonly m22:number;readonly m23:number;readonly m24:number;readonly m31:number;readonly m32:number;readonly m33:number;readonly m34:number;readonly m41:number;readonly m42:number;readonly m43:number;readonly m44:number
    readonly is2D:true;readonly isIdentity:boolean
    multiply(other?:MatrixInit):DOMMatrix
    translate(x?:number,y?:number):DOMMatrix
    scale(x?:number,y?:number,z?:1,ox?:number,oy?:number,oz?:0):DOMMatrix
    flipX():DOMMatrix
    flipY():DOMMatrix
    skewX(degrees?:number):DOMMatrix
    skewY(degrees?:number):DOMMatrix
    rotate(degrees?:number):DOMMatrix
    inverse():DOMMatrix
    toFloat32Array():Float32Array
    toFloat64Array():Float64Array
    transformPoint(point?:Partial<PointValues>):DOMPoint}
  export type DOMPointReadOnly=Readonly<DOMPoint>
  export type DOMRectReadOnly=Readonly<DOMRect>
  export interface DOMRect {
    x: number; y: number; width: number; height: number
    readonly top: number; readonly right: number; readonly bottom: number; readonly left: number
    toJSON():Omit<DOMRect,"toJSON">
  }
  interface Queries {
    querySelector(selector:string): WebElement | null
    querySelectorAll(selector:string): NodeList
  }
  type TargetEvent<T,K extends string,D = {}> = Omit<Event,"type"|"target"|"currentTarget"|"composedPath"> & {
    readonly type:K
    readonly target:T
    readonly currentTarget:T|null
    composedPath():T extends Document ? EventTarget[] : T[]
  } & Readonly<D>
  type TargetListener<T,E> = ((this:T,event:E)=>void)|{handleEvent(event:E):void}|null
  type ListenerOptions = boolean|{capture?:boolean,once?:boolean,passive?:boolean,signal?:AbortSignal}
  type RemovalOptions = boolean|{capture?:boolean}
  export type AbortEvent = TargetEvent<AbortSignal,"abort">
  interface DOMExceptionConstants {
    readonly INDEX_SIZE_ERR:1
    readonly DOMSTRING_SIZE_ERR:2
    readonly HIERARCHY_REQUEST_ERR:3
    readonly WRONG_DOCUMENT_ERR:4
    readonly INVALID_CHARACTER_ERR:5
    readonly NO_DATA_ALLOWED_ERR:6
    readonly NO_MODIFICATION_ALLOWED_ERR:7
    readonly NOT_FOUND_ERR:8
    readonly NOT_SUPPORTED_ERR:9
    readonly INUSE_ATTRIBUTE_ERR:10
    readonly INVALID_STATE_ERR:11
    readonly SYNTAX_ERR:12
    readonly INVALID_MODIFICATION_ERR:13
    readonly NAMESPACE_ERR:14
    readonly INVALID_ACCESS_ERR:15
    readonly VALIDATION_ERR:16
    readonly TYPE_MISMATCH_ERR:17
    readonly SECURITY_ERR:18
    readonly NETWORK_ERR:19
    readonly ABORT_ERR:20
    readonly URL_MISMATCH_ERR:21
    readonly QUOTA_EXCEEDED_ERR:22
    readonly TIMEOUT_ERR:23
    readonly INVALID_NODE_TYPE_ERR:24
    readonly DATA_CLONE_ERR:25
  }
  export interface DOMException extends Error, DOMExceptionConstants {
    readonly name:string
    readonly message:string
    readonly code:number
  }
  export interface AbortSignal {
    readonly aborted:boolean; readonly reason:unknown; throwIfAborted():void
    dispatchEvent(event:Event):boolean
    onabort:((event:AbortEvent)=>void)|null
    addEventListener(type:"abort",fn:TargetListener<AbortSignal,AbortEvent>,options?:ListenerOptions):void
    removeEventListener(type:"abort",fn:TargetListener<AbortSignal,AbortEvent>,options?:RemovalOptions):void
    addEventListener<N extends string>(type:N,fn:TargetListener<this,TargetEvent<this,N>>,options?:ListenerOptions):void
    removeEventListener<N extends string>(type:N,fn:TargetListener<this,TargetEvent<this,N>>,options?:RemovalOptions):void
    addEventListener(type:string,fn:TargetListener<EventTarget,Event>,options?:ListenerOptions):void
    removeEventListener(type:string,fn:TargetListener<EventTarget,Event>,options?:RemovalOptions):void
  }
  export interface AbortController { readonly signal:AbortSignal, abort(reason?:unknown):void }
  export type EventListener = (this:WebElement, event:PlatformEvent<keyof import("./events").NativeEventMap>)=>void
  export interface LiveCollection<T> extends Iterable<T> {
    readonly length:number
    readonly [index:number]:T | undefined
    item(index:number):T | null
  }
  export interface ResizeSize {readonly inlineSize:number,readonly blockSize:number}
  export interface ResizeEntry {
    target:WebElement
    borderBoxSize:ResizeSize[]
    contentRect?:DOMRect
    contentBoxSize?:ResizeSize[]
    devicePixelContentBoxSize?:ResizeSize[]
  }
  export interface ResizeObserver extends LayoutObserver {
    observe(target:WebElement,options?:{box?:"content-box"|"border-box"|"device-pixel-content-box"}):void
  }
  export interface LayoutObserver {
    observe(target:WebElement):void
    unobserve(target:WebElement):void
    disconnect():void
  }
  export interface NodeList extends LiveCollection<WebElement>{
    keys():IterableIterator<number>
    values():IterableIterator<WebElement>
    entries():IterableIterator<[number,WebElement]>
    forEach(fn:(value:WebElement,index:number,nodes:NodeList)=>void,thisArg?:unknown):void
  }
  export interface ImageData {readonly width:number;readonly height:number;readonly data:Uint8ClampedArray}
  export interface TextMetrics {width:number;fontBoundingBoxAscent:number;fontBoundingBoxDescent:number;actualBoundingBoxLeft:number;actualBoundingBoxRight:number;actualBoundingBoxAscent:number;actualBoundingBoxDescent:number}
  export interface Path2D {
    rect(x:number,y:number,width:number,height:number):boolean
    moveTo(x:number,y:number):boolean
    lineTo(x:number,y:number):boolean
    quadraticCurveTo(x:number,y:number,u:number,v:number):boolean
    bezierCurveTo(x:number,y:number,u:number,v:number,a:number,b:number):boolean
    closePath():boolean
  }
  export interface CanvasGradient {addColorStop(offset:number,color:string):void}
  export interface CanvasBlob {readonly type:string;readonly size:number;arrayBuffer():Promise<ArrayBuffer>;bytes():Promise<Uint8Array>}
  export type ScrollAlignment="start"|"center"|"end"|"nearest"
  export interface CanvasRenderingContext2D {
    get textAlign():"left"|"center"|"right"|null
    set textAlign(value:"left"|"center"|"right")
    get textBaseline():"top"|"middle"|"alphabetic"|"bottom"|null
    set textBaseline(value:"top"|"middle"|"alphabetic"|"bottom")
    get font():string|null
    set font(value:string)
    createLinearGradient(x:number,y:number,u:number,v:number):CanvasGradient|null
    createRadialGradient(x:number,y:number,r:number,u:number,v:number,s:number):CanvasGradient|null
    createConicGradient(angle:number,x:number,y:number):CanvasGradient|null
    measureText(text:string):TextMetrics|null
    isPointInPath(x:number,y:number,rule?:"evenodd"|"nonzero"):boolean
    isPointInStroke(x:number,y:number):boolean
    getTransform():DOMMatrix|null
    getLineDash():number[]|null
    get lineCap():"butt"|"round"|"square"|null
    set lineCap(value:"butt"|"round"|"square")
    get lineJoin():"miter"|"round"|"bevel"|null
    set lineJoin(value:"miter"|"round"|"bevel")
    get globalCompositeOperation():"source-over"|"multiply"|"screen"|"darken"|"lighten"|"difference"|"exclusion"|null
    set globalCompositeOperation(value:"source-over"|"multiply"|"screen"|"darken"|"lighten"|"difference"|"exclusion")
    get imageSmoothingEnabled():boolean|null
    set imageSmoothingEnabled(value:boolean)
    get miterLimit():number|null
    set miterLimit(value:number)
    get shadowBlur():number|null
    set shadowBlur(value:number)
    get shadowOffsetX():number|null
    set shadowOffsetX(value:number)
    get shadowOffsetY():number|null
    set shadowOffsetY(value:number)
    get shadowColor():string|null
    set shadowColor(value:string)
    get lineDashOffset():number|null
    set lineDashOffset(offset:number)
    createImageData(width:number,height:number):ImageData|null
    createImageData(image:ImageData):ImageData|null
    getImageData(x:number,y:number,width:number,height:number):ImageData|null
    putImageData(data:ImageData,x:number,y:number):boolean
    drawImage(canvas:WebElement,x:number,y:number):boolean
    drawImage(canvas:WebElement,x:number,y:number,width:number,height:number):boolean
    drawImage(canvas:WebElement,sx:number,sy:number,sw:number,sh:number,x:number,y:number,width:number,height:number):boolean
    readonly canvas:WebElement
    get fillStyle():string|CanvasGradient|null
    set fillStyle(value:string|CanvasGradient)
    get strokeStyle():string|CanvasGradient|null
    set strokeStyle(value:string|CanvasGradient)
    get lineWidth():number|null
    set lineWidth(value:number)
    get globalAlpha():number|null
    set globalAlpha(value:number)
    arc(x:number,y:number,radius:number,start:number,end:number,ccw?:boolean):boolean
    quadraticCurveTo(u:number,v:number,x:number,y:number):boolean
    reset():boolean
    resetTransform():boolean
    setTransform(matrix?:MatrixInit):boolean
    setTransform(a:number,b:number,c:number,d:number,e:number,f:number):boolean
    transform(a:number,b:number,c:number,d:number,e:number,f:number):boolean
    setLineDash(segments:readonly number[]):boolean
    arcTo(x:number,y:number,u:number,v:number,r:number):boolean
    ellipse(x:number,y:number,rx:number,ry:number,rotation:number,start:number,end:number,ccw?:boolean):boolean
    roundRect(x:number,y:number,w:number,h:number,radii?:number|readonly number[]):boolean
    bezierCurveTo(a:number,b:number,c:number,d:number,x:number,y:number):boolean
    fillText(text:string,x:number,y:number):boolean
    strokeText(text:string,x:number,y:number):boolean
    save():boolean
    restore():boolean
    beginPath():boolean
    closePath():boolean
    fill(path:Path2D,rule?:"nonzero"|"evenodd"):boolean
    fill(rule?:"nonzero"|"evenodd"):boolean
    stroke(path?:Path2D):boolean
    clip(path:Path2D,rule?:"nonzero"|"evenodd"):boolean
    clip(rule?:"nonzero"|"evenodd"):boolean
    fillRect(x:number,y:number,width:number,height:number):boolean
    strokeRect(x:number,y:number,width:number,height:number):boolean
    clearRect(x:number,y:number,width:number,height:number):boolean
    rect(x:number,y:number,width:number,height:number):boolean
    moveTo(x:number,y:number):boolean
    lineTo(x:number,y:number):boolean
    translate(x:number,y:number):boolean
    scale(x:number,y:number):boolean
    rotate(radians:number):boolean
  }
  export interface ScrollOptions {left?:number,top?:number,behavior?:"auto"|"instant"|"smooth"}
  export interface WebElement extends Queries {
    toDataURL(type?:string,quality?:number):string|null
    toBlob(callback:(blob:CanvasBlob|null)=>void,type?:string,quality?:number):void
    getContext(type:"2d"):CanvasRenderingContext2D|null
    /** Passive delivery after UI dispatch. */
    animate(frames:readonly {opacity:number}[],duration:number):{readonly currentTime:number|null,readonly playState:"running"|"paused"|null,pause():boolean,play():boolean,cancel():boolean}|null
    readonly native: NativeElement
    readonly isConnected:boolean
    readonly parentElement:WebElement | null
    readonly classList:LiveCollection<string> & {contains(name:string):boolean,readonly value:string,keys():IterableIterator<number>,values():IterableIterator<string>,entries():IterableIterator<[number,string]>,forEach(fn:(value:string,index:number,list:WebElement["classList"])=>void,thisArg?:unknown):void}
    readonly children:LiveCollection<WebElement> & {namedItem(name:string):WebElement|null}
    readonly childElementCount:number
    readonly firstElementChild:WebElement|null
    readonly lastElementChild:WebElement|null
    readonly previousElementSibling:WebElement|null
    readonly nextElementSibling:WebElement|null
    readonly ownerDocument:Document
    isSameNode(node:WebElement|null):boolean
    contains(node:WebElement|null):boolean
    readonly nodeType:1
    readonly textContent:string
    readonly localName:string|null
    readonly tagName:string|null
    readonly nodeName:string|null
    getAttribute(name:string):string|null
    hasAttribute(name:string):boolean
    readonly id:string
    readonly className:string
    readonly type:string
    readonly checked:boolean|null
    readonly indeterminate:boolean|null
    readonly required:boolean
    readonly disabled:boolean
    readonly placeholder:string|null
    readonly value:string|null
    readonly textLength:number|null
    readonly selectionDirection:"forward"|"backward"|"none"|null
    readonly readOnly:boolean
    readonly selectionStart:number | null
    readonly selectionEnd:number | null
    readonly selectedText:string | null
    setPointerCapture(id:number):boolean
    hasPointerCapture(id:number):boolean
    releasePointerCapture(id:number):boolean
    readonly scrollWidth:number|null
    readonly scrollHeight:number|null
    readonly offsetWidth:number|null
    readonly offsetHeight:number|null
    get scrollTop():number | null
    set scrollTop(value:number)
    get scrollLeft():number | null
    set scrollLeft(value:number)
    matches(selector:string):boolean
    closest(selector:string):WebElement | null
    overlayGeometry():{side:"top"|"right"|"bottom"|"left"; anchor:DOMRect; bounds:DOMRect} | null
    selectedOverlayCandidate():{index:number; side:"top"|"right"|"bottom"|"left"; align:"min"|"center"|"max"} | null
    getBoundingClientRect():DOMRect | null
    focus():boolean
    blur():boolean
    scrollTo(x:number,y:number):boolean
    scrollTo(options:ScrollOptions):boolean
    scrollBy(x:number,y:number):boolean
    scrollBy(options:ScrollOptions):boolean
    scrollIntoView(options?:boolean|{block?:ScrollAlignment,inline?:ScrollAlignment,behavior?:"auto"|"instant"|"smooth"}):boolean
    select():boolean
    setSelectionRange(start:number,end:number,direction?:"forward"|"backward"|"none"):boolean
    insertText(text:string):boolean
    undo():boolean
  }
  export interface PerformanceEntry {name:string,entryType:"mark"|"measure",startTime:number,duration:number,detail:unknown}
  export interface PerformanceObserver {
    observe(options:{entryTypes:("mark"|"measure")[]}):void
    takeRecords():PerformanceEntry[]
    disconnect():void
  }
  export interface IntersectionEntry {time:number,rootBounds:DOMRect,target:WebElement,boundingClientRect:DOMRect|null,intersectionRect:DOMRect,intersectionRatio:number,isIntersecting:boolean}
  export interface IntersectionObserver extends LayoutObserver {readonly root:WebElement|null,readonly rootMargin:string,readonly thresholds:readonly number[],takeRecords():IntersectionEntry[]}
  export interface Performance {
    now():number
    readonly timeOrigin:number
    mark(name:string,options?:{detail:unknown}):PerformanceEntry|null
    measure(name:string,start?:string,end?:string):PerformanceEntry|null
    clearMarks(name?:string):void
    clearMeasures(name?:string):void
    getEntries():PerformanceEntry[]
    getEntriesByName(name:string,type?:string):PerformanceEntry[]
    getEntriesByType(type:string):PerformanceEntry[]
  }
  type EnvironmentEvent<T> = Omit<Event,"target"|"currentTarget"|"composedPath"> & {
    readonly target:EventTarget
    readonly currentTarget:T|null
    composedPath():EventTarget[]
  }
  interface EnvironmentEvents<K extends string,D = {},P extends keyof PlatformMap = never>{
    dispatchEvent(event:Event):boolean
    addEventListener<N extends K>(type:N,fn:TargetListener<this,TargetEvent<this,N,D>>,options?:ListenerOptions):void
    removeEventListener<N extends K>(type:N,fn:TargetListener<this,TargetEvent<this,N,D>>,options?:RemovalOptions):void
    addEventListener<N extends P>(type:N,fn:TargetListener<this,PlatformEvent<N,this & EventTarget,EventTarget>>,options?:ListenerOptions):void
    removeEventListener<N extends P>(type:N,fn:TargetListener<this,PlatformEvent<N,this & EventTarget,EventTarget>>,options?:RemovalOptions):void
    addEventListener(type:string,fn:TargetListener<this,EnvironmentEvent<this>>,options?:ListenerOptions):void
    removeEventListener(type:string,fn:TargetListener<this,EnvironmentEvent<this>>,options?:RemovalOptions):void
    addEventListener(type:string,fn:TargetListener<EventTarget,Event>,options?:ListenerOptions):void
    removeEventListener(type:string,fn:TargetListener<EventTarget,Event>,options?:RemovalOptions):void
  }
  export interface MediaQueryList extends EnvironmentEvents<"change",{matches:boolean,media:string}>{
    readonly media:string
    readonly matches:boolean|null
  }
  export interface Document extends Queries,EnvironmentEvents<"visibilitychange",{},keyof PlatformMap> {
    readonly defaultView:EventConstructors & EnvironmentEvents<"resize",{},keyof PlatformMap> &
      Pick<typeof import("ruvue/timers"),"setTimeout"|"clearTimeout"|"setInterval"|"clearInterval"> & {
      readonly getComputedStyle:typeof getComputedStyle
      readonly document:Document
      readonly window:Document["defaultView"]
      readonly self:Document["defaultView"]
      Path2D:new()=>Path2D
      DOMRectReadOnly:{new(x?:number,y?:number,width?:number,height?:number):DOMRectReadOnly;fromRect(rect?:Partial<Pick<DOMRect,"x"|"y"|"width"|"height">>):DOMRectReadOnly}
      DOMPointReadOnly:{new(x?:number,y?:number,z?:number,w?:number):DOMPointReadOnly;fromPoint(point?:Partial<PointValues>):DOMPointReadOnly}
      DOMPoint:{new(x?:number,y?:number,z?:number,w?:number):DOMPoint;fromPoint(point?:Partial<PointValues>):DOMPoint}
      DOMMatrixReadOnly:{new(init?:readonly [number,number,number,number,number,number]):DOMMatrixReadOnly;fromMatrix(matrix?:MatrixInit):DOMMatrixReadOnly}
      DOMMatrix:{new(init?:readonly [number,number,number,number,number,number]):DOMMatrix;fromMatrix(matrix?:MatrixInit):DOMMatrix}
      DOMRect:{new(x?:number,y?:number,width?:number,height?:number):DOMRect;fromRect(rect?:Partial<Pick<DOMRect,"x"|"y"|"width"|"height">>):DOMRect}
      AbortSignal:{readonly prototype:AbortSignal;[Symbol.hasInstance](value:unknown):boolean;abort(reason?:unknown):AbortSignal;timeout(ms:number):AbortSignal;any(signals:Iterable<AbortSignal>):AbortSignal}
      DOMException:DOMExceptionConstants & {new(message?:string,name?:string):DOMException; readonly prototype:DOMException}
      AbortController:new()=>AbortController
      PerformanceObserver:{readonly supportedEntryTypes:readonly ("mark"|"measure")[];new(fn:(entries:Pick<Performance,"getEntries"|"getEntriesByName"|"getEntriesByType">,observer:PerformanceObserver)=>void):PerformanceObserver}
      ResizeObserver:new(fn:(entries:ResizeEntry[],observer:ResizeObserver)=>void)=>ResizeObserver
      IntersectionObserver:new(fn:(entries:IntersectionEntry[],observer:IntersectionObserver)=>void,options?:{threshold?:number|number[],rootMargin?:string,root?:WebElement|null})=>IntersectionObserver
      requestAnimationFrame(fn:(time:number)=>void):number|null
      cancelAnimationFrame(id:number):void
      matchMedia(media:string):MediaQueryList|null
      readonly performance:Performance,readonly innerWidth:number|null, readonly innerHeight:number|null, readonly devicePixelRatio:number|null}
    hasFocus():boolean|null
    readonly hidden:boolean|null
    readonly visibilityState:"hidden"|"visible"|null
    readonly activeElement:WebElement | null
    readonly fullscreenElement:WebElement | null
    getElementById(id:string):WebElement | null
  }
  /** Exact Ruvue subset for application code using lib.dom. */
  export type WebGlobals = Omit<Document["defaultView"],"innerWidth"|"innerHeight"|"devicePixelRatio">
  export const document:Document
  export function getComputedStyle(element:WebElement):{opacity:number,zIndex:number,zIndexAuto:boolean} | null
  export function takeWebError():"callbackException"|"queueFull"|"expired"|"disconnected"|"unsupportedEvent"|"listenerLimit"|"unsupportedMedia"|"frameLimit"|"resourceLimit"|null
  export function takeResult(ticket:string): Reply | null
}
declare module "ruvue/timers" {
  export function watchHost<T>(read:()=>T,update:(value:T)=>void,ms:number):()=>void
  type Callback = () => void
  export function setTimeout(fn: Callback, ms: number): number
  export function setInterval(fn: Callback, ms: number): number
  export function clearTimeout(id: number): void
  export function clearInterval(id: number): void
  export function debounce(key: string, fn: Callback, ms: number): boolean
  export function throttle(key: string, fn: Callback, ms: number): boolean
  export function cancel(key: string | number): void
}
