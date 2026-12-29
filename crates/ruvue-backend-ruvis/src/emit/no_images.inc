
type ImageSpec = ();
#[derive(Default)]
struct Images;
impl Images {
    fn background(&mut self,_:&Template,_:&str)->Result<ui::Image,String>{Err("No CSS image resources".into())}
    fn failure(&self,_:&Key)->Option<&str>{None}
    fn wake(&mut self, _: impl Fn() + Send + Sync + 'static) {}
    fn pending(&self) -> bool {false}
    fn pump(&mut self, _: &mut Scene, _: bool) -> Result<Vec<ImageEvent>,String> {Ok(Vec::new())}
}

fn drag_image_uri(_: &Template, _: &Mounted) -> Option<&'static str> { None }
