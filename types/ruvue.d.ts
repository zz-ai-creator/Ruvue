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
  export function clipboard(command: "read" | {write: string}): boolean
  export function takeClipboard(): {Ok: string | null} | {Err: string} | null
  export interface Viewport {
    logical: Pair
    physical: Pair
    dark: boolean
    reducedMotion: boolean
    mounted: number
  }
  export function viewport(): Viewport | null
  export interface ElementSnapshot {
    instance: number
    drawing: boolean
    canvas: boolean
    editor: boolean
    bounds: [number, number, number, number] | null
    focused: boolean
    disabled: boolean
    hidden: boolean
    selection: Pair | null
    composing: boolean
    readOnly: boolean
    horizontal: Pair | null
    hovered: boolean
    pressed: boolean
    invalid: boolean
    caret: [number,number,number] | null
    scroll: Pair | null
  }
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
  export type Action =
    "focus"
    | {scroll: Pair}
    | {select: Pair}
    | "selectAll"
    | {insert: string}
    | "undo"
    | "redo"
    | "backspace"
    | "delete"
    | "home"
    | "end"
    | "left"
    | "right"
    | "up"
    | "down"
    | {pick: Pair}
    | "firstFocus"
    | {scrollBy: Pair}
    | {smooth: [Pair,number]}
    | "stopScroll"
    | "top"
    | "bottom"
    | "reveal"
    | {local: Pair}
    | {measure: number | null}
    | "extendLeft"
    | "extendRight"
    | "extendUp"
    | "extendDown"
    | "extendHome"
    | "extendEnd"
    | {type: string}
    | {placeCaret: [Pair,boolean]}
    | "copy"
    | "cut"
    | "paste"
    | "selected"
    | {selectText: Pair}
    | "clearSelection"
    | "selectionText"
    | {announce: [string,boolean]}
    | {listen: Listener}
    | {canvas: Paint[]}
    | {drawing: Draw[]}
    | {motion: Motion}
    | {collection: Collection}
    | {profile: boolean}
    | "report"
    | "nextFrame"
  export type Reply = {status:"applied"|"unchanged"|"rejected"|"cancelled"|"unsupported"}
    | {status:"point",value:Pair} | {status:"metrics",value:[number,number,number]}
    | {status:"text",value:string} | {status:"data",value:HostData}
  export interface LayoutRect {
    x: number; y: number; width: number; height: number
    top: number; right: number; bottom: number; left: number
  }
  export interface LayoutObservation {
    rect: LayoutRect; intersectionRect: LayoutRect
    intersectionRatio: number; isIntersecting: boolean
  }
  export interface SyntheticEventInit { type: string; bubbles?: boolean; cancelable?: boolean }
  export interface SyntheticEvent {
    readonly type: string; readonly target: ElementRef; readonly currentTarget: ElementRef | null
    readonly isTrusted: false; readonly eventPhase: number; readonly defaultPrevented: boolean
    readonly bubbles: boolean; readonly cancelable: boolean
    preventDefault(): void
    stopPropagation(): void
    stopImmediatePropagation(): void
  }
  export type SyntheticListener = (this: ElementRef, event: SyntheticEvent) => void
  export interface SyntheticTarget {
    addEventListener(type: string, callback: SyntheticListener, options?: boolean | {capture?: boolean; passive?: boolean; once?: boolean}): void
    removeEventListener(type: string, callback: SyntheticListener, options?: boolean | {capture?: boolean}): void
    dispatchEvent(init: SyntheticEventInit): boolean
  }
  export interface ElementRef {
    /** Worker-local dispatch only. Real input uses template listeners. */
    readonly syntheticEvents: SyntheticTarget
    classListSnapshot(): string[] | null
    styleSnapshot(): { opacity: number; zIndex: number } | null
    watchLayout(update: (value: LayoutObservation | null) => void, ms: number): () => void
    observeLayout(): LayoutObservation | null
    queueAnimation(animation: Animation): string | null
    queueMotion(motion: Motion): string | null
    querySelector(selector: string): ElementRef | null
    querySelectorAll(selector: string): ElementRef[]
    closest(selector: string): ElementRef | null
    matches(selector: string): boolean
    readonly parentElement: ElementRef | null
    layoutRect(): LayoutRect | null
    readonly token: string
    /** Returns a ticket for takeResult, or null if not queued. */
    queueFocus(): string | null
    queueScrollTo(x: number, y: number): string | null
    queueScrollBy(x: number, y: number): string | null
    queueSelection(anchor: number, focus: number): string | null
    snapshot(): ElementSnapshot | null
    children(id:string): ElementRef[]
    request(action:Action): string | null
  }
  /** Latest published mounts. Selectors support ASCII tag, *, #id, .class, [id], space, > and comma. */
  export interface MountedDocument {
    readonly activeElement: ElementRef | null
    getElementById(id: string): ElementRef | null
    querySelector(selector: string): ElementRef | null
    querySelectorAll(selector: string): ElementRef[]
  }
  export const mountedDocument: MountedDocument
  export function elements(id:string): ElementRef[]
  export function takeResult(ticket:string): Reply | null
  export function watchHost<T>(read:()=>T,update:(value:T)=>void,ms:number):()=>void
  export function revision(): number
  export function element(id: string): {
    snapshot(): ElementSnapshot | null
    act(action: Action): boolean
    pick(): {point: Pair, shape: string | null} | null
  }
}
declare module "ruvue/timers" {
  type Callback = () => void
  export function setTimeout(fn: Callback, ms: number): number
  export function setInterval(fn: Callback, ms: number): number
  export function clearTimeout(id: number): void
  export function clearInterval(id: number): void
  export function delay(fn: Callback, ms: number): number
  export function once(fn: Callback, ms: number): number
  export function debounce(key: string, fn: Callback, ms: number): boolean
  export function throttle(key: string, fn: Callback, ms: number): boolean
  export function cancel(key: string | number): void
}
