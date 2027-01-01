# Images and resource loading

[简体中文](images.zh-CN.md) · [Cargo builds](cargo-apps.md) · [Runnable example](../examples/images/Rust.rv)

## Loading and events

1. **Ruvue compiler** validates empty `<img>` nodes, resolves package resources and emits a finite lookup table. A missing literal file is a build error. Use `src="./mark.svg"`, `src="@assets/logo.png"` or `:src="source"`. Provide `alt` or `:alt` for meaningful images. Empty or omitted text makes the image decorative.
2. **Ruvue runtime** starts one lazy worker per image-bearing scene. The UI thread schedules work without waiting. Two bounded channels carry up to two queued jobs and two results. Concurrent references to one active resource share a ticket. Removal, replacement and generation changes invalidate old deliveries. Successful decoding installs a picture and dispatches `@load`. Missing dynamic names, unavailable loaders and invalid bytes dispatch `@error`. A loader that cancels the current transfer through its cancellation flag dispatches `@abort` instead. All three events support capture and target listeners, do not bubble and cannot be canceled. Use an explicit call such as `@load="loaded($event.target.id)"` to read the authored image ID. Replacing a pending source discards stale deliveries without synthesizing `abort`. Standard event routing requires the event-enabled Ruvis host. Offline inspection waits for delivery and event updates, with a 15-second receive timeout and a 64-round settlement limit.
3. **Ruvis** decodes PNG, JPEG, WebP and SVG, measures intrinsic dimensions and paints the result. A single explicit dimension preserves aspect ratio subject to layout constraints. Use lengths such as `width="80px"` or scoped class styles. `object-fit` accepts fill (default), contain, cover, none and scale-down. `object-position` accepts keywords and percentages, defaulting to center. Borders, background, opacity and a uniform clipping radius apply to the box. A percentage radius is relative to the shorter side, so 50% on a rectangle yields a capsule. Set a positioned ancestor for absolute children.
4. **Rufluent** implements `RImage` and `RAvatar` as Rust components.

## Resource ownership

The declaring source file owns relative paths. Static paths must stay inside its package. `@assets/` uses that package's configured asset directory. A direct prop forwarded to `:src` retains the caller's origin across wrappers. A newly computed string belongs to its declaring component. Dynamic names cover component siblings, assets, source and custom alias directories, and direct dependencies’ public images. See [resource resolution](stylesheets.md#resource-resolution). Use `@assets/` for nested dynamic resources. Rebuild after adding resources.

Embedded files use compiled bytes. CLI copy mode reads staged files. Cargo native builds accept embedded or external assets. External assets delegate their package key to the loader. Immutable packaged images use a 32 MiB bitmap LRU and weak SVG references. Active pictures and decoded working memory are separate. Inputs above 32 MiB are rejected before decoding. URL results share in-flight jobs and bypass the immutable cache.

## Application image loader

Register one image-only `ImageLoader` or a shared `ruvue::resources::ResourceProvider` before `run()` for HTTP(S), custom URLs or external package keys. Ruvue makes no network requests. Missing or failed providers produce an image error without fallback. Packaged copy/embed images need no registration.

```rust
struct Resources;
impl ruvue::ImageLoader for Resources {
    fn load(&self, source: &str) -> Result<Vec<u8>, String> {
        match source {
            "app://mark" => Ok(include_bytes!("mark.svg").to_vec()),
            _ => Err("Unknown resource".into()),
        }
    }
}
include!(concat!(env!("OUT_DIR"), "/app.rs"));
fn main() {
    ruvue::set_image_loader(Resources).unwrap();
    run();
}
```

A loader runs synchronously on the worker. Slow calls delay subsequent images. The application must restrict schemes and origins, bound reads before allocating, enforce deadlines and validate redirects. Override `load_cancellable` to observe cancellation. Existing `load` calls run to completion.

## Shared display resources

Register `ruvue::resources::set_resource_provider` once before startup, instead of registering an image-only loader. Authorize each canonical URL or external package key for its `ResourceKind`. Enforce the byte limit while reading and respect the cancellation flag. The provider controls all network access.

An image and a single `div` background using `background-image: url(...)`, `background-size: cover` and `background-repeat: no-repeat` share in-flight work. Only packaged local images use the persistent decoder cache. A background failure leaves the background empty and logs a diagnostic without dispatching an image element event.

Use `resources::font_face(family, source, manifest, &cancel)` off the UI thread for blocking reads. The generated `ruvue_font_asset` lookup in hosts with packaged fonts exposes root font assets and direct public font exports. For external URLs alone use `|_| None`. Register the returned face with the document separately. Limits are 32 MiB for images and 16 MiB for fonts. For asynchronous acquisition and CSS `@font-face`, see [document fonts](web-api.md#document-fonts).
