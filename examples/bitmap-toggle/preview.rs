use ruvue::surface::SurfaceSource;

#[ruvue::export]
pub fn preview() -> Result<SurfaceSource, String> {
    let (source, writer) = SurfaceSource::bitmap();
    let mut pixels = [16, 128, 192, 255].repeat(64 * 16);
    pixels.extend([224, 48, 80, 128].repeat(64 * 16));
    writer.submit(64, 32, pixels)?;
    Ok(source)
}
