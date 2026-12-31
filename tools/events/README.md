# Native event verification

Use a CLI and renderer built from the same source snapshot as the fixtures.

```sh
python tools/events/delivery.py <cli> --extended
python tools/events/matrix.py <cli> <renderer> --require-parity --case CommonClick --case SyncDispatch
cargo test --locked -p ruvue-runtime --test event_target --test standard_events
```

Delivery checks the registered event set. The matrix compares native development and release hosts using the same action list, including assertions and diagnostics. The runtime tests cover routing, nested dispatch and listener lifetime. Browser probes provide independent observations of Web behavior.

See [the event contract](../../docs/events-standard.zh-CN.md) and [the native host suite](../host-api.py).

## Listener delivery

Run the extended delivery command above. Check each listener against the delivered event type and its scenario assertions. A declaration alone does not prove delivery.

## Event name inventory

[HTML event names](html-events.json) provide the comparison set. The supported subset and exclusions are recorded in the [event standard](../../docs/events-standard.zh-CN.md).

## Form data

[FormData](FormData.rv) collects successful control values in document order. Repeated names must remain separate entries.

## Generated boxes

A generated box participates in layout and hit testing. Event targets follow the originating element and its logical ancestors. Check these separately from painted bounds.

## Composed flag

Read the event flag independently of bubbling and cancellation. The Rust router tests cover propagation and target selection.

## Text input and model listeners

[Lazy](Lazy.rv) distinguishes draft input from a committed model change. The [controlled editor](../../examples/host-api/Controlled.rv) also checks that rejecting an edit preserves the displayed value.
