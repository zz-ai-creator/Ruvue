#[derive(Default)]
struct Registrations;
impl Registrations {
    fn remove(&mut self,_:&mut Scene,_:&str)->R {R::Unsupported}
    fn clear(&mut self,_:&mut Scene,_:&str){}
    fn clear_shortcuts(&mut self){}
}
macro_rules! register {
    ($s:ident,$slot:ident,$scope:ident,$ticket:ident,set_drag_source,$new:ident,$h:ident,$data:expr)=>{{
        let _=(&$scope,$ticket);
        $s.set_drag_source($h,Some($data))
    }};
    ($s:ident,$slot:ident,$scope:ident,$ticket:ident,$old:ident,$new:ident,$($arg:expr),*)=>{{
        let _=(&$scope,$ticket);
        $s.$old($($arg),*)
    }};
}
