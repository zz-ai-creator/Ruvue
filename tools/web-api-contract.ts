/// <reference path="../types/ruvue.d.ts" />
/// <reference path="./web-api-members.ts" />
/// <reference path="../types/dispatch.d.ts" />
// Positive and negative API probes for editors and code generation.
import { document, viewport, takeResult, type EventListener } from "ruvue/host"
const sceneScale: number | undefined = viewport()?.scale
// @ts-expect-error Removed aliases.
import { once, delay } from "ruvue/timers"
import { setTimeout, clearTimeout } from "ruvue/timers"

const root = document.querySelector("div.panel")
const editor = root?.querySelector("input.editor")
if (editor) {
  const controlType: string = editor.type
  // @ts-expect-error The mounted type getter has no setter.
  editor.type = "password"
  const view = document.defaultView
  const contact = new view.Touch({identifier:7,target:editor,clientX:12})
  const touch = new view.TouchEvent("touchstart",{touches:[contact], changedTouches:[contact]})
  const force:number|undefined = touch.changedTouches.item(0)?.force
  // @ts-expect-error Contacts are immutable snapshots.
  touch.touches[0].force = 1
  document.addEventListener("fullscreenchange", () => document.fullscreenElement?.id)
  document.addEventListener("fullscreenerror", e => e.composedPath())
  editor.addEventListener("touchend", e => e.changedTouches.item(0)?.identifier)
  const perf=view.performance
  perf.mark("start")
  perf.measure("duration","start")
  const entry:number|undefined=perf.getEntriesByName("duration")[0]?.duration
  const scrollingArea: number | null = editor.scrollWidth
  // @ts-expect-error The scrolling area is a read-only layout measurement.
  editor.scrollWidth = 120
  const scrollingHeight: number | null = editor.scrollHeight
  // @ts-expect-error The vertical scrolling area is also read-only.
  editor.scrollHeight = 80
  editor.scrollBy({left:1,behavior:"smooth"})
  const drawn:boolean = editor.native.submitCanvas(["begin", {move:[1,2]}, {line:[3,4]}, "stroke"])
  // @ts-expect-error A retained-frame save is not a geometry step.
  editor.native.submitCanvas(["save"])
  const ctx=editor.getContext("2d")
  ctx?.arc(5,5,2,0,Math.PI)
  const readOnly=new view.DOMMatrixReadOnly()
  // @ts-expect-error Immutable coefficients
  readOnly.a=3
  const mutable=readOnly.flipX().flipY().multiplySelf({a:1}).scaleSelf(2,3,1,4,5)
  const extended={a:2,label:"zoom"}
  mutable.multiply(extended)
  ctx?.setTransform(extended)
  ctx?.setTransform(mutable)
  ctx?.setTransform(undefined)
  new view.Path2D().rect(1,2,3,4)
  ctx?.reset()
  ctx?.setTransform(1,0,0,1,10,20)
  ctx?.roundRect(0,0,10,20,[1,2])
  ctx?.ellipse(1,2,3,4,0,0,Math.PI)
  const image=ctx?.createImageData(1,1)
  if(image&&ctx)ctx.putImageData(image,0,0)
  ctx?.measureText("abc")?.width
  ctx?.getTransform()?.transformPoint({x:1})
  if(ctx){
    const gradient=ctx.createLinearGradient(0,0,10,0)
    if(gradient){gradient.addColorStop(0,"#123456");ctx.fillStyle=gradient}
    const path=new view.Path2D()
    path.moveTo(0,0);path.lineTo(10,10);path.closePath()
    ctx.fill(path,"evenodd");ctx.stroke(path);ctx.clip(path)
    ctx.textAlign="left";ctx.font="12px sans-serif";ctx.textBaseline="top"
    ctx.setTransform(new view.DOMMatrix().translate(1,2).rotate(10).scale(2).inverse())
    editor.toBlob(blob=>blob?.arrayBuffer(),"image/png")
    editor.toDataURL()
    ctx.lineCap="round"
    ctx.lineJoin="bevel"
    ctx.shadowColor="#aabbcc"
    ctx.globalCompositeOperation="multiply"
    ctx.imageSmoothingEnabled=false
    ctx.fill("evenodd")
    // @ts-expect-error Internal colour helper is not public.
    ctx.color("x","#112233")
  }
  // @ts-expect-error Internal mount identity is private.
  editor.token
  // @ts-expect-error No legacy layout polling.
  editor.watchLayout(()=>{},16)
  const point=new view.DOMPoint(1,2)
  point.matrixTransform(new view.DOMMatrix())
  const exception=new view.DOMException("stop","AbortError")
  const abortCode:20=view.DOMException.ABORT_ERR
  if (exception.code===abortCode) new view.AbortController().abort(exception)
  // @ts-expect-error Exception names are read-only.
  exception.name="changed"
  const frozenRect=new view.DOMRectReadOnly()
  // @ts-expect-error Read-only geometry.
  frozenRect.x=0
  ctx?.getTransform()?.a
  ctx?.isPointInPath(1,2,"evenodd")
  view.DOMRect.fromRect({width:-1}).toJSON()
  document.querySelectorAll("div").item(0)?.children.namedItem("field")
  editor.scrollIntoView({block:"center",behavior:"smooth"})
  view.PerformanceObserver.supportedEntryTypes.includes("mark")
  view.performance.mark("detail",{detail:{a:1}})
  const controller=new view.AbortController()
  controller.signal.addEventListener("abort",ev=>ev.target.throwIfAborted())
  view.AbortSignal.any([controller.signal,view.AbortSignal.timeout(10)])
  editor.addEventListener("search",e=>{
    const type:"search"=e.type
    const event:import("ruvue/host").Event=e
    // @ts-expect-error Search is an Event without InputEvent data.
    e.inputType
  })
  editor.addEventListener("click",()=>{}, {signal:controller.signal})
  controller.abort()
  const timing=new view.PerformanceObserver(list=>list.getEntriesByType("mark"))
  timing.observe({entryTypes:["mark"]})
  timing.disconnect()
  new view.IntersectionObserver(()=>{}).takeRecords()
  new view.IntersectionObserver(records=>records[0].intersectionRatio,{threshold:[0,0.5]})
  const media = view.matchMedia("(orientation: landscape)")
  media?.addEventListener("change",{handleEvent(e){
    const matches:boolean = e.matches
    e.currentTarget?.matches
    e.composedPath()[0].media
    e.stopImmediatePropagation()
    // @ts-expect-error A notification retained after dispatch has no current target.
    e.currentTarget.media
  }},{capture:true,once:true})
  view.addEventListener("resize",e=>{e.currentTarget?.performance.now();e.stopPropagation()})
  document.addEventListener("click",function(e){
    const button:number=e.button
    const phase:2=e.AT_TARGET
    e.currentTarget?.getElementById("leaf")
    // @ts-expect-error Document has no element click method.
    e.currentTarget?.click()
  },true)
  view.addEventListener("focus", e=>{
    e.currentTarget?.performance.now()
    e.relatedTarget
    // @ts-expect-error Captured focus can target an element.
    e.target.performance.now()
  },true)
  view.addEventListener("keydown",e=>{
    const key:string=e.key
    e.currentTarget?.performance.now()
    // @ts-expect-error Keyboard events have no pointer id.
    e.pointerId
  })
  document.addEventListener("visibilitychange",e=>e.target.visibilityState)
  const token=new view.AbortController().signal
  token.addEventListener("notice",e=>{const kind:"notice"=e.type;e.currentTarget?.throwIfAborted()})
  token.dispatchEvent(new view.Event("notice"))
  new view.FocusEvent("focus",{relatedTarget:token})
  new view.MouseEvent("mouseout",{relatedTarget:document})
  new view.MouseEvent("mouseover",{relatedTarget:view.matchMedia("(min-width: 1px)")})
  const permitted:boolean=document.dispatchEvent(new view.Event("proposal",{cancelable:true}))
  view.addEventListener("proposal",e=>{if (e.target===document) e.preventDefault()})
  view.dispatchEvent(new view.Event("proposal"))
  const mediaChange = new view.MediaQueryListEvent("change",{matches:true,media:"(min-width:1px)"})
  const matches:boolean = mediaChange.matches
  const id = view.requestAnimationFrame(time=>view.performance.now()-time)
  if (id!=null) view.cancelAnimationFrame(id)
  const observer = new view.ResizeObserver(entries=>entries[0].borderBoxSize)
  observer.observe(editor)
  observer.disconnect()
  editor.classList.contains("editor")
  editor.animate([{opacity:0},{opacity:1}],100)?.cancel()
  // @ts-expect-error DOMTokenList has no array includes method.
  editor.classList.includes("editor")
  const parent = editor.closest(".panel")
  const focused: boolean = editor.isSameNode(document.activeElement)
  const placed = editor.overlayGeometry()
  if (placed) Math.max(placed.bounds.width, placed.anchor.x)
  // @ts-expect-error read-only placement query has no arguments
  editor.overlayGeometry("right")
  const choice = editor.selectedOverlayCandidate()
  const placement: "top" | "right" | "bottom" | "left" | undefined = choice?.side
  const alignment: "min" | "center" | "max" | undefined = choice?.align
  const index: number | undefined = choice?.index
  // @ts-expect-error An element can have no visible placement.
  const requiredIndex: number = choice.index
  // @ts-expect-error Query the last layout without passing a placement.
  editor.selectedOverlayCandidate("left-start")
  const width: number | undefined = editor.getBoundingClientRect()?.width
  const layout = new document.defaultView.IntersectionObserver(([value]) => {
    if (value?.isIntersecting && !focused) editor.focus()
    if (!value?.isIntersecting) editor.blur()
  })
  layout.observe(editor)
  const stop = () => layout.disconnect()
  const applied:boolean = editor.setSelectionRange(1,3)
  editor.native.motion("pause")
  const listener:EventListener = event => {
    if (event.currentTarget?.isSameNode(parent) && width && applied) stop()
    event.preventDefault()
    // @ts-expect-error Read the target element directly.
    event.targetId
  }
  const registered:void = parent?.addEventListener("click",listener,{capture:true})
  const removed:void = parent?.removeEventListener("click",listener,true)
  parent?.addEventListener("click",{handleEvent(event){event.preventDefault()}})
  parent?.removeEventListener("click",null)
  // @ts-expect-error Listener registration returns no success flag.
  const success:boolean = registered
  const ticket = editor.native.pick([5, 7])
  if (ticket) {
    const result = takeResult(ticket)
    if (result?.status === "pick") {
      const shape:string | null = result.value.shape
    }
  }
  const handle = setTimeout(stop, 100)
  clearTimeout(handle)
  stop()
  // @ts-expect-error Removed legacy command.
  editor.queueFocus()
  // @ts-expect-error Typed editor offsets require numbers.
  editor.setSelectionRange("one",2)
  // @ts-expect-error Removed generic request.
  editor.request("focus")
}
// @ts-expect-error Query results require a null check.
document.getElementById("missing").focus()

