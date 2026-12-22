# Images and resource loading

[简体中文](images.zh-CN.md) · [Cargo builds](cargo-apps.md) · [Runnable example](../examples/images/App.rv)

## Loading and events

1. **Ruvue compiler** validates empty `<img>` nodes, resolves package resources and emits a finite lookup table. A missing literal file is a build error. Use `src="./mark.svg"`, `src="@assets/logo.png"` or `:src="source"`. Provide `alt` or `:alt` for meaningful images. Empty or omitted text makes the image decorative.
2. **Ruvue runtime** starts one lazy worker per image-bearing scene. The UI thread schedules work without waiting. Two bounded channels carry up to two queued jobs and two results. Concurrent references to one active resource share a ticket. Removal, replacement and generation changes invalidate old deliveries. Successful decoding installs a picture and dispatches `@load`. Missing dynamic names, unavailable loaders and invalid bytes dispatch `@error`. Both events support capture and target listeners, do not bubble and cannot be canceled. Use an explicit call such as `@load="loaded($event.target.id)"` to read the authored image ID. Replacing a pending source discards stale deliveries without synthesizing `abort`. Standard event routing requires the event-enabled Ruvis host. Offline inspection waits for delivery and event updates, with a 15-second receive timeout and a 64-round settlement limit.
3. **Ruvis** decodes PNG, JPEG, WebP and SVG, measures intrinsic dimensions and paints the result. A single explicit dimension preserves aspect ratio subject to layout constraints. Use lengths such as `width="80px"` or scoped class styles. `object-fit` accepts fill (default), contain, cover, none and scale-down. `object-position` accepts keywords and percentages, defaulting to center. Borders, background, opacity and a uniform clipping radius apply to the box. A percentage radius is relative to the shorter side, so 50% on a rectangle yields a capsule. Set a positioned ancestor for absolute children.
4. **Rufluent** composes the primitive in RImage and RAvatar. The integration gate checks cross-package names, switching, fallback, accessibility and sampled rendering under both engines at 1× and 2×. Run the [scenario](../examples/images/smoke.json) with `ruvue test examples/images/App.rv --scenario examples/images/smoke.json --engine quickjs` and repeat with `v8`. Requires Ruvis with image-layout v1.

## Resource ownership

The declaring source file owns relative paths. Static paths must stay inside its package. `@assets/` uses that package's configured asset directory. A direct prop forwarded to `:src` retains the caller's origin across wrappers. A newly computed string belongs to its declaring component. Dynamic names cover component siblings, assets, source and custom alias directories, and direct dependencies’ public images. See [resource resolution](stylesheets.md#resource-resolution). Use `@assets/` for nested dynamic resources. Rebuild after adding resources.

Embedded files use compiled bytes. CLI copy mode reads staged files. Cargo native builds accept embedded or external assets. External assets delegate their package key to the loader. Immutable packaged images use a 32 MiB bitmap LRU and weak SVG references. Active pictures and decoded working memory are separate. Inputs above 32 MiB are rejected before decoding. URL results share in-flight jobs and bypass the immutable cache.

## Optional transport

HTTP and HTTPS are off by default. Add `"network-images"` to the existing `ruvue` dependency's Cargo features or run `ruvue run App.rv --network-images` for a CLI host. Use the same switch for build, preview, tree, render and test.

```vue
<img :src="avatarUrl" width="48px" height="48px" alt="Profile" @load="loaded()" @error="failed()" />
```

The built-in worker accepts HTTP 200 responses up to 32 MiB. It checks MIME types and decodes PNG, JPEG, WebP and SVG. The connection deadline is 4 seconds and the whole request has 10 seconds including at most five redirects. Credentials in URLs and HTTPS downgrades are rejected. Only use trusted URLs. For origin restrictions, including access to local services, register a custom loader.

Each worker caches successfully decoded response bytes in memory (128 entries, 32 MiB). Reuse requires explicit max-age, reduced by Age and capped at five minutes. Redirects, private, no-store, no-cache, Vary, Set-Cookie and Pragma bypass storage. Removing the last subscriber cancels a built-in transfer. Stale results never fire events. Failures trigger `@error` and visible failed images expose `imageError` in tree output.

A custom loader registered once before `ruvue::run!()` takes precedence, even on failure.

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
fn main() {
    ruvue::set_image_loader(Resources).unwrap();
    ruvue::run!();
}
```

A loader runs synchronously on the worker. Slow calls delay subsequent images. The application must restrict schemes and origins, bound reads before allocating, enforce deadlines and validate redirects. Override `load_cancellable` to observe cancellation. Existing `load` calls run to completion.
