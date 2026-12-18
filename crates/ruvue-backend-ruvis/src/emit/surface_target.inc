struct WindowPresentation(ui::SurfaceTarget);
impl ruvue_runtime::surface::Presentation for WindowPresentation {
    fn hwnd(&self) -> isize { self.0.hwnd() }
    fn parent_hwnd(&self) -> isize { self.0.parent_hwnd() }
    fn is_alive(&self) -> bool { self.0.is_alive() }
    fn layout(&self) -> ruvue_runtime::surface::SurfaceLayout {
        let l=self.0.layout();
        ruvue_runtime::surface::SurfaceLayout {
            content:l.content, fitted:l.fitted, clip:l.clip, visible:l.visible,
            intrinsic:l.intrinsic, scale:l.scale, pixels:l.pixels(), local_clip:l.local_clip(),
        }
    }
    fn host_to_source(&self,p:[f32;2])->Option<[f32;2]>{self.0.layout().host_to_source(p)}
    fn source_to_host(&self,p:[f32;2])->Option<[f32;2]>{self.0.layout().source_to_host(p)}
}
