// Explicit GPU selection requires a successful hardware presentation on every frame.
#[cfg(feature = "gpu")]
fn require_hardware(stats: &ui::Stats) {
    if let Some(reason) = &stats.gpu_fallback {
        eprintln!("GPU presentation failed: {reason}");
        std::process::exit(1);
    }
    if !stats.hardware_accelerated() {
        eprintln!("GPU presentation did not report a hardware renderer");
        std::process::exit(1);
    }
}
