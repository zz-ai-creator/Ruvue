
type ImageSpec = ();
#[derive(Default)]
struct Images;
impl Images {
    fn failure(&self,_:&Key)->Option<&str>{None}
    fn wake(&mut self, _: impl Fn() + Send + Sync + 'static) {}
    fn pending(&self) -> bool {false}
    fn pump(&mut self, _: &mut Scene, _: bool) -> Result<Vec<ImageEvent>,String> {Ok(Vec::new())}
}
