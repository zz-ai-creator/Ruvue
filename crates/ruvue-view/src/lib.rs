//! Typed view expressions. Only data crosses the compiler/host boundary.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Type {
    Bool,
    Int,
    String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum Scalar {
    Bool(bool),
    Int(i32),
    String(String),
}
impl Scalar {
    pub fn ty(&self) -> Type {
        match self {
            Self::Bool(_) => Type::Bool,
            Self::Int(_) => Type::Int,
            Self::String(_) => Type::String,
        }
    }
    fn text(self) -> String {
        match self {
            Self::Bool(b) => b.to_string(),
            Self::Int(i) => i.to_string(),
            Self::String(s) => s,
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
}
impl Op {
    pub fn result(self, a: Type, b: Type) -> Option<Type> {
        use Op::*;
        if a != b {
            return None;
        }
        match self {
            Eq | Ne => Some(Type::Bool),
            Lt | Le | Gt | Ge if a == Type::Int => Some(Type::Bool),
            And | Or if a == Type::Bool => Some(Type::Bool),
            Add if a == Type::String => Some(Type::String),
            Add | Sub | Mul | Div | Rem if a == Type::Int => Some(Type::Int),
            _ => None,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Expr {
    Read(usize),
    Const(Scalar),
    Text(Vec<Expr>),
    Not(Box<Expr>),
    Binary(Op, Box<Expr>, Box<Expr>),
    Choose(Box<Expr>, Box<Expr>, Box<Expr>),
}

pub type Result<T> = std::result::Result<T, &'static str>;
/// A v-if condition precedes everything in its branch, including nested guards.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Projection {
    pub guard: Option<usize>,
    pub expr: Expr,
}
impl Expr {
    pub fn ty(&self, fields: &[Type]) -> Result<Type> {
        use Type::*;
        match self {
            Self::Read(i) => fields.get(*i).copied().ok_or("Invalid view field"),
            Self::Const(v) => Ok(v.ty()),
            Self::Text(parts) => {
                for x in parts {
                    x.ty(fields)?;
                }
                Ok(String)
            }
            Self::Not(x) if x.ty(fields)? == Bool => Ok(Bool),
            Self::Binary(op, a, b) => op
                .result(a.ty(fields)?, b.ty(fields)?)
                .ok_or("Invalid operand types"),
            Self::Choose(k, a, b) if k.ty(fields)? == Bool => {
                let ty = a.ty(fields)?;
                if ty == b.ty(fields)? {
                    Ok(ty)
                } else {
                    Err("Expected matching branch types")
                }
            }
            _ => Err("Expected boolean condition and matching branch types"),
        }
    }
    pub fn evaluate(&self, read: &mut impl FnMut(usize) -> Result<Scalar>) -> Result<Scalar> {
        use Op::*;
        use Scalar::*;
        match self {
            Self::Read(i) => read(*i),
            Self::Const(v) => Ok(v.clone()),
            Self::Text(parts) => {
                let mut text = std::string::String::new();
                for x in parts {
                    text.push_str(&x.evaluate(read)?.text())
                }
                Ok(String(text))
            }
            Self::Not(x) => match x.evaluate(read)? {
                Bool(b) => Ok(Bool(!b)),
                _ => Err("Expected bool"),
            },
            Self::Choose(k, a, b) => match k.evaluate(read)? {
                Bool(true) => a.evaluate(read),
                Bool(false) => b.evaluate(read),
                _ => Err("Expected bool"),
            },
            Self::Binary(op, a, b) => {
                let left = a.evaluate(read)?;
                if matches!((op, &left), (And, Bool(false)) | (Or, Bool(true))) {
                    return Ok(left);
                }
                let right = b.evaluate(read)?;
                match (op, left, right) {
                    (Eq, a, b) => Ok(Bool(a == b)),
                    (Ne, a, b) => Ok(Bool(a != b)),
                    (And | Or, Bool(_), Bool(b)) => Ok(Bool(b)),
                    (Add, String(mut a), String(b)) => {
                        a.push_str(&b);
                        Ok(String(a))
                    }
                    (op, Int(a), Int(b)) => match op {
                        Lt => return Ok(Bool(a < b)),
                        Le => return Ok(Bool(a <= b)),
                        Gt => return Ok(Bool(a > b)),
                        Ge => return Ok(Bool(a >= b)),
                        Add => a.checked_add(b),
                        Sub => a.checked_sub(b),
                        Mul => a.checked_mul(b),
                        Div => a.checked_div(b),
                        Rem => a.checked_rem(b),
                        _ => return Err("Unexpected integer operation"),
                    }
                    .map(Int)
                    .ok_or("Integer overflow or zero divisor in view expression"),
                    _ => Err("Incompatible operands in view expression"),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn type_checks_both_branches_and_only_reads_the_selected_one() {
        use Expr::*;
        let expr = Choose(Box::new(Read(0)), Box::new(Read(1)), Box::new(Read(2)));
        assert_eq!(expr.ty(&[Type::Bool, Type::Int, Type::Int]), Ok(Type::Int));
        assert!(expr.ty(&[Type::Bool, Type::Int, Type::Bool]).is_err());
        let mut calls = vec![];
        assert_eq!(
            expr.evaluate(&mut |i| {
                calls.push(i);
                Ok(if i == 0 {
                    Scalar::Bool(false)
                } else {
                    Scalar::Int(42)
                })
            }),
            Ok(Scalar::Int(42))
        );
        assert_eq!(calls, [0, 2]);
        let overflow = Binary(
            Op::Add,
            Box::new(Const(Scalar::Int(i32::MAX))),
            Box::new(Const(Scalar::Int(1))),
        );
        assert!(overflow.evaluate(&mut |_| unreachable!()).is_err());
    }
}
