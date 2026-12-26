//! Turns the icons and the texts of `ui` into tables, so that the program reads no file of the web interface.

mod icons;
mod texts;

use std::{env, error::Error, fs, path::Path};

fn main() -> Result<(), Box<dyn Error>> {
    let interface = Path::new("../ui");
    for folder in ["icons", "texts"] {
        println!(
            "cargo::rerun-if-changed={}",
            interface.join(folder).display()
        );
    }
    println!("cargo::rerun-if-changed=icons");
    let out = env::var("OUT_DIR")?;
    let out = Path::new(&out);
    fs::write(
        out.join("icons.rs"),
        icons::write(&interface.join("icons"), Path::new("icons"))?,
    )?;
    fs::write(
        out.join("texts.rs"),
        texts::write(&interface.join("texts"))?,
    )?;
    Ok(())
}
