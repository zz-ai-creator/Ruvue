// A small framed landscape with an interrupted skyline. Only the inline
// layout owns this decoration. The img remains the only target and AX node.
static MARK: std::sync::OnceLock<ui::Image> = std::sync::OnceLock::new();
let image = _visible.then(|| MARK.get_or_init(|| {
    let mut rgba = [0u8; 16 * 16 * 4];
    for (i, pixel) in rgba.chunks_exact_mut(4).enumerate() {
        let (x, y) = ((i % 16) as i32, (i / 16) as i32);
        let color = match (x, y) {
            (0 | 15, 1..=14) | (1..=14, 0 | 15) => [91, 110, 126, 255],
            (1..=14, 1..=14) if (x-11).pow(2) + (y-4).pow(2) <= 3 => [227, 153, 46, 255],
            (1..=14, 1..=14) if (x-5).abs() + 7 <= y && x < 8 => [58, 139, 120, 255],
            (9..=14, 1..=14) if (x-12).abs() + 9 <= y => [46, 116, 149, 255],
            (1..=14, 1..=14) => [231, 241, 248, 255],
            _ => continue,
        };
        pixel.copy_from_slice(&color);
    }
    ui::Image::from_rgba8(16,16,&rgba).expect("fixed RGBA dimensions")
}).clone());
_scene.set_inline_prefix(self.handle,image,[16.,16.]).map_err(|e|format!("Image prefix: {e:?}"))?;
