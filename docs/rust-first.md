# Rust components and script hosts

[简体中文](rust-first.zh-CN.md) · [Workspace](workspace.md)

Start with [the counter](../examples/rust-counter/Counter.rv). The template reads fields and getters. Rust actions update state. A pure Rust component runs without a JavaScript VM. For a Cargo project using prepared views, run `ruvue prepare` before Cargo and repeat after changing the source.

## What changes at runtime

A compatible template or style edit can replace the view while retaining the running state. A Rust action body belongs to the compiled host. Changing it requires a rebuild. Use [the reload guide](guide/reload.md) to check the host fingerprint and diagnose a rejected edit.

## Event ownership

On an element, a method reference receives an event. Use `@click="increment()"` for a zero-argument action. A declared component event delivers arguments to its parent. See [event interfaces and cancellation](reference/events.md) and [component models](guide/components.md).

## Choosing a host

QuickJS and V8 run JS or erasable TypeScript on a worker. Before mixing components, check `rustView.scriptAdapter` in [the capability manifest](reference/capabilities.json). See [Rust views](native-views.md) for supported values and [the host API](guide/script-host.md) for asynchronous commands. Check each API's timing before reading geometry after a state change.
