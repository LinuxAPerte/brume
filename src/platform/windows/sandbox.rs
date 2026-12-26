//! Windows Sandbox: a Windows that starts empty and forgets everything when it is closed.

use std::{
    ffi::OsString,
    io,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
    process::{Child, Command},
};

use windows::Win32::{
    Foundation::CloseHandle,
    System::{
        Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
            TH32CS_SNAPPROCESS,
        },
        SystemInformation::GetSystemDirectoryW,
    },
};

/// Folder of the shared file inside of the sandbox, on the desktop of its only user.
const INSIDE: &str = r"C:\Users\WDAGUtilityAccount\Desktop\Brume";

/// The programs that show a sandbox. Its service can stay for a while after them.
const WINDOWS: [&str; 3] = [
    "WindowsSandbox.exe",
    "WindowsSandboxClient.exe",
    "WindowsSandboxRemoteSession.exe",
];

/// The program of the sandbox. It only exists when the user has turned the feature on.
pub fn program() -> Option<PathBuf> {
    let mut path = [0; 260];
    // SAFETY: the length of the buffer is given by the slice.
    let length = unsafe { GetSystemDirectoryW(Some(&mut path)) } as usize;
    let folder = OsString::from_wide(path.get(..length)?);
    let program = Path::new(&folder).join("WindowsSandbox.exe");
    program.is_file().then_some(program)
}

/// Everything that the sandbox could share with the computer. Each option is written, because the
/// default value of several of them is to share.
pub fn configuration(shared: &Path, network: bool) -> String {
    let network = if network { "Enable" } else { "Disable" };
    let shared = escape(&shared.to_string_lossy());
    format!(
        "<Configuration>\r\n  \
           <vGPU>Disable</vGPU>\r\n  \
           <Networking>{network}</Networking>\r\n  \
           <MappedFolders>\r\n    \
             <MappedFolder>\r\n      \
               <HostFolder>{shared}</HostFolder>\r\n      \
               <SandboxFolder>{INSIDE}</SandboxFolder>\r\n      \
               <ReadOnly>true</ReadOnly>\r\n    \
             </MappedFolder>\r\n  \
           </MappedFolders>\r\n  \
           <AudioInput>Disable</AudioInput>\r\n  \
           <VideoInput>Disable</VideoInput>\r\n  \
           <ProtectedClient>Enable</ProtectedClient>\r\n  \
           <PrinterRedirection>Disable</PrinterRedirection>\r\n  \
           <ClipboardRedirection>Disable</ClipboardRedirection>\r\n\
         </Configuration>\r\n"
    )
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Starts a sandbox with the configuration written in a file.
pub fn start(program: &Path, configuration: &Path) -> io::Result<Child> {
    Command::new(program).arg(configuration).spawn()
}

/// Whether a sandbox is on screen. Windows only accepts one at a time.
pub fn is_open() -> bool {
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    // SAFETY: the list is only read between its creation and its end, and `entry` has its size.
    unsafe {
        let Ok(list) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return false;
        };
        let mut next = Process32FirstW(list, &mut entry);
        let mut is_found = false;
        while next.is_ok() && !is_found {
            let end = entry.szExeFile.iter().position(|&unit| unit == 0);
            let name = String::from_utf16_lossy(&entry.szExeFile[..end.unwrap_or_default()]);
            is_found = WINDOWS
                .iter()
                .any(|window| name.eq_ignore_ascii_case(window));
            next = Process32NextW(list, &mut entry);
        }
        let _ = CloseHandle(list);
        is_found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_is_cut_and_only_one_folder_is_shared() {
        let shared = Path::new(r"C:\Users\Zoé & <Co>'s\file");
        let text = configuration(shared, false);
        for option in [
            "<vGPU>Disable</vGPU>",
            "<Networking>Disable</Networking>",
            "<AudioInput>Disable</AudioInput>",
            "<VideoInput>Disable</VideoInput>",
            "<ProtectedClient>Enable</ProtectedClient>",
            "<PrinterRedirection>Disable</PrinterRedirection>",
            "<ClipboardRedirection>Disable</ClipboardRedirection>",
            "<ReadOnly>true</ReadOnly>",
            r"<HostFolder>C:\Users\Zoé &amp; &lt;Co&gt;&apos;s\file</HostFolder>",
        ] {
            assert_eq!(text.matches(option).count(), 1, "{option}");
        }
        assert_eq!(text.matches("<MappedFolder>").count(), 1);
        // Nothing starts by itself inside.
        assert!(!text.contains("Command") && !text.contains("Default"));
        let open = configuration(shared, true);
        assert_eq!(
            open.replace("<Networking>Enable<", "<Networking>Disable<"),
            text
        );
    }
}
