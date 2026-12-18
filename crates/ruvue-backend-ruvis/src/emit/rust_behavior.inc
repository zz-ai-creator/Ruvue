// Generated in a child module so private component declarations stay private.
use super::super::ruvue_runtime::{self,Behavior,Patch,Value,view::{Scalar,Type}};
type Result<T> = ruvue_runtime::Result<T>;
use ruvue_runtime::Error;

pub(in super::super) fn validate(doc:&super::super::Document)->std::result::Result<(),String>{
    use ruvue_runtime::Kind;
    if doc.plan.len()!=doc.kinds.len() || doc.plan.len()!=doc.slots.len(){
        return Err("Invalid Rust plan length".into());
    }
    for (i,(projection,kind)) in doc.plan.iter().zip(doc.kinds).enumerate(){
        if projection.guard.is_some_and(|g|g>=i || !matches!(doc.kinds[g],Kind::Bool)){
            return Err("Invalid Rust view guard".into());
        }
        if !matches!((projection.expr.ty(FIELDS)?, kind),
            (Type::String, Kind::String) | (Type::Int, Kind::Int | Kind::Float) | (Type::Bool, Kind::Bool)){
            return Err("View expression type mismatch".into());
        }
    }
    Ok(())
}

pub(super) struct Root(pub(super) super::State);
impl Root {
    fn get(&self, index:usize)->std::result::Result<Scalar,&'static str>{
        Ok(match index{
            // @read
            _=>return Err("Unregistered Rust projection"),
        })
    }
}
impl Behavior for Root {
    fn action(&mut self,key:&str,_:&[Value])->Result<()> {
        match key {
            // @actions
            _=>return Err(Error::Type(format!("Unknown Rust action {key}"))),
        }
        Ok(())
    }
    fn settle(&mut self)->Result<Patch>{
        let mut cache=vec![None;FIELDS.len()];
        let mut patch=Patch::default();
        for (i,projection) in super::super::document().plan.iter().enumerate(){
            if projection.guard.is_some_and(|g| !matches!(patch.entries[g].1,Value::Bool(true))){
                let value=match super::super::document().kinds[i] {
                    ruvue_runtime::Kind::Bool=>Value::Bool(false),
                    ruvue_runtime::Kind::String=>Value::String(String::new()),
                    _=>Value::Number(0.0),
                };
                patch.entries.push((i,value));
                continue;
            }
            let value=projection.expr.evaluate(&mut |index|{
                let slot=cache.get_mut(index).ok_or("Invalid field index")?;
                if slot.is_none(){*slot=Some(self.get(index)?);}
                Ok(slot.as_ref().unwrap().clone())
            }).map_err(|e|Error::Type(e.into()))?;
            let value=match value{
                Scalar::Bool(x)=>Value::Bool(x),
                Scalar::Int(x)=>Value::Number(x.into()),
                Scalar::String(x)=>Value::String(x),
            };
            patch.entries.push((i,value));
        }
        Ok(patch)
    }
}
pub(in super::super) fn mount(_:ruvue_runtime::Inputs)->Result<(impl Behavior,Patch)>{
    let mut root=Root(/* @init */);
    let initial=root.settle()?;
    Ok((root,initial))
}
