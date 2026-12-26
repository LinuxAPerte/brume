//! Tells whether the SOCKS5 proxy answers. This is only information for the user: the engine never
//! connects without the proxy, whatever this check says.

use std::{
    io::{self, Read, Write},
    net::{TcpStream, ToSocketAddrs},
    time::Duration,
};

const TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, Copy, PartialEq, Default, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProxyState {
    #[default]
    Off,
    Checking,
    Connected,
    /// Nothing can be opened until the proxy is back.
    Unreachable,
}

/// Connects to the proxy and asks for a session without a password. Blocks for a few seconds.
pub fn check(host: &str, port: u16) -> io::Result<()> {
    let address = (host, port)
        .to_socket_addrs()?
        .next()
        .ok_or_else(|| io::Error::from(io::ErrorKind::AddrNotAvailable))?;
    let mut stream = TcpStream::connect_timeout(&address, TIMEOUT)?;
    stream.set_read_timeout(Some(TIMEOUT))?;
    stream.set_write_timeout(Some(TIMEOUT))?;
    // Version 5, one method proposed: no authentication.
    stream.write_all(&[5, 1, 0])?;
    let mut answer = [0; 2];
    stream.read_exact(&mut answer)?;
    if answer == [5, 0] {
        Ok(())
    } else {
        Err(io::ErrorKind::InvalidData.into())
    }
}

#[cfg(test)]
mod tests {
    use std::{net::TcpListener, thread};

    use super::*;

    fn server(answer: &'static [u8]) -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut greeting = [0; 3];
            stream.read_exact(&mut greeting).unwrap();
            assert_eq!(greeting, [5, 1, 0]);
            stream.write_all(answer).unwrap();
        });
        port
    }

    #[test]
    fn recognises_a_socks5_proxy() {
        assert!(check("127.0.0.1", server(&[5, 0])).is_ok());
    }

    #[test]
    fn refuses_anything_else() {
        assert!(check("127.0.0.1", server(&[5, 0xff])).is_err());
        assert!(check("127.0.0.1", server(b"HT")).is_err());
        assert!(check("127.0.0.1", server(b"")).is_err());
        let closed = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        assert!(check("127.0.0.1", closed).is_err());
    }
}
