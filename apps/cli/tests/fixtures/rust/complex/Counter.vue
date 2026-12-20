<template><button @click="increment()">{{ label }} {{ count }}</button></template>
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