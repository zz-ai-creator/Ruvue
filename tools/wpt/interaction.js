// Local integration checks, separate from the hash-pinned upstream files.
test(() => {
  const field = document.getElementById("field")
  field.focus()
  assert_equals(document.activeElement,field)
  document.getElementById("target").blur()
  assert_equals(document.activeElement,field)
  field.blur()
  assert_not_equals(document.activeElement,field)
}, "Focus, non-owner blur and activeElement")
test(() => {
  const field = document.getElementById("field")
  assert_equals(field.value.length,5)
  field.setSelectionRange(1,3,"backward")
  assert_array_equals([field.selectionStart,field.selectionEnd,field.selectionDirection],[1,3,"backward"])
  field.setSelectionRange(5,3)
  assert_array_equals([field.selectionStart,field.selectionEnd],[3,3])
  field.setSelectionRange(3,-1,"invalid")
  assert_array_equals([field.selectionStart,field.selectionEnd],[3,5])
}, "UTF-16 selection, clamping and Web IDL conversion")
test(() => {
  const target = document.getElementById("testItem")
  const rect = target.getBoundingClientRect()
  assert_equals(rect.width,279)
  assert_equals(rect.height,188)
  rect.x = 900
  assert_not_equals(target.getBoundingClientRect().x,900)
  assert_equals(document.querySelector("#testItem"),target)
}, "Static client geometry is returned by value")
test(() => {
  const target=document.getElementById("target")
  const controller=new AbortController()
  const calls=[]
  const canceled = e => {calls.push(1);e.preventDefault();controller.abort()}
  target.addEventListener("local",canceled,{once:true})
  target.addEventListener("local",()=>calls.push(2),{signal:controller.signal})
  assert_false(target.dispatchEvent(new Event("local",{cancelable:true})))
  assert_true(target.dispatchEvent(new Event("local",{cancelable:true})))
  assert_array_equals(calls,[1])
}, "Cancel and abort later listeners during dispatch")
test(() => {
  const target=document.getElementById("target")
  const spy=new IntersectionObserver(()=>{})
  spy.observe(target,{get box(){throw Error("unexpected resize option")}})
  spy.disconnect()
  assert_array_equals(spy.takeRecords(),[])
  assert_throws_js(TypeError,()=>spy.unobserve({}))
}, "IntersectionObserver ignores extra arguments and validates targets")
test(() => {
  const hidden = document.getElementById("off")
  assert_true(hidden.isConnected)
  const rect=hidden.getBoundingClientRect()
  assert_array_equals([rect.x,rect.y,rect.width,rect.height],[0,0,0,0])
}, "Mounted display:none has an empty client rectangle")
test(() => {
  const el=document.getElementById("scroll")
  el.scrollTo({top:8})
  el.scrollBy({top:4})
  assert_equals(el.scrollTop,12)
  el.scrollTop=Infinity
  assert_equals(el.scrollTop,0)
}, "Logical scroll positions are immediate and nonfinite coordinates reset to zero")
