//! Why a page could not be shown.

use gtk::{gio, glib, prelude::*};

use crate::engine::LoadError;

/// The engine only gives a number for it.
const BLOCKED_BY_FILTER: i32 = 104;

/// Stopped by the user or by the browser, or turned into a download.
pub(super) fn is_stop(error: &glib::Error) -> bool {
    error.matches(webkit::NetworkError::Cancelled)
        || error.matches(webkit::PolicyError::FrameLoadInterruptedByPolicyChange)
}

pub(super) fn is_refused_by_filters(error: &glib::Error) -> bool {
    error.matches(webkit::PolicyError::__Unknown(BLOCKED_BY_FILTER))
}

pub(super) fn read(error: &glib::Error) -> LoadError {
    if error.is::<gio::TlsError>() {
        return LoadError::Certificate;
    }
    if error.is::<gio::ResolverError>() {
        return match gio::NetworkMonitor::default().is_network_available() {
            true => LoadError::NameNotFound,
            false => LoadError::Offline,
        };
    }
    if error.matches(soup::SessionError::TooManyRedirects) {
        return LoadError::TooManyRedirects;
    }
    match error.kind::<gio::IOErrorEnum>() {
        Some(gio::IOErrorEnum::HostNotFound) => LoadError::NameNotFound,
        Some(gio::IOErrorEnum::ConnectionRefused | gio::IOErrorEnum::HostUnreachable) => {
            LoadError::Refused
        }
        Some(gio::IOErrorEnum::NetworkUnreachable) => LoadError::Offline,
        Some(gio::IOErrorEnum::TimedOut) => LoadError::Timeout,
        Some(gio::IOErrorEnum::BrokenPipe | gio::IOErrorEnum::PartialInput) => {
            LoadError::Interrupted
        }
        _ => LoadError::Other,
    }
}
