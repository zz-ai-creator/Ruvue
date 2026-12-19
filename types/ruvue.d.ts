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
    scroll: Pair | null
  }
  export type Action = "focus" | "selectAll" | "undo" | "redo" | "backspace"
    | "delete" | "home" | "end" | "left" | "right" | "up" | "down"
    | {scroll: Pair} | {select: Pair} | {insert: string} | {pick: Pair}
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
