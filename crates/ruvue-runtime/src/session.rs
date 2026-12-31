use crate::{Error, Result, Value};

#[derive(Debug, Clone, Copy)]
pub enum Kind {
    Int,
    Float,
    Bool,
    String,
}
impl Kind {
    pub(crate) fn validate(self, value: &Value) -> Result<()> {
        match (self, value) {
            (Self::Int, Value::Number(x)) if *x == (*x as i32) as f64 => Ok(()),
            (Self::Float, Value::Number(x)) if (*x as f32).is_finite() => Ok(()),
            (Self::Bool, Value::Bool(_)) | (Self::String, Value::String(_)) => Ok(()),
            _ => Err(Error::Type(format!(
                "Expected {}",
                match self {
                    Self::Int => "exact int32",
                    Self::Float => "finite float",
                    Self::String => "string",
                    Self::Bool => "boolean",
                }
            ))),
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq, Clone, Copy)]
pub enum Mode {
    #[default]
    Idle,
    Incremental,
    Batch,
}
#[derive(Debug, Default, PartialEq)]
pub struct Patch {
    pub mode: Mode,
    pub entries: Vec<(usize, Value)>,
    pub packets: usize,
}
