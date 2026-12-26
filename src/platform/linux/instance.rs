//! Only one browser may use a data folder: cleaning it while another one runs would destroy data.
//! A second start hands its address over to the first one, through a socket that only this user can open.

use std::{
    collections::hash_map::DefaultHasher,
    env, fs,
    fs::{File, TryLockError},
    hash::{Hash, Hasher},
    io::{Read, Write},
    os::unix::{
        fs::PermissionsExt,
        net::{UnixListener, UnixStream},
    },
    path::{Path, PathBuf},
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};

use super::{
    wake::on_main_thread,
    window::{self, Window},
};
use crate::platform::{Result, window::WindowEvent};

/// Longest time left to a closing browser to erase its data.
const CLOSING_TIMEOUT: Duration = Duration::from_secs(20);
/// Longest time left to the other side of the socket.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(2);
/// Longest address accepted from another start, in bytes.
const MAX_ADDRESS: u64 = 64 * 1024;
const RECEIVED: u8 = 1;

static INCOMING: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Held as long as the data folder is in use.
pub struct Instance {
    /// Unlocked by the system when it is closed, even after a crash.
    _lock: File,
    socket: PathBuf,
}

pub enum Start {
    First(Instance),
    /// The running browser received the address.
    HandedOver,
    /// Another browser holds the data folder and does not answer.
    Busy,
}

pub fn start(data_dir: &Path, address: &str) -> Result<Start> {
    // Just made: many distributions let the other users of the computer read a new folder.
    if fs::read_dir(data_dir)?.next().is_none() {
        fs::set_permissions(data_dir, fs::Permissions::from_mode(0o700))?;
    }
    let lock = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(data_dir.join("lock"))?;
    let socket = socket_of(data_dir);
    let deadline = Instant::now() + CLOSING_TIMEOUT;
    loop {
        match lock.try_lock() {
            Ok(()) => {
                // Left by a browser that crashed.
                let _ = fs::remove_file(&socket);
                return Ok(Start::First(Instance {
                    _lock: lock,
                    socket,
                }));
            }
            Err(TryLockError::WouldBlock) => {}
            Err(TryLockError::Error(error)) => return Err(error.into()),
        }
        if send(&socket, address).is_ok() {
            return Ok(Start::HandedOver);
        }
        if Instant::now() > deadline {
            return Ok(Start::Busy);
        }
        thread::sleep(Duration::from_millis(100));
    }
}

/// In the folder that the system gives to this user alone. The path of a socket must be short, so the one
/// of the data folder is replaced by a number.
fn socket_of(data_dir: &Path) -> PathBuf {
    let folder = data_dir
        .canonicalize()
        .unwrap_or_else(|_| data_dir.to_owned());
    let mut hasher = DefaultHasher::new();
    folder.hash(&mut hasher);
    match env::var_os("XDG_RUNTIME_DIR") {
        Some(own) => PathBuf::from(own).join(format!("brume-{:016x}.sock", hasher.finish())),
        None => folder.join("instance.sock"),
    }
}

fn send(socket: &Path, address: &str) -> std::io::Result<()> {
    let mut stream = UnixStream::connect(socket)?;
    stream.set_read_timeout(Some(ANSWER_TIMEOUT))?;
    stream.set_write_timeout(Some(ANSWER_TIMEOUT))?;
    stream.write_all(address.as_bytes())?;
    stream.shutdown(std::net::Shutdown::Write)?;
    stream.read_exact(&mut [0])
}

fn receive(mut stream: UnixStream) -> std::io::Result<()> {
    stream.set_read_timeout(Some(ANSWER_TIMEOUT))?;
    let mut address = String::new();
    (&stream).take(MAX_ADDRESS).read_to_string(&mut address)?;
    if let Ok(mut incoming) = INCOMING.lock() {
        incoming.push(address);
    }
    on_main_thread(|| window::emit(WindowEvent::Incoming));
    stream.write_all(&[RECEIVED])
}

impl Instance {
    /// From now on, other starts are sent to this browser.
    pub fn accept(&self, _window: &Window) {
        let Ok(listener) = UnixListener::bind(&self.socket) else {
            return;
        };
        // Ends with the program: it only waits.
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let _ = receive(stream);
            }
        });
    }

    /// From now on, other starts wait for the end of this process.
    pub fn refuse(&self, _window: &Window) {
        let _ = fs::remove_file(&self.socket);
    }
}

/// Addresses received since the last call. An empty one only asks for a new tab.
pub fn take_incoming() -> Vec<String> {
    INCOMING
        .lock()
        .map(|mut incoming| std::mem::take(&mut *incoming))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_has_one_owner() {
        let folder = env::temp_dir().join(format!("brume-instance-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let first = start(&folder, "").unwrap();
        assert!(matches!(first, Start::First(_)));
        let mode = fs::metadata(&folder).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
        let other = File::options()
            .write(true)
            .open(folder.join("lock"))
            .unwrap();
        assert!(matches!(other.try_lock(), Err(TryLockError::WouldBlock)));
        drop(first);
        assert!(other.try_lock().is_ok());
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn an_address_goes_through_the_socket() {
        let socket = env::temp_dir().join(format!("brume-{}.sock", std::process::id()));
        let _ = fs::remove_file(&socket);
        let listener = UnixListener::bind(&socket).unwrap();
        let other = thread::spawn(move || receive(listener.accept().unwrap().0));
        send(&socket, "https://example.com/é").unwrap();
        other.join().unwrap().unwrap();
        assert_eq!(take_incoming(), ["https://example.com/é"]);
        fs::remove_file(&socket).unwrap();
    }
}
