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
  export type Reply = {status:"applied"|"unchanged"|"rejected"|"cancelled"|"unsupported"}
    | {status:"point",value:Pair} | {status:"metrics",value:[number,number,number]}
    | {status:"text",value:string}
  export interface ElementRef {
    readonly token: string
    snapshot(): ElementSnapshot | null
    children(id:string): ElementRef[]
    request(action:Action): string | null
  }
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
