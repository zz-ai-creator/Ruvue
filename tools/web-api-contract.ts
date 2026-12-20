/// <reference path="../types/ruvue.d.ts" />
// Positive and negative API probes for editors and code generation.
import { document, takeWebError, takeResult, type EventListener } from "ruvue/host"
import { setTimeout, clearTimeout } from "ruvue/timers"

const root = document.querySelector("div.panel")
const editor = root?.querySelector("input.editor")
if (editor) {
  const view = document.defaultView
  const media = view.matchMedia("(orientation: landscape)")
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
  const focused: boolean = document.activeElement?.token === editor.token
  const width: number | undefined = editor.getBoundingClientRect()?.width
  const stop = editor.watchLayout(value => {
    if (value?.isIntersecting && !focused) editor.focus()
  }, 16)
  const applied:boolean = editor.setSelectionRange(1,3)
  editor.native.motion("pause")
  const listener:EventListener = event => {
    if (event.currentTarget.token === parent?.token && width && applied) stop()
    // @ts-expect-error Passive worker notification.
    event.preventDefault()
  }
  const registered:boolean | undefined = parent?.addEventListener("click",listener,{capture:true})
  if (!registered) takeWebError()
  const ticket = editor.native.pick([5, 7])
  if (ticket) {
    const result = takeResult(ticket)
    if (result?.status === "pick") {
      const shape:string | null = result.value.shape
    }
  }
  parent?.removeEventListener("click",listener,true)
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
