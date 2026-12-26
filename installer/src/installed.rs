//! What an installation leaves in its folder.

use std::{fs, path::Path};

use crate::names;

#[cfg(windows)]
mod system {
    pub const PROGRAM: &str = "brume.exe";
    pub const LAUNCHER: &str = PROGRAM;
    pub const UNINSTALLER: &str = "uninstall.exe";
}
#[cfg(target_os = "linux")]
mod system {
    pub const PROGRAM: &str = "brume";
    pub const LAUNCHER: &str = "start.sh";
    pub const UNINSTALLER: &str = "uninstall";
    /// What Windows keeps in its registry.
    pub const REGISTRY: &str = "installation.txt";
}
pub use system::*;

/// Names of the installed files, one per line. The uninstaller removes these files and no other one.
pub const LIST: &str = "installed-files.txt";

/// Reads the list. A name that leads out of the folder is ignored. Without a list, only the program
/// is known.
pub fn read_list(folder: &Path) -> Vec<String> {
    let Ok(list) = fs::read_to_string(folder.join(LIST)) else {
        return vec![PROGRAM.into()];
    };
    list.lines()
        .filter(|name| names::is_safe(name))
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_folder::TestFolder;

    #[test]
    fn a_name_that_leads_elsewhere_is_ignored() {
        let folder = TestFolder::new();
        assert_eq!(read_list(folder.path()), [PROGRAM]);
        let list = "brume\r\n..\\Brume\\settings.json\n../a\nC:\\a\n\nlicenses/a.txt\n";
        fs::write(folder.path().join(LIST), list).unwrap();
        assert_eq!(read_list(folder.path()), ["brume", "licenses/a.txt"]);
    }
}
