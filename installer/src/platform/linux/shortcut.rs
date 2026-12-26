//! Entries of the menu of the desktop, the `.desktop` files.
//! <https://specifications.freedesktop.org/desktop-entry-spec/latest/>

use std::{
    fs,
    io::{self, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

pub struct Shortcut<'a> {
    pub target: &'a Path,
    pub arguments: &'a [String],
    /// Folder where the program starts.
    pub folder: &'a Path,
}

/// Creates the entry, or replaces it.
pub fn create(path: &Path, shortcut: &Shortcut) -> io::Result<()> {
    let folder = shortcut.target.parent().unwrap_or(shortcut.folder);
    let command = command(shortcut.target, shortcut.arguments);
    let icon = text(&folder.join("brume.png").display().to_string());
    let part = path.with_extension("part");
    let mut file = fs::File::options()
        .write(true)
        .create(true)
        .truncate(true)
        // The files of the desktop folder need this right to be started.
        .mode(0o755)
        .open(&part)?;
    let written = write!(
        file,
        "[Desktop Entry]
Type=Application
Name=Brume
GenericName=Web browser
GenericName[fr]=Navigateur web
Comment=A discreet web browser
Comment[fr]=Navigateur web discret
Exec={command} %u
Icon={icon}
Categories=Network;WebBrowser;
MimeType=x-scheme-handler/http;x-scheme-handler/https;text/html;application/xhtml+xml;
StartupNotify=true
StartupWMClass=brume
Actions=uninstall;

[Desktop Action uninstall]
Name=Uninstall Brume
Name[fr]=Désinstaller Brume
Exec={command} --uninstall
"
    );
    written
        .and_then(|()| file.sync_all())
        .and_then(|()| fs::rename(&part, path))
        .inspect_err(|_| {
            let _ = fs::remove_file(&part);
        })
}

/// Called once an entry of the menu came or went. Without it, some desktops do not offer Brume for the links before the
/// next session. It never changes the browser that opens them.
pub fn tell_desktop(path: &Path) {
    let Some(folder) = path.parent() else {
        return;
    };
    let _ = Command::new("update-desktop-database")
        .arg(folder)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    // It would stay alone in the folder with nothing but its title.
    let cache = folder.join("mimeinfo.cache");
    if fs::read_to_string(&cache).is_ok_and(|text| text.lines().count() <= 1) {
        let _ = fs::remove_file(cache);
    }
}

/// What an entry starts. An error if it does not come from an installation.
pub fn target(path: &Path) -> io::Result<PathBuf> {
    let content = fs::read_to_string(path)?;
    let line = content.lines().find_map(|line| line.strip_prefix("Exec="));
    let quoted = line.and_then(|line| line.trim_start_matches("env ").strip_prefix('"'));
    let mut target = String::new();
    // The file has its own escapes, over those of the command.
    let mut letters = quoted.unwrap_or_default().chars().peekable();
    let mut plain = std::iter::from_fn(|| {
        let letter = letters.next()?;
        (letter != '\\')
            .then_some(letter)
            .or_else(|| letters.next())
    });
    while let Some(letter) = plain.next() {
        match letter {
            '"' => return Ok(target.into()),
            '\\' => target.extend(plain.next()),
            '%' => target.extend(plain.next().filter(|&next| next == '%')),
            _ => target.push(letter),
        }
    }
    Err(io::ErrorKind::InvalidData.into())
}

/// The desktop looks for the program before it reads the codes: with a `%` in its path, `env` is the program.
fn command(program: &Path, arguments: &[String]) -> String {
    let program = program.display().to_string();
    let start = if program.contains('%') { "env " } else { "" };
    let words = std::iter::once(&program).chain(arguments);
    start.to_owned() + &words.map(|word| quoted(word)).collect::<Vec<_>>().join(" ")
}

/// Quoted, then escaped as every text of the file, then without codes.
fn quoted(word: &str) -> String {
    let mut command = String::from("\"");
    for letter in word.chars() {
        if matches!(letter, '"' | '`' | '$' | '\\') {
            command.push('\\');
        }
        command.push(letter);
    }
    command.push('"');
    text(&command).replace('%', "%%")
}

fn text(value: &str) -> String {
    value.replace('\\', "\\\\").replace('\n', "\\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_folder::TestFolder;

    #[test]
    fn a_strange_path_is_found_again() {
        let folder = TestFolder::new();
        let path = folder.path().join("brume.desktop");
        for name in ["start.sh", "a \"b\" `c` $D \\e 100% f/start.sh"] {
            let target = folder.path().join(name);
            let shortcut = Shortcut {
                target: &target,
                arguments: &["--data-dir".into(), "/a b/100%".into()],
                folder: folder.path(),
            };
            create(&path, &shortcut).unwrap();
            assert_eq!(super::target(&path).unwrap(), target);
        }
        assert!(super::target(&folder.path().join("missing")).is_err());
    }

    #[test]
    fn a_command_has_its_escapes() {
        let arguments = ["--data-dir".to_owned(), "/x".to_owned()];
        assert_eq!(
            command(Path::new("/a/start.sh"), &arguments),
            r#""/a/start.sh" "--data-dir" "/x""#
        );
        assert_eq!(
            command(Path::new(r#"/a"b/100%/$c\d"#), &[]),
            r#"env "/a\\"b/100%%/\\$c\\\\d""#
        );
    }
}
