/// <reference path="../types/ruvue.d.ts" />
// Positive and negative API probes for editors and code generation.
import { mountedDocument, takeResult, type SyntheticListener } from "ruvue/host"
import { setTimeout, clearTimeout } from "ruvue/timers"

const root = mountedDocument.querySelector("div.panel")
const editor = root?.querySelector("input.editor")
if (editor) {
  const parent = editor.closest(".panel")
  const focused: boolean = mountedDocument.activeElement?.token === editor.token
  const width: number | undefined = editor.layoutRect()?.width
  const stop = editor.watchLayout(value => {
    if (value?.isIntersecting && !focused) editor.queueFocus()
  }, 16)
  const ticket = editor.queueSelection(1, 3)
  if (ticket) takeResult(ticket)
  editor.queueAnimation({ duration: 200, frames: [
    { offset: 0, opacity: 0 }, { offset: 1, opacity: 1 }
  ] })
  editor.queueMotion("pause")
  const listener: SyntheticListener = event => {
    if (event.currentTarget?.token === parent?.token && width) event.preventDefault()
  }
  parent?.syntheticEvents.addEventListener("click", listener, { capture: true })
  editor.syntheticEvents.dispatchEvent({ type: "click", bubbles: true, cancelable: true })
  parent?.syntheticEvents.removeEventListener("click", listener, true)
  const handle = setTimeout(stop, 100)
  clearTimeout(handle)
  stop()
  // @ts-expect-error Host layout snapshots cannot force synchronous reflow.
  editor.getBoundingClientRect()
  // @ts-expect-error A request ticket cannot be used as a success boolean.
  const applied: boolean = editor.queueFocus()
  // @ts-expect-error Typed editor offsets require numbers.
  editor.queueSelection("one", 2)
  // @ts-expect-error Worker delivery is synthetic only.
  editor.addEventListener("click", listener)
}
// @ts-expect-error Query results require a null check.
mountedDocument.getElementById("missing").queueFocus()
