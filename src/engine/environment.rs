//! Options of the engine, chosen by the user.

use std::path::PathBuf;

pub use super::backend::environment::{Environment, accepts_folder, installed_version};

pub struct Options {
    #[cfg_attr(
        target_os = "linux",
        expect(dead_code, reason = "WebKitGTK writes nothing on the disk")
    )]
    /// Folder where the engine keeps its data. Only one set of options can use it at a time.
    pub folder: PathBuf,
    /// Host and port of a SOCKS5 proxy that must carry all the traffic.
    pub proxy: Option<Proxy>,
    /// Language of the engine and of the `Accept-Language` header, or the one of Windows.
    pub language: Option<String>,
    #[cfg_attr(
        target_os = "linux",
        expect(dead_code, reason = "only used by the tests of the Windows engine")
    )]
    pub debugging_port: Option<u16>,
    #[cfg_attr(
        target_os = "linux",
        expect(dead_code, reason = "only used by the measures of the Windows engine")
    )]
    /// Added to the command line of the engine, unless there is a proxy.
    pub more: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Proxy {
    pub host: String,
    pub port: u16,
}
