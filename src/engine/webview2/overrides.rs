//! Windows policies that replace the options given to the engine.

use std::path::Path;

use windows::{
    Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_ANY, RegGetValueW,
    },
    core::HSTRING,
};

const ARGUMENTS: &str = r"Software\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments";

/// Tells whether the command line of the engine is replaced for this program. The proxy would be
/// lost with it, and the pages would connect directly.
pub fn replace_arguments() -> bool {
    let program = std::env::current_exe().ok();
    let program = program
        .as_deref()
        .and_then(Path::file_name)
        .and_then(|name| name.to_str());
    [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE]
        .into_iter()
        .any(|root| {
            ["*"]
                .into_iter()
                .chain(program)
                .any(|name| has_value(root, ARGUMENTS, name))
        })
}

fn has_value(root: HKEY, key: &str, name: &str) -> bool {
    // SAFETY: both strings are zero-terminated, and no buffer is given for the value.
    let result = unsafe {
        RegGetValueW(
            root,
            &HSTRING::from(key),
            &HSTRING::from(name),
            RRF_RT_ANY,
            None,
            None,
            None,
        )
    };
    result.is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_only_existing_values() {
        let key = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
        assert!(has_value(HKEY_LOCAL_MACHINE, key, "CurrentBuild"));
        assert!(!has_value(HKEY_LOCAL_MACHINE, key, "brume.exe"));
        assert!(!has_value(
            HKEY_LOCAL_MACHINE,
            &format!(r"{key}\none"),
            "CurrentBuild"
        ));
    }
}
