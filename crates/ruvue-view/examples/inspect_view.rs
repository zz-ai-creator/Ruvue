//! Retarget a staged desktop document for the headless benchmark host.
use ruvue_view::binary::{decode, encode};
use std::{env, fs, io::Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let [_, input, output]: [_; 3] = env::args_os()
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| "Usage: inspect_view desktop.rvui inspect.rvui")?;
    let mut view = decode(&fs::read(input)?)?;
    if view.mode != "desktop" || view.renderer != "software" {
        return Err("Expected a desktop software view".into());
    }
    view.mode = "inspect".into();
    let bytes = encode(view)?;
    fs::File::create_new(output)?.write_all(&bytes)?;
    Ok(())
}
