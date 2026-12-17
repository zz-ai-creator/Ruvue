// Explicit GLES selection requires a successful hardware presentation on every frame.
#[cfg(feature = "gles")]
fn require_hardware(stats: &ui::Stats) {
    if let Some(reason) = &stats.gpu_fallback {
        eprintln!("GLES presentation failed: {reason}");
        std::process::exit(1);
    }
    if stats.gpu_renderer.as_deref().is_none_or(str::is_empty) {
        eprintln!("GLES presentation did not report a hardware renderer");
        std::process::exit(1);
    }
}
