test(() => {
  assert_equals(window.setTimeout, setTimeout)
  assert_equals(window.getComputedStyle, getComputedStyle)
  assert_equals(self, window)
  assert_equals(window.document, document)
  assert_equals(window, document.defaultView)
  assert_equals(Event, window.Event)
  assert_equals(DOMRect, window.DOMRect)
  let count = 0
  const handler = e => { assert_equals(e.currentTarget, window); count++ }
  addEventListener("probe", handler)
  dispatchEvent(new Event("probe"))
  removeEventListener("probe", handler)
  window.dispatchEvent(new Event("probe"))
  assert_equals(count, 1)
}, "Window receiver and global listener identity")

test(() => {
  const t = new EventTarget()
  const e = new Event("old", {cancelable:true})
  let calls = 0
  t.addEventListener("old", () => {
    calls++
    e.initEvent("ignored")
    e.returnValue = false
    e.returnValue = true
  })
  assert_false(t.dispatchEvent(e))
  assert_equals(calls, 1)
  assert_equals(e.type, "old")
  assert_equals(e.srcElement, t)
  e.initEvent("new", true, false)
  assert_true(e.bubbles)
  assert_false(e.cancelable)
  assert_true(e.returnValue)
  assert_equals(e.target, null)
  assert_equals(e.type, "new")
  const el = document.getElementById("target")
  let seen = null
  el.addEventListener("test", e => { seen = e.srcElement }, {once:true})
  el.dispatchEvent(new Event("test"))
  assert_equals(seen, el)
}, "initEvent guard and cancellation reset")

async_test(t => {
  t.step_timeout(() => { t.done() }, 5)
}, "Host deadline")
promise_test(async () => {
  await Promise.resolve()
  assert_equals(new DOMPoint(1,2).matrixTransform().y, 2)
}, "VM microtask checkpoint")
