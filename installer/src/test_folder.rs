//! A folder of its own for each test, deleted at the end. Its name has what a path can have: spaces,
//! accents and signs of the command line.

use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicU32, Ordering},
};

#[cfg(windows)]
use std::process::{Command, Stdio};

pub struct TestFolder(PathBuf);

impl TestFolder {
    pub fn new() -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        let name = format!("brume setup & été 'n° 100% {}-{count}", process::id());
        let path = env::temp_dir().join(name);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestFolder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The content of every file under a folder, by its path.
pub fn content_of(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut content = BTreeMap::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(next) = folders.pop() {
        for entry in fs::read_dir(next).unwrap().flatten() {
            if entry.file_type().unwrap().is_dir() {
                folders.push(entry.path());
            } else {
                let path = entry.path().strip_prefix(folder).unwrap().to_owned();
                content.insert(path, fs::read(entry.path()).unwrap());
            }
        }
    }
    content
}

/// Makes a junction, a folder that leads to another one. It does not need any right.
#[cfg(windows)]
pub fn link_folder(link: &Path, target: &Path) {
    let status = Command::new("powershell")
        .args(["-NoProfile", "-Command"])
        .arg("New-Item -ItemType Junction -Path $env:LINK -Value $env:TARGET")
        .envs([("LINK", link), ("TARGET", target)])
        .stdout(Stdio::null())
        .status()
        .unwrap();
    assert!(status.success() && link.is_symlink());
}

#[cfg(target_os = "linux")]
pub fn link_folder(link: &Path, target: &Path) {
    std::os::unix::fs::symlink(target, link).unwrap();
}

/// A program of the system that runs until its input is closed.
pub fn waiting_program() -> PathBuf {
    #[cfg(windows)]
    return crate::platform::folders::system().unwrap().join("sort.exe");
    #[cfg(target_os = "linux")]
    return fs::canonicalize("/bin/cat").unwrap();
}

/// A file that can be neither replaced nor deleted, as long as this value lives.
#[cfg(windows)]
pub struct Held(#[allow(dead_code)] fs::File);

#[cfg(windows)]
impl Held {
    pub fn new(path: &Path) -> Self {
        use std::os::windows::fs::OpenOptionsExt;
        let mut options = fs::File::options();
        Self(options.read(true).share_mode(0).open(path).unwrap())
    }
}

/// On Linux, this is said of the folder, and not to the administrator.
#[cfg(target_os = "linux")]
pub struct Held(PathBuf);

#[cfg(target_os = "linux")]
impl Held {
    pub fn new(path: &Path) -> Self {
        let held = Self(path.parent().unwrap().to_owned());
        held.allow(0o555);
        let probe = held.0.join("probe");
        assert!(
            fs::write(&probe, "").is_err(),
            "these tests do not work as root"
        );
        held
    }

    fn allow(&self, mode: u32) {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&self.0, fs::Permissions::from_mode(mode)).unwrap();
    }
}

#[cfg(target_os = "linux")]
impl Drop for Held {
    fn drop(&mut self) {
        self.allow(0o755);
    }
}

/// What Brume does with its data as long as it runs.
pub fn use_data(data: &Path) -> fs::File {
    #[cfg(windows)]
    return fs::File::open(data.join("engine/Default/Cookies")).unwrap();
    #[cfg(target_os = "linux")]
    {
        let lock = fs::File::create(data.join("lock")).unwrap();
        lock.lock().unwrap();
        lock
    }
}
