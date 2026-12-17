#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

slint::include_modules!();

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let app = App::new()?;
    // @mount
    app.run()?;
    // @check
    Ok(())
}
