use ruvue::surface::SurfaceSource;

/// A lifecycle probe. A real presenter would start on attach and stop on detach.
#[ruvue::export]
pub fn create_preview() -> SurfaceSource {
    SurfaceSource::window(|target| match target {
        Some(target) => eprintln!("Attached at {:?}", target.layout().pixels),
        None => eprintln!("Detached"),
    })
}
