<template>
  <div class="counter">
    <template v-if="$slots.hint"><slot name="hint" /></template>
    <text v-else>Without hint</text>
    <button @click="increment()">{{ label }} {{ count }}</button>
  </div>
</template>
<script lang="rust">
struct Props {
    label: String,
}
#[derive(Default)]
struct State {
    count: i32,
}
enum Emit {
    Notify(i32),
}
impl State {
    fn increment(&mut self) -> Emit {
        self.count += 1;
        Emit::Notify(self.count)
    }
}
</script>
<style scoped>
.counter { display: flex; flex-direction: column; }
</style>
