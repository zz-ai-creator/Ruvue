# Optional GPU texture presentation

[简体中文](texture.zh-CN.md) · [Surface](surface.md)

Windows desktop hosts can opt into the D3D11 importer. The portable build leaves it disabled.

## Using a texture

See [the view](../examples/texture/App.rv) and [its Rust producer](../examples/texture/preview.rs). The example uploads a small CPU pattern to exercise sharing. For content already in CPU memory, prefer bitmap. A GPU renderer should export its existing compatible allocation.

Point `RUVIS_PATH` to a checkout supporting `texture-d3d11` and `RUVUE_ANGLE_DIR` to a trusted directory containing matching libEGL.dll and libGLESv2.dll. The shared development host is ineligible. The compiled host cache distinguishes opt-in, renderer and geometry-only builds.

```sh
ruvue build examples/texture/App.rv --renderer gles --texture-d3d11 --engine quickjs
ruvue run examples/texture/App.rv --renderer gles --texture-d3d11 --engine v8
ruvue tree examples/texture/App.rv --texture-d3d11 --json
```

The tree reports `texture.pixelsAvailable=false`. It does not create the device. Render and screenshot tests reject bound textures instead of saving blank frames. Check live registration and receipt outcomes separately from build success.

For a Cargo application, merge these entries into its manifest and invoke `cargo run --features texture-d3d11`. The metadata texture field selects the CLI transport and requires the matching application feature for Cargo builds. Omit it for dual-mode applications and opt in using the CLI flag when needed.

```toml
[package.metadata.ruvue.renderer]
backend = "gles"
texture = "d3d11"

[features]
gles = ["ruvue/gles"]
texture-d3d11 = ["gles", "ruvue/texture-d3d11", "ruvis/texture-d3d11"]
```

The application and Ruvue must resolve the same Ruvis package with texture support. Check for duplicate dependencies with `cargo tree -d`. Enable the feature only on compatible Windows hosts.

`SurfaceSource::texture()` yields the template source and a worker endpoint. Listen to `changes()` on the worker, then read `offer()` and `visible()`. Notifications coalesce, a new listener replaces the previous one and closing the endpoint disconnects it. Pass the generation, device, physical extent and an owned shareable handle to `register`. The render thread validates the export and replies with a writer. Observe `visible()` for temporary hiding and `counts()` for the active attachment. Re-publish the latest content on restoration if it was skipped, with a fresh sequence. Stop when `is_closed()` is true. Never wait for registration or completion on the UI thread. The current importer accepts at most 16,384 per axis and 32 million pixels per slot, with a 256 MiB aggregate registration budget.

## Protocol v1

Enable the dependency-free `texture` feature separately on `ruvue-runtime` and `ruvis`. It does not select GLES or expose a new template capability. The following contract is backend independent. The D3D11 details later in this plan apply only to the Windows importer.

- Per source, mount a `surface::texture::Host<R>` with a versioned Offer, opaque device identity, RGBA8 format, maximum dimensions and aggregate slot byte limit. The adapter validates native properties and registers owned resources on the host thread. All slots in a generation share an extent. A failed registration returns the resource. Up to three slots may be registered, including retired ones.
- Give each producer its weak Writer. After releasing native ownership, submit a positive, strictly increasing source-wide sequence. Rejection leaves cleanup with the producer. Acceptance returns a Receipt, identified by generation, slot and sequence within that source. Read completion off the render thread. Wake callbacks must only schedule work and must not panic.
- Drain once per wake in sequence order. Forward every lease and its copy flag to `ruvis::texture::Consumer::accept`. Retire downstream rejections with Host::finish. On hide, supersede previously dispatched work and drain invisible submissions as recycle-only. Poll once per scheduled attempt with a nonblocking SyncBackend. The retry budget includes the first attempt. Forward every terminal callback to Host::finish. Copied means private copy submitted and ownership returned, Superseded means released without copying, Retired forbids reuse. Native reacquisition remains mandatory.
- Close the consumer before detaching or remounting. On loss retire outstanding work without touching invalid devices. Host detach settles undelivered leases and drops registrations outside the mailbox lock. Recreate the consumer for the next generation. The adapter owns deferred GPU destruction. Counters satisfy accepted = copied + superseded + retired + pending.
- Run `cargo test --locked -p ruvue-runtime --features texture --test texture`. With Cargo dependencies cached, run `python tools/texture-contract.py PATH_TO_RUVIS` against a v1 checkout. The offline harness checks 1,007 receipts, including one downstream rejection after close. The host accepts 1,007 and the consumer accepts 1,006. The host finishes 1,001 copies, three superseded and three retired with zero pending. This checks ownership and scheduling only.

## Decision

Keep one `<surface :source="preview" />`. A Rust producer provides completed frames. Ruvue owns binding, scheduling and status. Ruvis alone imports, synchronizes and composites. Rendering, decoding, editing, producer resolution and fallback policy stay in the application. JS never sees handles, pointers, pixel data or synchronization objects.

