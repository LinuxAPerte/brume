//! What the standard library cannot ask of a connection.
#![allow(unsafe_code)]

use std::{ffi::c_void, net::TcpStream, os::fd::AsRawFd};

const SOL_SOCKET: i32 = 1;
const SO_LINGER: i32 = 13;

#[repr(C)]
struct Linger {
    is_on: i32,
    seconds: i32,
}

unsafe extern "C" {
    fn setsockopt(socket: i32, level: i32, name: i32, value: *const c_void, size: u32) -> i32;
}

/// Once closed, `stream` looks broken from the other side, and not ended.
pub fn break_at_close(stream: &TcpStream) {
    let linger = Linger {
        is_on: 1,
        seconds: 0,
    };
    // SAFETY: the socket is open, and the size is the one of the structure that the system reads.
    unsafe {
        setsockopt(
            stream.as_raw_fd(),
            SOL_SOCKET,
            SO_LINGER,
            (&raw const linger).cast(),
            size_of::<Linger>() as u32,
        )
    };
}
