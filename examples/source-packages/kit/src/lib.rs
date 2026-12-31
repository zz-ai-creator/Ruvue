include!(concat!(env!("OUT_DIR"), "/ruvue_imports.rs"));
mod options;
pub use base::twice;
pub use options::initial;

pub fn label(value: String) -> String {
    format!("Result {value}")
}
