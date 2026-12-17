function tick() { if (running.value) ticks.value++ }
function toggleTimer() {
  running.value = !running.value
  if (running.value) clock = setInterval(tick, 1000)
  else clearInterval(clock)
}
function resetTimer() { ticks.value = 0 }