import { Event as HostEvent, CustomEvent as HostCustomEvent } from "ruvue/host"
const standalone = new document.defaultView.EventTarget()
standalone.addEventListener("message", function (event) {
    const current: typeof standalone = this
    const path: typeof standalone[] = event.composedPath()
    if (event.target === current && path.length === 1) event.preventDefault()
}, { once: true, passive: false })
const dispatched: boolean = standalone.dispatchEvent(new HostCustomEvent("message", { detail: 1 }))
new document.defaultView.FocusEvent("focus", { relatedTarget: standalone })
// @ts-expect-error A standalone EventTarget has no element activation behavior.
standalone.click()
// @ts-expect-error Only an event can be dispatched.
standalone.dispatchEvent({ type: "message" })
// @ts-expect-error A standalone target cannot be the submitter of an HTML form.
new document.defaultView.SubmitEvent("submit", { submitter: standalone })
const local = document.getElementById("local")!
// @ts-expect-error Dispatch requires an Event object, never positional detail and flags.
local.dispatchEvent("notify", "detail", true)
// @ts-expect-error The boolean result reports cancellation, not an operation number.
const operation: number = local.dispatchEvent(new HostEvent("notify"))
const clickResult: void = local.click()
const saved = new HostCustomEvent("Save", { detail: { id: 1 }, cancelable: true })
local.addEventListener("Save", (event: typeof saved) => {
    const id: number = event.detail.id
    if (id) event.preventDefault()
}, { passive: false })
const allowed: boolean = local.dispatchEvent(saved)
local.dispatchEvent(new HostEvent("Ping"))
const pointer = new document.defaultView.PointerEvent("click", {pointerId:42, clientX:12})
const mouse: InstanceType<typeof document.defaultView.MouseEvent> = pointer
local.dispatchEvent(mouse)
const focusEvent = new document.defaultView.FocusEvent("focus", {
    relatedTarget: local, view: document.defaultView
})
const windowRef: typeof document.defaultView | null = focusEvent.view
// @ts-expect-error Plain objects cannot act as a local event target.
new document.defaultView.MouseEvent("click", {relatedTarget:{}})
local.addEventListener("input", event => {
    if (event instanceof document.defaultView.InputEvent) {
        const text: string | null = event.data
        const trusted: boolean = event.isTrusted
        if (trusted && text) event.stopPropagation()
    }
})
// @ts-expect-error Projected pointer fields are immutable.
pointer.pointerId = 2
// @ts-expect-error A FormDataEvent requires its data.
new document.defaultView.FormDataEvent("formdata")
// @ts-expect-error Plain records do not implement Event.
local.dispatchEvent({ type: "Save" })

