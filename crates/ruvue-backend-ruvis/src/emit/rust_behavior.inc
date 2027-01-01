// Each binding owns ordinary Rust values, including non-Send state.
use super::super::ruvue_runtime::{Error,Result,view::Scalar,native_view::{Component,Emissions}};
fn invalid()->Error { Error::Type("Invalid native component binding".into()) }
struct Parameters { /* @fields */ }
impl Parameters {
    fn from_values(_values:&[Scalar])->Result<Self>{
        Ok(Self{ /* @params */ })
    }
}
struct Instance(/* @state */,Parameters /* @task_field */);
impl Component for Instance {
    // @lifecycle
    // @task_impl
    fn direct_fields(&self)->bool {true}
    fn has_getters(&self)->bool { /* @has_getters */ }
    fn is_getter(&self,index:usize)->bool { [/* @getters */].contains(&index) }
    fn update(&mut self,props:&[Scalar])->Result<()>{
        let next=Parameters::from_values(props)?;
        // @preserve_refs
        self.1=next;
        Ok(())
    }
    fn sparse_rows(&self,field:usize,key:usize,previous:&mut dyn ExactSizeIterator<Item=&[Scalar]>)->Option<Vec<usize>>{
        match field {
            // @sparse_rows
            _=>{let _=(key,previous);None}
        }
    }
    fn window_rows(&self,field:usize,key:usize,range:std::ops::Range<usize>,validate:bool)->Result<Option<(usize,Scalar)>>{
        match (field,key) {
            // @window_rows
            _=>{let _=(range,validate);Ok(None)}
        }
    }
    fn read(&self,index:usize)->Result<Scalar>{
        match index {
            // @read
            _=>Err(invalid())
        }
    }
    fn model_value(&self,index:usize)->Result<Scalar>{
        // @optional_model
        self.read(index)
    }
    fn write(&mut self,index:usize,value:Scalar)->Result<()>{
        match (index,value) {
            // @write
            _=>Err(invalid())
        }
    }
    fn write_row(&mut self,source:usize,path:&[(usize,usize)],value:Scalar)->Result<()>{
        match (source,path,value){
            // @rows
            _=>Err(invalid())
        }
    }
    fn call(&mut self,name:&str,args:&[Scalar])->Result<Emissions>{
        match (name,args){
            // @actions
            _=>Err(invalid())
        }
    }
}
pub(in super::super) fn create(values:&[Scalar],_host:&super::super::ruvue_runtime::app::Host)->Result<Box<dyn Component>>{
    let params=Parameters::from_values(values)?;
    let state=/* @init */;
    Ok(Box::new(Instance(/* @slot */,params /* @task_init */)))
}
