
type ImageSpec = ();
type FontSpec = ();
fn css_font_declared(_:&[Template],_:&str)->bool{false}
#[derive(Default)]
struct Images {validate_only:bool}
impl Images {
    fn failure(&self,_:&Key)->Option<&str>{None}
    fn wake(&mut self, _: impl Fn() + Send + Sync + 'static) {}
    fn pending(&self) -> bool {false}
    fn pump(&mut self, _: &mut Scene, _: bool) -> Result<Vec<ImageEvent>,String> {Ok(Vec::new())}
}

fn drag_image_uri(_: &Template, _: &Mounted) -> Option<&'static str> { None }
