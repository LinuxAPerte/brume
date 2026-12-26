//! The only way out of a bubble: a SOCKS5 server on this computer, for one tab. Once it is cut, what
//! was open is closed, nothing passes any more, and it cannot be opened again.

use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, Ipv6Addr, Shutdown, SocketAddr, TcpListener, TcpStream},
    sync::{Arc, Mutex, MutexGuard, PoisonError, Weak},
    thread,
    time::Duration,
};

#[cfg(target_os = "linux")]
use crate::platform::socket;

const GREETING_TIMEOUT: Duration = Duration::from_secs(10);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
/// Connections of one bubble at the same time. Each one takes two files and two threads of Brume itself: with no
/// limit, a page can take them all, and the whole browser stops.
const MAX_CLIENTS: usize = 100;
/// Before the next client, when the system has just refused one.
const REFUSED_PAUSE: Duration = Duration::from_millis(100);

/// Answers of the protocol.
const ACCEPTED: u8 = 0;
const FORBIDDEN: u8 = 2;
const UNREACHABLE: u8 = 4;

/// How the cut closes the side of the page. On Linux the engine takes a connection that ends for a whole
/// file: nothing more is read, and `pass` breaks the rest.
const PAGE_SIDE: Shutdown = if cfg!(target_os = "linux") {
    Shutdown::Read
} else {
    Shutdown::Both
};

type Refused = Box<dyn Fn(String) + Send + Sync>;

pub struct Relay {
    address: SocketAddr,
    shared: Arc<Shared>,
}

struct Shared {
    wires: Mutex<Wires>,
    /// Another SOCKS5 server that must stay on the way.
    next: Option<SocketAddr>,
    refused: Refused,
}

#[derive(Default)]
struct Wires {
    is_cut: bool,
    is_over: bool,
    next_id: u64,
    /// Both sides of each connection. Never copies: Windows sometimes takes the copy of a new connection for
    /// one that is not open, and refuses to close it.
    open: Vec<(u64, Arc<TcpStream>, Shutdown)>,
}

impl Relay {
    /// Calls `refused` with each host that the page wants to reach after the cut.
    pub fn start(
        next: Option<SocketAddr>,
        refused: impl Fn(String) + Send + Sync + 'static,
    ) -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let address = listener.local_addr()?;
        let shared = Arc::new(Shared {
            wires: Mutex::default(),
            next,
            refused: Box::new(refused),
        });
        let server = shared.clone();
        thread::spawn(move || {
            let mut clients = Vec::new();
            for client in listener.incoming() {
                if server.wires().is_over {
                    return;
                }
                let Ok(client) = client else {
                    thread::sleep(REFUSED_PAUSE);
                    continue;
                };
                // The thread holds the only other copy of its place.
                clients.retain(|place: &Weak<()>| place.strong_count() > 0);
                if clients.len() >= MAX_CLIENTS {
                    continue;
                }
                let place = Arc::new(());
                clients.push(Arc::downgrade(&place));
                let server = server.clone();
                let started = thread::Builder::new().spawn(move || {
                    let _place = place;
                    let _ = server.serve(client);
                });
                if started.is_err() {
                    thread::sleep(REFUSED_PAUSE);
                }
            }
        });
        Ok(Self { address, shared })
    }

    pub fn port(&self) -> u16 {
        self.address.port()
    }

    /// Nothing that the page sends leaves any more when this function returns. A connection that was being
    /// opened may still end its first exchange with the site: it carries nothing of the page.
    pub fn cut(&self) {
        self.shared.wires().cut();
    }
}

impl Drop for Relay {
    fn drop(&mut self) {
        let mut wires = self.shared.wires();
        wires.cut();
        wires.is_over = true;
        drop(wires);
        // Wakes the thread that waits for a client, so that it ends.
        let _ = TcpStream::connect_timeout(&self.address, Duration::from_secs(1));
    }
}

impl Wires {
    fn cut(&mut self) {
        self.is_cut = true;
        for (_, wire, side) in self.open.drain(..) {
            let _ = wire.shutdown(side);
        }
    }

    /// Notes a connection, or closes it when it comes after the cut.
    fn add(&mut self, wire: &Arc<TcpStream>, side: Shutdown) -> io::Result<u64> {
        if self.is_cut {
            let _ = wire.shutdown(Shutdown::Both);
            return Err(io::ErrorKind::ConnectionAborted.into());
        }
        self.next_id += 1;
        self.open.push((self.next_id, wire.clone(), side));
        Ok(self.next_id)
    }
}

impl Shared {
    fn wires(&self) -> MutexGuard<'_, Wires> {
        self.wires.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn serve(&self, mut client: TcpStream) -> io::Result<()> {
        client.set_read_timeout(Some(GREETING_TIMEOUT))?;
        let mut head = [0; 2];
        client.read_exact(&mut head)?;
        let mut methods = vec![0; usize::from(head[1])];
        client.read_exact(&mut methods)?;
        if head[0] != 5 || !methods.contains(&0) {
            return client.write_all(&[5, 0xff]);
        }
        client.write_all(&[5, 0])?;

        let target = Target::read(&mut client)?;
        if self.wires().is_cut {
            (self.refused)(target.host);
            return answer(&client, FORBIDDEN);
        }
        let Ok(server) = self.connect(&target) else {
            return answer(&client, UNREACHABLE);
        };
        client.set_read_timeout(None)?;
        let (client, server) = (Arc::new(client), Arc::new(server));
        // The server first: it is the one that must never stay open after the cut.
        let server_id = self.wires().add(&server, Shutdown::Both)?;
        let client_id = self.wires().add(&client, PAGE_SIDE)?;
        if answer(&client, ACCEPTED).is_ok() {
            self.pass(&client, &server);
        }
        let mut wires = self.wires();
        wires
            .open
            .retain(|(id, ..)| *id != server_id && *id != client_id);
        Ok(())
    }

