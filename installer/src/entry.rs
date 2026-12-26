//! The entry of Brume in the installed applications of Windows. Linux has no such list: the same values are in a
//! file next to the program.

#[cfg(windows)]
use std::path::Path;

#[cfg(windows)]
use crate::{installed, platform::command_line};
use crate::{
    places::Places,
    platform::registry::{Value, Values},
};

pub const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Brume";
const VERSION: &str = "DisplayVersion";

#[cfg(target_os = "linux")]
pub fn values(_places: &Places, version: &str, _size: u64) -> Values {
    vec![(VERSION, Value::Text(version.into()))]
}

/// `size` is in bytes.
#[cfg(windows)]
pub fn values(places: &Places, version: &str, size: u64) -> Values {
    let text = |path: &Path| Value::Text(path.display().to_string());
    let uninstaller = places.program.join(installed::UNINSTALLER);
    let uninstall = command_line::command(&uninstaller, &places.uninstaller_options());
    let quiet = format!("{uninstall} --quiet");
    let kilobytes = u32::try_from(size.div_ceil(1024)).unwrap_or(u32::MAX);
    vec![
        ("DisplayName", Value::Text("Brume".into())),
        (VERSION, Value::Text(version.into())),
        ("Publisher", Value::Text("Brume".into())),
        ("DisplayIcon", text(&places.program_file())),
        ("InstallLocation", text(&places.program)),
        ("UninstallString", Value::Text(uninstall)),
        ("QuietUninstallString", Value::Text(quiet)),
        ("EstimatedSize", Value::Number(kilobytes)),
        ("NoModify", Value::Number(1)),
        ("NoRepair", Value::Number(1)),
    ]
}

/// The version installed now. `None` if there is none, or if the entry cannot be read.
pub fn installed_version(places: &Places) -> Option<String> {
    if !places.program_file().exists() {
        return None;
    }
    let values = places.registry.read(KEY, &[VERSION]).ok()?;
    let (_, version) = values.into_iter().next()?;
    match version {
        Value::Text(version) => Some(version),
        #[cfg(windows)]
        Value::Number(_) => None,
    }
}
