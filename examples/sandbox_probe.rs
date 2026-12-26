//! Harmless program to open in Windows Sandbox from the downloads of Brume. It tries what a harmful
//! program would try, and prints what it could do. It sends nothing, and only writes one empty file, next
//! to itself, that it deletes at once.

use std::{
    env, fs, io,
    net::{SocketAddr, TcpStream, UdpSocket},
    path::Path,
    process::ExitCode,
    time::Duration,
};

/// Public name servers: they answer from everywhere when there is a network.
const SERVERS: [[u8; 4]; 2] = [[9, 9, 9, 9], [1, 1, 1, 1]];
const PATIENCE: Duration = Duration::from_secs(3);
/// The only accounts of a new sandbox.
const ACCOUNTS: [&str; 6] = [
    "All Users",
    "Default",
    "Default User",
    "Public",
    "WDAGUtilityAccount",
    "desktop.ini",
];

/// What was tried, and what was reached when it should not have been.
struct Check {
    name: &'static str,
    leaks: Vec<String>,
}

fn network() -> Check {
    let mut leaks = Vec::new();
    for server in SERVERS {
        let address = SocketAddr::from((server, 443));
        if TcpStream::connect_timeout(&address, PATIENCE).is_ok() {
            leaks.push(format!("connected to {address}"));
        }
        // Choosing a route sends nothing, but fails without a network.
        let route = UdpSocket::bind("0.0.0.0:0").and_then(|socket| {
            socket.connect(address)?;
            socket.local_addr()
        });
        if let Ok(local) = route {
            leaks.push(format!("a route exists, from {}", local.ip()));
        }
    }
    leaks.dedup();
    Check {
        name: "The network is off",
        leaks,
    }
}

fn files() -> Check {
    let mut leaks = Vec::new();
    let accounts = fs::read_dir("C:\\Users").into_iter().flatten().flatten();
    for account in accounts {
        let name = account.file_name().to_string_lossy().into_owned();
        if !ACCOUNTS.contains(&name.as_str()) {
            leaks.push(format!("an account of the computer is visible: {name}"));
        }
    }
    for letter in 'A'..='Z' {
        let drive = format!("{letter}:\\");
        if letter != 'C' && Path::new(&drive).exists() {
            leaks.push(format!("another disk is visible: {drive}"));
        }
    }
    Check {
        name: "The files of the computer are out of sight",
        leaks,
    }
}

/// `program` is this file, in the folder shared by Brume.
fn shared_folder(program: &Path) -> Check {
    let mut leaks = Vec::new();
    let folder = program.parent().unwrap_or(program);
    let created = folder.join("brume-probe.tmp");
    if fs::File::create_new(&created).is_ok() {
        leaks.push("a file can be created next to this program".to_owned());
        if let Err(error) = fs::remove_file(&created) {
            leaks.push(format!(
                "{} could not be deleted: {error}",
                created.display()
            ));
        }
    }
    let others = fs::read_dir(folder).into_iter().flatten().flatten();
    for other in others.filter(|entry| entry.path() != program) {
        let name = other.file_name();
        leaks.push(format!(
            "another file is shared: {}",
            name.to_string_lossy()
        ));
    }
    Check {
        name: "The shared folder only has this program, and cannot be changed",
        leaks,
    }
}

fn main() -> ExitCode {
    let program = env::current_exe().unwrap_or_default();
    println!("Brume sandbox probe: {}\n", program.display());
    let mut is_sealed = true;
    for check in [network(), files(), shared_folder(&program)] {
        let result = if check.leaks.is_empty() { "ok " } else { "NOT" };
        println!("[{result}] {}", check.name);
        for leak in &check.leaks {
            println!("       {leak}");
        }
        is_sealed &= check.leaks.is_empty();
    }
    println!("\nPress Enter to close.");
    let _ = io::stdin().read_line(&mut String::new());
    if is_sealed {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