    /// Carries both directions until one side closes.
    fn pass(&self, client: &TcpStream, server: &TcpStream) {
        // There, the cut does not wake what waits to write to the page.
        #[cfg(target_os = "linux")]
        let _ = client.set_write_timeout(Some(Duration::from_millis(300)));
        thread::scope(|scope| {
            scope.spawn(|| {
                if self.carry(server, client).is_ok() {
                    let _ = client.shutdown(Shutdown::Both);
                    return;
                }
                // The engine would take a file cut short for a whole one.
                #[cfg(target_os = "linux")]
                socket::break_at_close(client);
                let _ = client.shutdown(PAGE_SIDE);
            });
            let _ = self.carry(client, server);
            let _ = server.shutdown(Shutdown::Write);
        });
    }

    /// Carries what `from` sends until its end. The cut is checked before each write, even if a connection
    /// failed to close.
    fn carry(&self, mut from: &TcpStream, mut to: &TcpStream) -> io::Result<()> {
        let mut bytes = [0; 16 * 1024];
        loop {
            let length = match from.read(&mut bytes) {
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                read => read?,
            };
            let mut rest = &bytes[..length];
            loop {
                if self.wires().is_cut {
                    return Err(io::ErrorKind::ConnectionAborted.into());
                }
                if rest.is_empty() {
                    break;
                }
                match to.write(rest) {
                    Ok(sent) => rest = &rest[sent..],
                    Err(error)
                        if matches!(
                            error.kind(),
                            io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                        ) => {}
                    Err(error) => return Err(error),
                }
            }
            if length == 0 {
                return Ok(());
            }
        }
    }

    fn connect(&self, target: &Target) -> io::Result<TcpStream> {
        let Some(next) = self.next else {
            return target.connect();
        };
        let mut server = TcpStream::connect_timeout(&next, CONNECT_TIMEOUT)?;
        server.set_read_timeout(Some(CONNECT_TIMEOUT))?;
        server.write_all(&[5, 1, 0])?;
        let mut accepted = [0; 2];
        server.read_exact(&mut accepted)?;
        if accepted != [5, 0] {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        server.write_all(&target.request)?;
        let mut head = [0; 3];
        server.read_exact(&mut head)?;
        read_address(&mut server, &mut Vec::new())?;
        if head[1] != ACCEPTED {
            return Err(io::ErrorKind::ConnectionRefused.into());
        }
        server.set_read_timeout(None)?;
        Ok(server)
    }
}

/// Where the engine wants to go.
struct Target {
    host: String,
    port: u16,
    /// The same question, for the next server.
    request: Vec<u8>,
}

impl Target {
    fn read(client: &mut TcpStream) -> io::Result<Self> {
        let mut request = vec![0; 3];
        client.read_exact(&mut request)?;
        let (host, port) = read_address(client, &mut request)?;
        // Only connections are served: no server and no datagram.
        if request[..2] != [5, 1] {
            return Err(io::ErrorKind::Unsupported.into());
        }
        Ok(Self {
            host,
            port,
            request,
        })
    }

    fn connect(&self) -> io::Result<TcpStream> {
        let mut last = io::ErrorKind::HostUnreachable.into();
        let found = std::net::ToSocketAddrs::to_socket_addrs(&(self.host.as_str(), self.port))?;
        for address in found {
            match TcpStream::connect_timeout(&address, CONNECT_TIMEOUT) {
                Ok(server) => return Ok(server),
                Err(error) => last = error,
            }
        }
        Err(last)
    }
}

/// Reads a host and a port, and keeps their bytes in `copy`.
fn read_address(stream: &mut TcpStream, copy: &mut Vec<u8>) -> io::Result<(String, u16)> {
    let mut read = |length: usize| -> io::Result<Vec<u8>> {
        let mut bytes = vec![0; length];
        stream.read_exact(&mut bytes)?;
        copy.extend(&bytes);
        Ok(bytes)
    };
    let invalid = |_| io::Error::from(io::ErrorKind::InvalidData);
    let host = match read(1)?[0] {
        1 => Ipv4Addr::from(<[u8; 4]>::try_from(read(4)?).map_err(invalid)?).to_string(),
        3 => {
            let length = read(1)?[0];
            String::from_utf8(read(length.into())?).map_err(|_| io::ErrorKind::InvalidData)?
        }
        4 => Ipv6Addr::from(<[u8; 16]>::try_from(read(16)?).map_err(invalid)?).to_string(),
        _ => return Err(io::ErrorKind::InvalidData.into()),
    };
    let port = read(2)?;
    Ok((host, u16::from_be_bytes([port[0], port[1]])))
}

fn answer(mut client: &TcpStream, code: u8) -> io::Result<()> {
    client.write_all(&[5, code, 0, 1, 0, 0, 0, 0, 0, 0])
}

#[cfg(test)]
mod tests;
