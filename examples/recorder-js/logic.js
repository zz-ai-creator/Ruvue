const history = []
function toggle() {
    running.value = !running.value
    history.push({ running: running.value, seconds: ticks.value })
    changes.value = history.length
}
function tick() {
    if (running.value) ticks.value++
}
function ready() {
    ticks.value = 0
}
