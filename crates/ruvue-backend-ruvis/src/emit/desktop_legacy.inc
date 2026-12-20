
mod system_windows {
    use super::*;
    pub const AVAILABLE:bool=false;
    pub fn attach(_: &desktop::Wake,_:ruvue_runtime::app::Host){}
    pub fn command(_: &desktop::Wake,_:DesktopCommand)->bool{false}
    pub fn run(spec:desktop::WindowSpec)->Result<(),String>{desktop::run_windows(vec![spec])}
}
