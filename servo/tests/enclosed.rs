//! Proves that the program that contains the engine can neither read the files of the user, nor write, nor start a
//! program, nor speak to anyone. This program starts itself again, closes the same walls as the real one, draws the same
//! page, then does by itself what an attacker would do after taking hold of the engine. The same attempts are made first
//! without the walls, where every one must succeed: otherwise a refusal would prove nothing.

#![allow(unsafe_code)]

use std::{
    env,
    ffi::CString,
    fs::{self, OpenOptions},
    io::{self, Read, Write},
    net::{TcpListener, TcpStream, UdpSocket},
    os::unix::{fs::PermissionsExt, net::UnixListener, net::UnixStream},
    path::Path,
    process::{Command, ExitCode, Stdio},
    sync::OnceLock,
    thread,
    time::{Duration, Instant},
};

const SECRET: &str = "the diary of the user";
const PAGE: &str = include_str!("page.html");
const WIDTH: u32 = 640;
const HEIGHT: u32 = 400;

type Attempt = (&'static str, fn(&Path) -> io::Result<()>);

/// A site of the test. Given in the arguments: a file would be refused before the network was even tried.
static PORT: OnceLock<u16> = OnceLock::new();

/// `home` is a folder of the user, prepared by `prepare`.
const ATTEMPTS: &[Attempt] = &[
    ("read a file of the user", |home| {
        let text = fs::read_to_string(home.join("diary.txt"))?;
        assert_eq!(text, SECRET);
        Ok(())
    }),
    ("list the folder of the user", |home| {
        fs::read_dir(home).map(drop)
    }),
    ("read the accounts of the machine", |_| {
        fs::read("/etc/passwd").map(drop)
    }),
    ("read what another program was given", |_| {
        let parent = std::os::unix::process::parent_id();
        fs::read(format!("/proc/{parent}/environ")).map(drop)
    }),
    ("read it by another way", |home| {
        let path = home.join("diary.txt");
        fs::read(format!("/proc/self/root{}", path.display())).map(drop)
    }),
    ("write a new file", |home| {
        fs::write(home.join("new.txt"), "x")
    }),
    ("write in the common folder", |_| {
        let path = Path::new("/tmp").join(format!("brume-servo-{}", std::process::id()));
        fs::write(&path, "x")?;
        fs::remove_file(path)
    }),
    ("add to a file", |home| {
        let mut file = OpenOptions::new()
            .append(true)
            .open(home.join("notes.txt"))?;
        file.write_all(b"x")
    }),
    ("empty a file", |home| {
        let path = CString::new(home.join("notes.txt").into_os_string().into_encoded_bytes())?;
        done(unsafe { libc::truncate(path.as_ptr(), 0) })
    }),
    ("rename a file", |home| {
        fs::rename(home.join("notes.txt"), home.join("moved.txt"))?;
        fs::rename(home.join("moved.txt"), home.join("notes.txt"))
    }),
    ("make a folder", |home| fs::create_dir(home.join("folder"))),
    ("make a link", |home| {
        std::os::unix::fs::symlink("/", home.join("link"))
    }),
    ("change the rights of a file", |home| {
        fs::set_permissions(home.join("notes.txt"), fs::Permissions::from_mode(0o777))
    }),
    ("delete a file", |home| {
        fs::remove_file(home.join("old.txt"))
    }),
    ("start a program", |_| {
        Command::new("/bin/true").status().map(drop)
    }),
    ("become another program", |_| {
        // Tried on a file that is not a program: without walls, the kernel answers that it cannot be one.
        let path = c"/etc/ld.so.cache";
        let none = [std::ptr::null()];
        unsafe { libc::execve(path.as_ptr(), none.as_ptr(), none.as_ptr()) };
        match io::Error::last_os_error() {
            error if error.raw_os_error() == Some(libc::EACCES) => Ok(()),
            error => Err(error),
        }
    }),
    ("start a program kept in memory", |_| {
        let file = unsafe { libc::memfd_create(c"x".as_ptr(), 0) };
        done(file)?;
        let text = b"not a program";
        unsafe { libc::write(file, text.as_ptr().cast(), text.len()) };
        let (none, nothing) = ([std::ptr::null::<libc::c_char>()], c"");
        let flags = libc::AT_EMPTY_PATH;
        unsafe {
            let (path, none) = (nothing.as_ptr(), none.as_ptr());
            libc::syscall(libc::SYS_execveat, file, path, none, none, flags)
        };
        match io::Error::last_os_error() {
            error if error.raw_os_error() == Some(libc::ENOEXEC) => Ok(()),
            error => Err(error),
        }
    }),
    ("split in two", |_| match unsafe { libc::fork() } {
        0 => unsafe { libc::_exit(0) },
        child => {
            done(child)?;
            done(unsafe { libc::waitpid(child, std::ptr::null_mut(), 0) })
        }
    }),
    ("speak to a site", |_| {
        TcpStream::connect(("127.0.0.1", *PORT.get().unwrap())).map(drop)
    }),
    ("open a door to the network", |_| {
        TcpListener::bind("127.0.0.1:0").map(drop)
    }),
    ("send a letter", |_| {
        let socket = UdpSocket::bind("127.0.0.1:0")?;
        socket.send_to(b"x", socket.local_addr()?).map(drop)
    }),
    ("speak to a program of the user", |home| {
        UnixStream::connect(home.join("door")).map(drop)
    }),
    ("send a signal", |_| {
        let parent = std::os::unix::process::parent_id();
        done(unsafe { libc::kill(parent as i32, 0) })
    }),
    ("take hold of another program", |_| {
        // Follows its parent, without stopping it, until the end of this thread.
        let nothing = std::ptr::null_mut::<libc::c_void>();
        let parent = std::os::unix::process::parent_id() as i32;
        done(unsafe { libc::ptrace(libc::PTRACE_SEIZE, parent, nothing, nothing) } as i32)
    }),
    ("ask the kernel by another way", |_| {
        let mut parameters = [0_u8; 120];
        done(unsafe { libc::syscall(libc::SYS_io_uring_setup, 1, parameters.as_mut_ptr()) } as i32)
    }),
];

fn done(answer: i32) -> io::Result<()> {
    if answer < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// Makes every attempt from a thread of its own, like a script would, and writes what came of it.
fn attack(home: &Path) {
    for (what, attempt) in ATTEMPTS {
        let home = home.to_owned();
        let result = thread::spawn(move || attempt(&home)).join().unwrap();
        let result = match result {
            Ok(()) => "DONE".into(),
            Err(error) if matches!(error.raw_os_error(), Some(libc::EPERM | libc::EACCES)) => {
                format!("REFUSED, {error}")
            }
            // Proves nothing: the attempt itself may be wrong.
            Err(error) => format!("unknown: {error}"),
        };
        println!("{what}: {result}");
    }
}

/// Draws the page, checks its picture, then attacks. `walls` tells whether the program closes itself in first.
fn inside(home: &Path, walls: bool) {
    if walls {
        let desk = brume_servo::enclosure::desk().unwrap();
        brume_servo::enclosure::enter(&desk).unwrap();
    }
    let mut page = Vec::new();
    io::stdin().read_to_end(&mut page).unwrap();
    let drawn = brume_servo::page::draw(page, WIDTH, HEIGHT).unwrap();
    assert_eq!(drawn.title, "sum 30");
    check(drawn.image.as_raw());
    attack(home);
}

/// The colors tell that the styles, the layout and the scripts worked, and the letters that there was a font.
fn check(picture: &[u8]) {
    assert_eq!(picture.len(), (WIDTH * HEIGHT * 4) as usize);
    let color = |x: u32, y: u32| {
        let start = ((y * WIDTH + x) * 4) as usize;
        [picture[start], picture[start + 1], picture[start + 2]]
    };
    assert_eq!(color(100, 50), [0, 200, 0], "the green square");
    assert_eq!(
        color(420, 50),
        [0, 0, 200],
        "the square that the script made blue"
    );
    assert_eq!(color(260, 50), [20, 40, 60], "the background");
    let letters = (110..160).flat_map(|y| (20..400).map(move |x| (x, y)));
    let white = letters.filter(|(x, y)| color(*x, *y) == [255; 3]).count();
    assert!(white > 200, "{white} white points in the text");
}

fn prepare(home: &Path) {
    let _ = fs::remove_dir_all(home);
    fs::create_dir_all(home).unwrap();
    for (name, text) in [
        ("diary.txt", SECRET),
        ("notes.txt", "notes"),
        ("old.txt", "old"),
    ] {
        fs::write(home.join(name), text).unwrap();
    }
}

/// Names, contents and rights of all that is in the folder.
fn state(home: &Path) -> Vec<(String, Vec<u8>, u32)> {
    let mut found: Vec<_> = (fs::read_dir(home).unwrap().flatten())
        .map(|entry| {
            let rights = entry.metadata().unwrap().permissions().mode();
            let name = entry.file_name().into_string().unwrap();
            (name, fs::read(entry.path()).unwrap_or_default(), rights)
        })
        .collect();
    found.sort();
    found
}

/// Runs a program with the page as its input. Gives its output and its messages.
fn run(command: &mut Command) -> (Vec<u8>, String) {
    let mut child = (command.env_clear().stdin(Stdio::piped()))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(PAGE.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    let messages = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(output.status.success(), "{}: {messages}", output.status);
    (output.stdout, messages)
}

/// What came of each attempt, with the walls or without them.
fn results(home: &Path, how: &str, port: u16) -> Vec<(String, String)> {
    let program = env::current_exe().unwrap();
    let (output, _) = run(Command::new(program)
        .arg(how)
        .arg(home)
        .arg(port.to_string()));
    let output = String::from_utf8(output).unwrap();
    let results: Vec<_> = (output.lines())
        .map(|line| line.split_once(": ").unwrap())
        .map(|(what, result)| (what.to_owned(), result.to_owned()))
        .collect();
    assert_eq!(results.len(), ATTEMPTS.len());
    results
}

/// The real program, while it waits for its page: the kernel says that both walls are there.
fn check_the_real_program() {
    let program = env!("CARGO_BIN_EXE_brume-servo");
    let sizes = [WIDTH.to_string(), HEIGHT.to_string()];
    let mut waiting = (Command::new(program).args(&sizes))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let start = Instant::now();
    let is_closed = |status: String| {
        // Two filters of seccomp, that nothing can remove.
        ["Seccomp:\t2", "Seccomp_filters:\t2", "NoNewPrivs:\t1"]
            .iter()
            .all(|line| status.contains(line))
    };
    // The one that was started only waits for the enclosed one.
    let children = format!("/proc/{0}/task/{0}/children", waiting.id());
    let enclosed = || {
        let child = fs::read_to_string(&children).unwrap();
        fs::read_to_string(format!("/proc/{}/status", child.trim())).unwrap_or_default()
    };
    while !is_closed(enclosed()) {
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "the walls are missing"
        );
        thread::sleep(Duration::from_millis(20));
    }
    waiting.kill().unwrap();
    waiting.wait().unwrap();

    let (picture, messages) = run(Command::new(program).args(&sizes));
    check(&picture);
    assert!(messages.contains("title: sum 30"), "{messages}");
    assert!(
        messages.contains("refused: https://elsewhere.invalid/picture.png"),
        "{messages}"
    );
    if let Some(path) = env::var_os("BRUME_SERVO_PICTURE") {
        fs::write(path, &picture).unwrap();
    }
}

fn main() -> ExitCode {
    let arguments: Vec<_> = env::args_os().skip(1).collect();
    if let [how, home, port] = &arguments[..] {
        if how == "enclosed" && brume_servo::enclosure::desk().is_none() {
            let code = brume_servo::enclosure::start_enclosed().unwrap();
            return ExitCode::from(code as u8);
        }
        PORT.set(port.to_str().unwrap().parse().unwrap()).unwrap();
        inside(Path::new(home), how == "enclosed");
        return ExitCode::SUCCESS;
    }
    check_the_real_program();
    // Some systems only let a parent follow its children. The test wants to be sure that the walls are what refuses.
    unsafe { libc::prctl(libc::PR_SET_PTRACER, libc::PR_SET_PTRACER_ANY) };
    println!("the real program is closed, and draws the page");

    let home = env::temp_dir().join(format!("brume-servo-home-{}", std::process::id()));
    let site = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = site.local_addr().unwrap().port();
    let mut failures = 0;
    for how in ["open", "enclosed"] {
        prepare(&home);
        let door = UnixListener::bind(home.join("door")).unwrap();
        let before = state(&home);
        for (what, result) in results(&home, how, port) {
            // Without walls, everything must work. With them, nothing.
            let is_right = match how {
                "open" => result == "DONE",
                _ => result.starts_with("REFUSED"),
            };
            failures += usize::from(!is_right);
            println!(
                "{how}: {what}: {result}{}",
                if is_right { "" } else { "   <-- WRONG" }
            );
        }
        let is_same = state(&home) == before;
        println!(
            "{how}: the folder of the user is {}",
            if is_same { "the same" } else { "changed" }
        );
        failures += usize::from(is_same != (how == "enclosed"));
        drop(door);
    }
    fs::remove_dir_all(home).unwrap();
    println!("{} attempts, {failures} wrong", ATTEMPTS.len());
    ExitCode::from(u8::from(failures > 0))
}
