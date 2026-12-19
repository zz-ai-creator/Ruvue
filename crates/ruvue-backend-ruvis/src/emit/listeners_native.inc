#[derive(Default)]
struct Registrations(BTreeMap<String,(u64,ui::ListenerId)>);
impl Registrations {
    fn remove(&mut self,s:&mut Scene,token:&str)->R {
        let ticket=token.parse::<u64>().unwrap_or_default();
        let Some(scope)=self.0.iter().find_map(|(scope,(id,_))|(*id==ticket && ticket!=0).then(||scope.clone())) else{return R::Unchanged};
        if self.clear(s,&scope){R::Applied}else{R::Unchanged}
    }
    fn clear(&mut self,s:&mut Scene,scope:&str)->bool{
        self.0.remove(scope).is_some_and(|(_,id)|s.unlisten(id))
    }
    fn clear_shortcuts(&mut self){self.0.retain(|k,_|!k.starts_with("shortcut:"))}
}
macro_rules! register {
    ($s:ident,$slot:ident,$scope:ident,$ticket:ident,$old:ident,$new:ident,$($arg:expr),*)=>{{
        $s.$new($($arg),*).map(|id|{$slot.registrations.0.insert($scope,($ticket,id));})
    }};
}
