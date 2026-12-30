const ctx = document.getElementById("c").getContext("2d")
test(() => {
  const a = ctx.createImageData(2,1)
  assert_true(a.data instanceof Uint8ClampedArray)
  a.data.set([300,-1,17,255,0,255,0,64])
  ctx.putImageData(a,0,0)
  a.data.fill(0)
  const b = ctx.getImageData(0,0,2,1)
  assert_array_equals(b.data,[255,0,17,255,0,255,0,64])
  b.data.fill(42)
  const c = ctx.getImageData(0,0,2,1)
  assert_array_equals(c.data,[255,0,17,255,0,255,0,64])
  assert_not_equals(b.data.buffer,c.data.buffer)
  const blank = ctx.createImageData(c)
  assert_array_equals(blank.data,[0,0,0,0,0,0,0,0])
}, "Input, canvas, readback and new storage are independent")
test(() => {
  const a = ctx.createImageData(2,1)
  a.data.set([32,64,128,255,12,34,56,255])
  ctx.putImageData(a,-1,0)
  assert_array_equals(ctx.getImageData(-1,0,2,1).data,[0,0,0,0,12,34,56,255])
  assert_array_equals(ctx.getImageData(1,1,-1,-1).data,[12,34,56,255])
}, "Clipped upload, transparent outside, negative extents")
test(() => {
  const a = ctx.createImageData(100,50)
  for (let i=0; i<a.data.length; i+=4) a.data.set([i&255,i>>8,128,255],i)
  ctx.putImageData(a,0,0)
  // Avoid formatting 20,000 successful assertions in the script action budget.
  const actual = ctx.getImageData(0,0,100,50).data
  assert_equals(actual.length,20000)
  assert_equals(a.data.length,20000)
  for (let i=0; i<20000; i++) {
    if (actual[i] !== a.data[i]) assert_equals(actual[i],a.data[i],"RGBA byte "+i)
  }
}, "Exact opaque RGBA round trip, 20000 bytes")