Start with same-process, same-adapter Windows D3D11 via ANGLE. Target no CPU readback during live presentation. Allow one GPU copy into a private texture so the producer can reuse its slot independently of subsequent UI redraws. Direct sampling would hold the slot until GPU completion and complicate dropping and remounting. Defer it until measured. A separate child window remains useful for independent presentation. Use bitmap when portable snapshots or CPU frames matter.

## Dependency and platform boundaries

- The application forwards `texture-d3d11` to both libraries. Ruvue enables the protocol and GLES. Ruvis enables its Windows-only importer in ruvis-gles. Gate any extra Windows bindings and EGL entry points there. Keep the runtime contract free of backend types. No required wgpu, Vulkan SDK, decoder or new default DLL. Preserve existing ANGLE deployment requirements for opt-in builds.
- Feature off by default, including ordinary GLES builds. Cargo feature unification is not permission to activate a device. Require explicit GPU renderer selection and a successful live probe. Never change the renderer based on markup. Propagate the feature through Cargo and generated hosts, include it in cache identity and reject incompatible shared hosts.
- Windows software, missing extensions, mismatched adapters, device fallback and offline rendering cannot consume v1. Keep geometry inspectable and report unavailable pixels. Strict capture must fail explicitly. Applications can supply a separate bitmap source. Never silently read back or return a successful blank capture.
- Linux research path: DMA-BUF planes, DRM formats/modifiers and explicit sync files. macOS research path: IOSurface-backed Metal textures and shared events. Both need a compatible Ruvis compositor and separate hardware validation. Other platforms are uncommitted. Do not reinterpret a GL name or wgpu texture as a portable handle.

## D3D11 adapter

1. **Negotiate on mount.** A synchronous Rust factory returns a source plus a weak producer endpoint, like bitmap. The endpoint receives asynchronous availability, adapter LUID, limits, format and device generation after the host exists. Report compiled capability separately from active support. Never expose the host device or immediate context to application code.
2. **Register once per slot.** Accept a typed owned duplicate of an unnamed NT shared handle, opened with OpenSharedResource1 on the ANGLE device. Validate real resource properties against the descriptor before use. Start with single-sample, one mip, one layer, top-left RGBA8_UNORM, sRGB-encoded color, straight alpha. Match bitmap blending exactly once. Require shared NT handle and keyed mutex flags. Check device dimensions, checked byte budget and at most three registered slots per source, including retiring slots. Reject other formats, MSAA, YUV, HDR, cross-process and cross-adapter input. Keep handles in native Rust only.
3. **Transfer ownership.** Producer acquires key 0, writes and releases key 1 before publishing a generation, slot and strictly increasing sequence. Move a lease with submission. Before acceptance the producer owns rejection cleanup. After acceptance the consumer owns exactly one terminal outcome. Keep one pending latest frame, coalesce wakeups and track displaced leases for recycling within the slot cap. Never overwrite a busy slot.
4. **Consume without blocking UI.** On the rendering thread try AcquireSync(1, 0). On timeout retain the previous private image and schedule bounded retries without spinning. On success copy to compatible private storage, order and flush work according to the interop contract, then ReleaseSync(0). Even skipped frames require the acquire/release handoff. Reuse requires a successful producer acquire, never just a callback. A failed release, abandonment or expired deadline invalidates the slot. Retire unsafe resources without signaling reuse. Verify GPU ordering before promoting the prototype.
5. **Compose and detach.** Expose private storage internally through the ANGLE D3D texture EGL image path. Validate device query, image creation, sampling, orientation, alpha and context ownership. Preserve fit, position, intrinsic sizing, DPI, transforms, clipping, overlap, opacity and UI overlays. Hidden sources recycle pending leases. Unmount stops acceptance and retires resources on the owning thread. Resize requiring new storage, remount and device loss start a new generation. Reject stale writers and request fresh registration. Never replay invalid GPU objects.
6. **Observe.** Report unavailable, incompatible, busy, stale, lost and closed states, backend, dimensions, generation, accepted, superseded, copied, retired and timed-out counts. Distinguish copy completion from display. Exclude raw handles from logs and snapshots.

## Protocol references

[DXGI shared handles](https://learn.microsoft.com/en-us/windows/win32/api/dxgi1_2/nf-dxgi1_2-idxgiresource1-createsharedhandle) · [DXGI keyed mutex](https://learn.microsoft.com/en-us/windows/win32/api/dxgi/nf-dxgi-idxgikeyedmutex-acquiresync) · [ANGLE D3D texture client buffer](https://chromium.googlesource.com/angle/angle/+/main/extensions/EGL_ANGLE_d3d_texture_client_buffer.txt) · [Metal IOSurface](https://developer.apple.com/documentation/metal/mtldevice/maketexture%28descriptor:iosurface:plane:%29) · [Linux DMA-BUF](https://docs.kernel.org/driver-api/dma-buf.html) · [Metal shared events](https://developer.apple.com/documentation/metal/mtlsharedevent) · [D3D11 OpenSharedResource1](https://learn.microsoft.com/en-us/windows/win32/api/d3d11_1/nf-d3d11_1-id3d11device1-opensharedresource1)
