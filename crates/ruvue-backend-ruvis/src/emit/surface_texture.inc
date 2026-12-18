#[cfg(all(windows, feature = "texture-d3d11", feature = "gles", not(feature = "texture-tree")))]
fn texture_adapter(mut binding: ruvue_runtime::surface::texture::Binding) -> ui::TextureSurface {
    use ruvue_runtime::surface::texture as producer;
    use ruvis::texture as consumer;
    const _: () = assert!(producer::VERSION == consumer::VERSION && producer::SLOTS == consumer::SLOT_COUNT);
    ui::TextureSurface::new(move |ctx: &mut ui::TextureContext<'_>| {
        let generation = ctx.generation();
        binding.set_visible(ctx.visible());
        let offer = producer::Offer {
            version: producer::VERSION,
            device: ctx.device(),
            format: producer::Format::Rgba8,
            max_extent: [16384; 2],
            max_bytes: 256 << 20,
        };
        if let Err(e) = binding.negotiate(generation, offer) {
            eprintln!("Texture negotiation failed: {e:?}");
            return;
        }
        binding.registrations(|slot, handle, size| ctx.register(slot, handle, size));
        let convert = |f: producer::Frame| consumer::Frame {
            generation, slot: f.slot, sequence: f.sequence,
        };
        let visible = ctx.visible();
        if !visible {
            for frame in binding.active() { ctx.supersede(convert(frame)); }
        }
        for (frame, copy) in binding.drain(visible) {
            if let Err(e) = ctx.accept(convert(frame), copy) {
                eprintln!("Texture rejected: {e:?}");
                let _ = binding.finish(frame, producer::Outcome::Retired);
            }
        }
        let pending = ctx.poll(|frame, outcome| {
            if frame.generation != generation { return; }
            let original = binding.active().find(|f| f.slot == frame.slot && f.sequence == frame.sequence);
            if let Some(original) = original {
                let result = match outcome {
                    consumer::Outcome::Copied => producer::Outcome::Copied,
                    consumer::Outcome::Superseded => producer::Outcome::Superseded,
                    consumer::Outcome::Retired => producer::Outcome::Retired,
                };
                if let Err(e) = binding.finish(original, result) {
                    eprintln!("Texture settlement failed: {e:?}");
                }
            }
        });
        if pending { binding.wake(); }
    })
}
