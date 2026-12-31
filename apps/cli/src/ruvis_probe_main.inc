fn main() {
    #[cfg(feature = "native-view")]
    let origin = std::time::Instant::now();
    let args: Vec<_> = std::env::args().collect();
    #[cfg(feature = "native-view")]
    if args.iter().any(|a| a == "--desktop-probe") {
        return desktop_probe::run(origin);
    }
    let smoke = args.iter().any(|a| a == "--smoke");
    let dim = |key: &str, default: u32| {
        args.windows(2)
            .find(|a| a[0] == key)
            .and_then(|a| a[1].parse::<u32>().ok())
            .unwrap_or(default)
    };
    let size = (dim("--width", SIZE.0), dim("--height", SIZE.1));
    #[cfg(feature = "native-view")]
    run_desktop(size, move |_, _, wake, _| {
        if smoke {
            wake.close();
        }
    });
    #[cfg(not(feature = "native-view"))]
    native_desktop(size, smoke);
}
