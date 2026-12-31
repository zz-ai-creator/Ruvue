fn main() {
    let args: Vec<_> = std::env::args().collect();
    let smoke = args.iter().any(|a| a == "--smoke");
    let dim = |key: &str, default: u32| {
        args.windows(2)
            .find(|a| a[0] == key)
            .and_then(|a| a[1].parse::<u32>().ok())
            .unwrap_or(default)
    };
    let size = (dim("--width", SIZE.0), dim("--height", SIZE.1));
    #[cfg(feature = "native-view")]
    {
        // Avoid tearing down the native target while the initial frame's
        // observer registrations are in flight. Do not wait for animations
        // to stop before ending a smoke run.
        let mut first = true;
        run_desktop(size, move |_, _, wake, view| {
            if smoke && !view.live.images.pending() {
                if first && (view.bridge.session.worker.busy()
                    || view.bridge.routes.interested(view.bridge.app.pending_web_sources()))
                {
                    first = false;
                    wake.update(Vec::new);
                } else {
                    wake.close();
                }
            }
        });
    }
    #[cfg(not(feature = "native-view"))]
    native_desktop(size, smoke);
}
