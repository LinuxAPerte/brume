//! The process of the browser.
#![allow(unsafe_code)]

use std::{
    env,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

use gtk::glib;

/// Set to `1` to draw everything without the graphics card.
const SOFTWARE: &str = "BRUME_SOFTWARE";

/// Whether the user asked to do without the graphics card.
pub fn is_software() -> bool {
    env::var_os(SOFTWARE).is_some_and(|value| value == "1")
}

/// Whether the system lets this program make the boxes where the engine closes the pages.
pub fn can_isolate_pages() -> bool {
    // In a Flatpak, the engine asks the system for these boxes. It opens the pages without one, and says nothing, when
    // this exact command fails: `isFlatpakSpawnUsable` in its sources.
    let (program, arguments): (_, &[&str]) = if Path::new("/.flatpak-info").exists() {
        let missing = "--sandbox-expose-path-ro-try=/this_path_doesnt_exist";
        ("flatpak-spawn", &["--sandbox", missing, "echo"])
    } else {
        let what = &[
            "--unshare-user",
            "--unshare-pid",
            "--ro-bind",
            "/",
            "/",
            "true",
        ];
        ("bwrap", what)
    };
    Command::new(program)
        .args(arguments)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// Answers `packaging/linux/start.sh`, which puts the program on the computer.
fn answer_installer() {
    let answer = match env::args().nth(1).as_deref() {
        Some("--check-box") => (if can_isolate_pages() { "yes" } else { "no" }).into(),
        Some("--engine") => crate::engine::environment::installed_version()
            .unwrap_or_default()
            .into_bytes(),
        Some("--icon") => icon(env::args().nth(2).as_deref()).to_vec(),
        _ => return,
    };
    let written = std::io::stdout().write_all(&answer);
    std::process::exit(written.is_err().into());
}

/// Each small size has its own drawing: the desktop would make a blurred one of the large icon.
fn icon(size: Option<&str>) -> &'static [u8] {
    match size {
        Some("16") => include_bytes!("../../../assets/icons/16.png"),
        Some("24") => include_bytes!("../../../assets/icons/24.png"),
        Some("32") => include_bytes!("../../../assets/icons/32.png"),
        Some("48") => include_bytes!("../../../assets/icons/48.png"),
        Some("64") => include_bytes!("../../../assets/icons/64.png"),
        Some("128") => include_bytes!("../../../assets/icons/128.png"),
        _ => include_bytes!("../../../assets/brume.png"),
    }
}

/// Prepares the process. Must be called first, before any other thread exists.
pub fn prepare() {
    answer_installer();
    // The engine reads its options from these variables, one of which removes the isolation of the pages.
    let engine_variables: Vec<_> = env::vars_os()
        .map(|(name, _)| name)
        .filter(|name| name.to_string_lossy().starts_with("WEBKIT_"))
        .collect();
    for name in engine_variables {
        // SAFETY: no other thread is running yet.
        unsafe { env::remove_var(name) };
    }
    if is_software() {
        for (name, value) in [
            ("WEBKIT_DISABLE_COMPOSITING_MODE", "1"),
            ("WEBKIT_DISABLE_DMABUF_RENDERER", "1"),
            ("LIBGL_ALWAYS_SOFTWARE", "1"),
            ("GSK_RENDERER", "cairo"),
        ] {
            // SAFETY: no other thread is running yet.
            unsafe { env::set_var(name, value) };
        }
    }
    glib::set_prgname(Some("brume"));
    glib::set_application_name("Brume");
}

unsafe extern "C" {
    fn malloc_trim(pad: usize) -> i32;
}

/// Gives the freed memory back to the computer. The C library keeps it otherwise, hundreds of megabytes after
/// the filter lists were read.
pub fn give_memory_back() {
    // SAFETY: this function of the C library can be called at any time, from any thread.
    unsafe { malloc_trim(0) };
}

/// The engine has no process of its own to end: the ones of the pages stop with their views.
pub fn terminate(_id: u32) {}
