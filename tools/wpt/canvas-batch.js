// Ruvue extension checks, kept separate from unmodified WPT scripts.
const canvas = document.getElementById("c")
const ctx = canvas.getContext("2d")
const submit = commands => canvas.native.submitCanvas(commands)
const rgba = () => ctx.getImageData(0,0,100,50).data
// Only format the first mismatch. Building harness messages for entire pixel
// arrays can consume the QuickJS action budget before the comparison completes.
function equalPixels(actual, expected) {
  assert_equals(actual.length,expected.length)
  for(let i=0;i<expected.length;i++){
    if(actual[i]!==expected[i]) assert_equals(actual[i],expected[i],"byte "+i)
  }
}
test(() => {
  ctx.resetTransform()
  ctx.clearRect(0,0,100,50)
  ctx.fillStyle="#ff0000"
  const r = [1,1,10,10]
  assert_true(submit([{fillRect:r},{clearRect:[2,2,2,2]}]))
  r[0]=50
  assert_array_equals(ctx.getImageData(1,1,2,2).data,[255,0,0,255,255,0,0,255,255,0,0,255,0,0,0,0])
  assert_true(ctx.clearRect(0,0,100,50))
  const snapshot=rgba()
  for(const bad of [[],Array(129).fill("begin"),["save"],[{line:[0,Infinity]}],
                    [{fillRect:r},{line:[1,NaN]}],[{fillRect:r,move:[0,0]}],[{scale:[1]}]]){
    assert_false(submit(bad))
    assert_equals(ctx.getImageData(50,1,1,1).data[3],0)
  }
  equalPixels(rgba(),snapshot)
}, "Synchronous readback and rejection before any drawing")
test(() => {
  ctx.resetTransform()
  ctx.clearRect(0,0,100,50)
  ctx.strokeStyle="#008000"
  ctx.save()
  ctx.translate(3,4); ctx.scale(2,1); ctx.rotate(0)
  ctx.beginPath();ctx.moveTo(2,2);ctx.lineTo(6,2);ctx.lineTo(6,8);ctx.closePath()
  ctx.fill();ctx.stroke();ctx.beginPath();ctx.rect(10,10,4,4);ctx.fill()
  ctx.strokeRect(20,10,8,7);ctx.restore()
  const expected=rgba()
  assert_true(expected.some(v => v!==0))
  ctx.clearRect(0,0,100,50)
  ctx.save()
  assert_true(submit([{translate:[3,4]},{scale:[2,1]},{rotate:0},"begin",{move:[2,2]},
    {line:[6,2]},{line:[6,8]},"close","fill","stroke","begin",{rect:[10,10,4,4]},"fill",
    {strokeRect:[20,10,8,7]}]))
  ctx.restore()
  equalPixels(rgba(),expected)
}, "Ordered paths and transforms agree with single commands")
test(() => {
  assert_true(submit(Array(128).fill({fillRect:[0,0,1,1]})))
  assert_false(document.getElementById("target").native.submitCanvas(["begin"]))
  assert_false(submit([{line:[1e200,0]}]))
}, "Batch size, finite float and element checks")
test(() => {
  ctx.resetTransform()
  ctx.clearRect(0,0,100,50)
  ctx.setTransform(1,2,3,4,5,6)
  const m = ctx.getTransform()
  assert_array_equals([m.a,m.b,m.c,m.d,m.e,m.f],[1,2,3,4,5,6])
  ctx.resetTransform()
  ctx.translate(4,1)
  ctx.scale(2,3)
  ctx.fillStyle = "#00ff00"
  assert_true(submit([{fillRect:[1,1,2,2]},{fillRect:[4,4,-1,-1]}]))
  assert_array_equals(Array.from(ctx.getImageData(5,4,2,1).data),[0,0,0,0,0,255,0,255])
  assert_equals(ctx.getImageData(10,10,1,1).data[3],255)
  ctx.resetTransform()
}, "Affine order, signed rectangle runs and backing pixel coordinates")
