//! Embeds the icon, the version and the Windows manifest, which are those of Brume, and the drawings of
//! its interface.

mod art;

use std::{env, path::Path};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo::rerun-if-changed=../assets");
    art::write(Path::new("../ui"), Path::new(&env::var("OUT_DIR")?))?;
    if env::var("CARGO_CFG_TARGET_OS")? != "windows" {
        return Ok(());
    }
    // The installer is started from the downloads folder: a library left there by a web site must not
    // be loaded instead of the one of Windows.
    println!("cargo::rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    let mut resource = winresource::WindowsResource::new();
    // The window looks for the icon number 1.
    resource
        .set_icon_with_id("../assets/brume.ico", "1")
        .set_manifest_file("../assets/brume.manifest")
        .set("FileDescription", "Brume");
    Ok(resource.compile()?)
}
