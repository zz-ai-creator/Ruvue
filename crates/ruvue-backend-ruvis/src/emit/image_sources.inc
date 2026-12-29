@notice
static MARKS: std::sync::OnceLock<[ui::Image;2]> = std::sync::OnceLock::new();
let sources = _visible.then(|| MARKS.get_or_init(|| [
    ui::Image::decode(&@low).expect("embedded 1x PNG"),
    ui::Image::decode(&@high).expect("embedded 2x PNG"),
]).clone());
_scene.set_inline_prefix_sources(self.handle,sources,[16.,16.]).map_err(|e|format!("Image prefix: {e:?}"))?;