local.addEventListener("beforeinput", event => {
    if (event.inputType === "insertText" && event.data === "x") {
        event.preventDefault()
        event.stopImmediatePropagation()
    }
    const origin: typeof local = event.target
    if (event.currentTarget === origin) event.composedPath()
}, { passive: false })
local.addEventListener("click", event => {
    if (event.pointerType === "mouse") event.stopPropagation()
    // @ts-expect-error Pointer events have no editing input type.
    event.inputType
})

const eventMethods = document.defaultView.EventTarget.prototype
const signalTarget = new document.defaultView.AbortController().signal
function borrowedListener(this: import("ruvue/host").EventTarget, event: HostEvent) {
    if (this === event.currentTarget) event.preventDefault()
}
eventMethods.addEventListener.call(signalTarget, "probe", borrowedListener, { once: true })
eventMethods.removeEventListener.call(standalone, "probe", borrowedListener)
const borrowedAllowed: boolean = eventMethods.dispatchEvent.call(document, new HostEvent("probe"))
// @ts-expect-error A plain object has no EventTarget receiver brand.
eventMethods.dispatchEvent.call({}, new HostEvent("probe"))
// @ts-expect-error Even a borrowed dispatch must receive an event.
eventMethods.dispatchEvent.call(signalTarget, "probe")
// @ts-expect-error An operation number cannot be read from dispatch.
const ticket: number = eventMethods.dispatchEvent.call(local, new HostEvent("probe"))

