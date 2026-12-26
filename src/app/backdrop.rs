//! The image that the user puts behind the new tab. Brume keeps its own copy, on this computer.

use std::{fs, io, path::Path};

use super::App;
use crate::{
    platform::dialogs::{self, FileDialog},
    storage::files,
    ui::image_type,
};

const MAX_SIZE: u64 = 40 * 1024 * 1024;

fn copy(from: &Path, to: &Path) -> io::Result<()> {
    if fs::metadata(from)?.len() > MAX_SIZE {
        return Err(io::ErrorKind::FileTooLarge.into());
    }
    let image = fs::read(from)?;
    if image_type(&image).is_none() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    files::write_bytes(to, &image)
}

impl App {
    pub(super) fn choose_backdrop(&mut self) {
        let remote = self.queue.remote();
        let kept = self.icons.backdrop();
        dialogs::ask(&self.window, FileDialog::OpenImage, move |path| {
            let Some(path) = path else { return };
            let copied = copy(&path, &kept);
            remote.run(move |app| match copied {
                Ok(()) => app.icons.backdrop_changed(),
                Err(_) => app.toast("image-unreadable"),
            });
        });
    }

    pub(super) fn remove_backdrop(&mut self) {
        match fs::remove_file(self.icons.backdrop()) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => self.toast("save-failed"),
            _ => self.icons.backdrop_changed(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_image_is_kept() {
        let folder = std::env::temp_dir().join(format!("brume-backdrop-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let (from, to) = (folder.join("chosen"), folder.join("kept"));
        for (content, is_image) in [
            (&b"\x89PNG\r\n\x1a\nrest"[..], true),
            (b"<svg onload='alert(1)'>", false),
            (b"MZ program", false),
            (b"\xff\xd8\xffrest", true),
        ] {
            let _ = fs::remove_file(&to);
            fs::write(&from, content).unwrap();
            assert_eq!(copy(&from, &to).is_ok(), is_image);
            assert_eq!(to.exists(), is_image);
        }
        fs::remove_dir_all(&folder).unwrap();
    }
}
