/// <reference path="./ruvue.d.ts" />
// Synchronous platform listeners and script-created events.
declare module "ruvue/host" {
  export interface EventInit {
    bubbles?: boolean
    cancelable?: boolean
    composed?: boolean
  }
  interface LocalEventTarget extends EnvironmentEvents<string> {}
  export type EventTarget = LocalEventTarget | WebElement | Document | Document["defaultView"] | MediaQueryList | AbortSignal
  export class Event {
    constructor(type: string, init?: EventInit)
    static readonly NONE: 0
    static readonly CAPTURING_PHASE: 1
    static readonly AT_TARGET: 2
    static readonly BUBBLING_PHASE: 3
    readonly NONE: 0
    readonly CAPTURING_PHASE: 1
    readonly AT_TARGET: 2
    readonly BUBBLING_PHASE: 3
    readonly type: string
    readonly target: EventTarget | null
    readonly srcElement: EventTarget | null
    returnValue: boolean
    initEvent(type: string, bubbles?: boolean, cancelable?: boolean): void
    readonly currentTarget: EventTarget | null
    readonly bubbles: boolean
    readonly cancelable: boolean
    readonly composed: boolean
    readonly defaultPrevented: boolean
    readonly isTrusted: boolean
    readonly timeStamp: number
    readonly eventPhase: 0 | 1 | 2 | 3
    composedPath(): EventTarget[]
    preventDefault(): void
    stopPropagation(): void
    stopImmediatePropagation(): void
  }
  export class CustomEvent<T = null> extends Event {
    constructor(type: string, init?: EventInit & {detail?: T})
    readonly detail: T
  }
  type UIFields = {detail:number,view:Document["defaultView"]|null}
  type Modifiers = {ctrlKey:boolean,shiftKey:boolean,metaKey:boolean,altKey:boolean}
  type MouseFields = UIFields & Modifiers & {
    clientX:number,clientY:number,screenX:number,screenY:number,button:number,buttons:number,
    movementX:number,movementY:number,relatedTarget:EventTarget|null
  }
  type AnimationFields = {elapsedTime:number,pseudoElement:string}
  type EventConstructor<F> = Pick<typeof Event,"NONE"|"CAPTURING_PHASE"|"AT_TARGET"|"BUBBLING_PHASE"> & {
    new(type:string, init?:EventInit & Partial<F>):Event & Readonly<F>
  }
  export interface Touch {
    readonly identifier:number
    readonly target:EventTarget
    readonly clientX:number
    readonly clientY:number
    readonly pageX:number
    readonly pageY:number
    readonly screenX:number
    readonly screenY:number
    readonly radiusX:number
    readonly radiusY:number
    readonly rotationAngle:number
    readonly force:number
  }
  export interface TouchList extends Iterable<Touch> {
    readonly [index:number]:Touch
    readonly length:number
    item(index:number):Touch | null
  }
  type ContactLists<T> = {touches:T,targetTouches:T,changedTouches:T}
  interface EventConstructors {
    readonly Touch:{new(init:Pick<Touch,"identifier"|"target"> & Partial<Touch>):Touch}
    readonly TouchList:{readonly prototype:TouchList}
    readonly TouchEvent:{
      new(type:string, init?:EventInit & Partial<UIFields & Modifiers & ContactLists<Iterable<Touch>>>):
        Event & Readonly<UIFields & Modifiers & ContactLists<TouchList>>
    }
    readonly EventTarget:{
      new():LocalEventTarget
      readonly prototype:{
        addEventListener(this:EventTarget,type:string,fn:TargetListener<EventTarget,Event>,options?:ListenerOptions):void
        removeEventListener(this:EventTarget,type:string,fn:TargetListener<EventTarget,Event>,options?:RemovalOptions):void
        dispatchEvent(this:EventTarget,event:Event):boolean
      }
    }
    readonly Event:typeof Event
    readonly CustomEvent:typeof CustomEvent
    readonly MediaQueryListEvent:EventConstructor<{media:string,matches:boolean}>
    readonly UIEvent:EventConstructor<UIFields>
    readonly MouseEvent:EventConstructor<MouseFields>
    readonly PointerEvent:EventConstructor<MouseFields & {
      pointerId:number,width:number,height:number,pressure:number,pointerType:string,isPrimary:boolean
    }>
    readonly WheelEvent:EventConstructor<MouseFields & {deltaX:number,deltaY:number,deltaZ:number,deltaMode:number}>
    readonly DragEvent:EventConstructor<MouseFields & {dataTransfer:DataTransfer|null}>
    readonly KeyboardEvent:EventConstructor<UIFields & Modifiers & {
      key:string,code:string,location:number,repeat:boolean,isComposing:boolean
    }>
    readonly InputEvent:EventConstructor<UIFields & {
      data:string|null,inputType:string,isComposing:boolean,dataTransfer:DataTransfer|null
    }>
    readonly FocusEvent:EventConstructor<UIFields & {relatedTarget:EventTarget|null}>
    readonly CompositionEvent:EventConstructor<UIFields & {data:string}>
    readonly ClipboardEvent:EventConstructor<{clipboardData:DataTransfer|null}>
    readonly SubmitEvent:EventConstructor<{submitter:WebElement|null}>
    readonly ToggleEvent:EventConstructor<{oldState:string,newState:string,source:WebElement|null}>
    readonly TransitionEvent:EventConstructor<AnimationFields & {propertyName:string}>
    readonly AnimationEvent:EventConstructor<AnimationFields & {animationName:string}>
    readonly FormDataEvent:new(type:string,init:EventInit & {formData:FormData})=>Event & {readonly formData:FormData}
  }
  type ScriptType<K extends string> = K extends keyof import("./events").NativeEventMap ? never : K
  type PlatformMap = import("./events").NativeEventMap
  type ProjectedFields<T, Keys> = T extends unknown ? Pick<T, Extract<Keys, keyof T>> : never
  export type PlatformEvent<K extends keyof PlatformMap, Current extends EventTarget = WebElement, Target extends EventTarget = WebElement> = Event & {
    readonly type: K
    readonly target: Target
    readonly currentTarget: Current | null
  } & ProjectedFields<PlatformMap[K], import("./events").ProjectedEventKeys[K]>
  export interface WebElement {
    click(): void
    addEventListener<K extends keyof PlatformMap>(type: K, fn: ((this: WebElement, event: PlatformEvent<K>) => void) | {handleEvent(event: PlatformEvent<K>): void} | null, options?: boolean | {capture?:boolean, passive?:boolean, once?:boolean, signal?:AbortSignal}): void
    removeEventListener<K extends keyof PlatformMap>(type: K, fn: ((this: WebElement, event: PlatformEvent<K>) => void) | {handleEvent(event: PlatformEvent<K>): void} | null, options?: boolean | {capture?:boolean}): void
    dispatchEvent(event: Event): boolean
    addEventListener<K extends string, E extends Event = Event>(type: ScriptType<K>, fn: ((this: WebElement, event: E) => void) | {handleEvent(event: E): void} | null, options?: boolean | {capture?:boolean, passive?:boolean, once?:boolean, signal?:AbortSignal}): void
    removeEventListener<K extends string, E extends Event = Event>(type: ScriptType<K>, fn: ((this: WebElement, event: E) => void) | {handleEvent(event: E): void} | null, options?: boolean | {capture?:boolean}): void
    addEventListener(type:string,fn:TargetListener<EventTarget,Event>,options?:ListenerOptions):void
    removeEventListener(type:string,fn:TargetListener<EventTarget,Event>,options?:RemovalOptions):void
  }
}
