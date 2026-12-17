use std::io::Read;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut src = String::new();
    std::io::stdin().read_to_string(&mut src)?;
    ruvue_quickjs::check(&src)?;
    Ok(())
}