function listenOnMixedTarget(target: import("ruvue/host").EventTarget) {
    target.addEventListener("probe", borrowedListener, {signal: signalTarget, capture: true})
    target.removeEventListener("probe", borrowedListener, {capture: true})
    target.addEventListener("keydown", function (event) {
        const receiver: import("ruvue/host").EventTarget = this
        const value: HostEvent = event
        if (receiver === value.currentTarget) value.preventDefault()
        // @ts-expect-error A standalone target can dispatch a plain event named keydown.
        event.key
    })
    // @ts-expect-error A callback restricted to a single element cannot handle all receivers.
    target.addEventListener("probe", function (this: typeof local, event: HostEvent) { event.preventDefault() })
    // @ts-expect-error A mixed receiver does not guarantee CustomEvent detail.
    target.addEventListener("probe", (event: typeof saved) => event.preventDefault())
    // @ts-expect-error A signal is required here, not its controller.
    target.addEventListener("probe", borrowedListener, {signal: new document.defaultView.AbortController()})
    // @ts-expect-error Removal options only select the capture phase.
    target.removeEventListener("probe", borrowedListener, {once: true})
    // @ts-expect-error A named platform event does not accept arbitrary listener payloads.
    local.addEventListener("keydown", (event: typeof saved) => event.preventDefault())
}
for (const target of [local, standalone, signalTarget, document, document.defaultView, document.defaultView.matchMedia("all")!]) {
    listenOnMixedTarget(target)
}

// Built-in lib.dom globals are broader than the Ruvue implementation.
declare const scope: import("ruvue/host").WebGlobals
const localProbe = new scope.Event("probe", {cancelable:true})
localProbe.initEvent("next")
localProbe.returnValue = false
const sourceProbe: import("ruvue/host").EventTarget | null = localProbe.srcElement
const projection: number = new scope.DOMMatrix().m11
scope.removeEventListener("probe", null)
const imageProbe = scope.document.getElementById("c")?.getContext("2d")
const dataProbe = imageProbe?.createImageData(1, 1)
if (dataProbe) imageProbe?.createImageData(dataProbe)
