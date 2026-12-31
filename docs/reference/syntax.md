# Rust component syntax

[简体中文](syntax.zh-CN.md) · [Docs](../README.md) · [JSON](capabilities.json)

## State and click

```vue
<template>
  <window title="Counter" width="320px" height="180px">
    <button @click="add()">Count {{ count }}</button>
  </window>
</template>
```

**[Rust](../../examples/languages/Rust.rv)**

```vue
<script lang="rust">
#[derive(Default)]
struct State {
    count: i32,
}

impl State {
    fn add(&mut self) {
        self.count += 1;
    }
}
</script>
```

## Text editing and getters

```vue
<template>
  <window title="Hello, Ruvue!" width="520px" height="350px" class="app">
    <div class="page">
      <text class="title">Hello, Ruvue!</text>
      <text>Project name</text>
      <input class="field" aria-label="Project name" v-model="name"/>
      <text>{{ greeting }}</text>
      <div class="action" aria-label="Reset" @click="reset()"><text>Reset</text></div>
    </div>
  </window>
</template>
```

**[Rust](../../examples/hello-world/Rust.rv)**

```vue
<script lang="rust">
struct State { name: String }

fn init() -> State {
    State { name: "Ruvue".into() }
}

impl State {
    fn greeting(&self) -> String {
        format!("Hello, {}!", self.name)
    }

    fn reset(&mut self) {
        self.name = "Ruvue".into();
    }
}
</script>
```

## Boolean models and classes

```vue
<template>
  <window title="Counter" width="520px" height="240px" class="app">
    <div class="page">
      <text class="title">Counter</text>
      <text>{{ summary }}</text>
      <div class="row">
        <switch class="action" :class="{ on: enabled }" v-model="enabled" aria-label="Double"><text>Double</text></switch>
        <div class="action flexLayout" @click="increment()" aria-label="Increment"><text>Increment</text></div>
      </div>
    </div>
  </window>
</template>
```

**[Rust](../../examples/counter/Rust.rv)**

```vue
<script lang="rust">
#[derive(Default)]
struct State {
    count: i32,
    enabled: bool,
}

impl State {
    fn summary(&self) -> String {
        let value = if self.enabled { self.count.saturating_mul(2) } else { self.count };
        format!("Value: {value}")
    }

    fn increment(&mut self) {
        self.count = self.count.saturating_add(1);
    }
}
</script>
```

## Parent state and child inputs

```vue
<template>
  <window title="Preview settings" width="520px" height="370px" class="app">
    <div class="page">
      <text class="title">Preview settings</text>
      <text>Edit either name field</text>
      <input class="field" aria-label="Name" v-model="title"/>
      <input class="field" aria-label="Mirror" v-model="title"/>
      <SnapshotRust :title="title" :level="level" :copies="copies"/>
      <div class="row">
        <div class="action" aria-label="Raise level" @click="raise()"><text>Raise level</text></div>
        <div class="action" aria-label="Add copy" @click="add()"><text>Add copy</text></div>
        <div class="action" aria-label="Reset" @click="reset()"><text>Reset</text></div>
      </div>
    </div>
  </window>
</template>
```

**[Rust](../../examples/bindings/Rust.rv)**

```vue
<script lang="rust">
use crate::views::SnapshotRust;

struct State {
    title: String,
    level: i32,
    copies: i32,
}

fn init() -> State {
    State { title: "Ruvue".into(), level: 40, copies: 2 }
}

impl State {
    fn reset(&mut self) { *self = init(); }
    fn raise(&mut self) { self.level = (self.level + 10).min(100); }
    fn add(&mut self) { self.copies += 1; }
}
</script>
```

## Props

```vue
<template><text>{{ summary }}</text></template>
```

**[Rust](../../examples/bindings/SnapshotRust.rv)**

```vue
<script lang="rust">
struct Props {
    title: String,
    level: i32,
    copies: i32,
}

#[derive(Default)]
struct State {}

fn summary(p: &Props) -> String {
    format!("{} · {}% · {} copies", p.title, p.level, p.copies)
}
</script>
```

## Emit an event

```vue
<template>
  <div class="draft">
    <input class="field" v-model="title" aria-label="Name" @keydown.enter="confirm()"/>
    <div class="buttons">
      <div class="button" aria-label="Add copy" @click="add()"><text>Add copy</text></div>
      <div class="button" aria-label="Submit" @click="submit()"><text>Submit</text></div>
    </div>
  </div>
</template>
```

**[Rust](../../examples/events/DraftRust.rv)**

```vue
<script lang="rust">
struct State {
    title: String,
    copies: i32,
}

fn init() -> State {
    State { title: "Ruvue".into(), copies: 2 }
}

enum Emit {
    Confirmed(String),
    Submitted(String, i32),
}

impl State {
    fn confirm(&mut self) -> Emit { Emit::Confirmed(self.title.clone()) }
    fn submit(&mut self) -> Emit { Emit::Submitted(self.title.clone(), self.copies) }
    fn add(&mut self) { self.copies += 1; }
}
</script>
```

## Receive an event

```vue
<template>
  <window title="Print preset" width="520px" height="410px" class="app">
    <div class="page">
      <text class="title">Print preset</text>
      <DraftRust @confirmed="show" @submitted="save"/>
      <text>{{ preview }}</text>
      <text>{{ name }}</text>
      <div class="row"><text>Copies</text><text>{{ amount }}</text><text>Submissions</text><text>{{ total }}</text></div>
    </div>
  </window>
</template>
```

**[Rust](../../examples/events/Rust.rv)**

```vue
<script lang="rust">
use crate::views::DraftRust;

struct State {
    name: String,
    amount: i32,
    total: i32,
    preview: String,
}

fn init() -> State {
    State {
        name: "No submission yet".into(),
        amount: 0,
        total: 0,
        preview: "Press Enter in the name field or click Submit".into(),
    }
}

impl State {
    fn show(&mut self, text: String) {
        self.preview = format!("Confirmed · {text}");
    }

    fn save(&mut self, label: String, quantity: i32) {
        self.name = label;
        self.amount = quantity;
        self.total += 1;
    }
}
</script>
```

## Import and slots

```vue
<template>
  <window title="Component imports" width="520px" height="350px" class="app">
    <div class="page">
      <text class="title">Component imports</text>
      <Panel>
        <text>Project name</text>
        <input class="field" v-model="name" aria-label="Project name"/>
        <switch v-model="save" aria-label="Autosave" class="action" :class="{ on: save }"><text>Autosave</text></switch>
      </Panel>
    </div>
  </window>
</template>
```

**[Rust](../../examples/registry/Rust.rv)**

```vue
<script lang="rust">
use crate::views::Panel;

struct State {
    name: String,
    save: bool,
}

fn init() -> State {
    State { name: "Hello Ruvue".into(), save: false }
}
</script>
```
