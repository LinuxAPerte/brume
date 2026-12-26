//! What happens in a view, in the words of the browser.

use super::{
    dialogs::ScriptDialog,
    downloads::{DownloadRequest, FileCheck},
    outgoing::OutgoingRequest,
    requests::{ContextMenuRequest, NewWindowRequest, PermissionRequest},
    sign_in::SignInRequest,
};

pub struct OutsideLink {
    pub address: String,
    /// Address or origin of the page that asks, empty when it has none.
    pub from: String,
    pub by_user: bool,
}

pub enum ViewEvent {
    NavigationStarted(Navigation),
    /// The page begins to arrive. It is only a message of the engine when `is_error` is true.
    ContentLoading {
        id: u64,
        is_error: bool,
    },
    /// The identity of the site could not be verified: the navigation is about to fail.
    /// The certificate of this address cannot be trusted. It can be the one of a part of the page.
    CertificateRefused(String),
    NavigationCompleted {
        id: u64,
        error: Option<LoadError>,
    },
    UrlChanged(String),
    HistoryChanged {
        back: bool,
        forward: bool,
    },
    TitleChanged(String),
    /// PNG image, empty when the page has no icon.
    IconChanged(Vec<u8>),
    AudioChanged {
        playing: bool,
        muted: bool,
    },
    #[cfg_attr(
        target_os = "linux",
        expect(dead_code, reason = "pages cannot share the screen on Linux yet")
    )]
    /// The page is about to show the screen of the user to others.
    ScreenShared,
    FullscreenChanged(bool),
    ZoomChanged(f64),
    FindChanged {
        current: u32,
        total: u32,
    },
    Focused,
    NewWindow(NewWindowRequest),
    Permission(PermissionRequest),
    Dialog(ScriptDialog),
    /// A server wants a password: the one of the page, of a part of the page, or a proxy.
    SignIn(SignInRequest),
    /// The page wants to open an address that belongs to another application.
    OutsideLink(OutsideLink),
    ContextMenu(ContextMenuRequest),
    Download(DownloadRequest),
    /// Only after `View::hold_requests`.
    #[cfg_attr(
        target_os = "linux",
        expect(dead_code, reason = "only Windows holds requests")
    )]
    Outgoing(OutgoingRequest),
    #[cfg_attr(
        target_os = "linux",
        expect(dead_code, reason = "files are looked at by the tools of Windows")
    )]
    FileCheck(FileCheck),
    /// JSON sent by the scripts of a view that accepts messages.
    Message(String),
    CloseRequested,
    Failed(Failure),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Navigation {
    /// Found again in the events that follow. Redirections keep the same one.
    pub id: u64,
    pub url: String,
    pub redirected: bool,
    pub by_user: bool,
    /// Sends what the user wrote in a form.
    pub sends_form: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LoadError {
    Certificate,
    NameNotFound,
    Offline,
    Refused,
    Timeout,
    Interrupted,
    TooManyRedirects,
    /// A folder of the network, which does not go through a proxy.
    Share,
    /// The site wants a password.
    SignIn,
    ProxySignIn,
    #[cfg_attr(
        windows,
        expect(dead_code, reason = "a page cannot do this to WebView2")
    )]
    /// The page being left went elsewhere each time that this one was opened.
    HeldBack,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Failure {
    #[cfg_attr(
        target_os = "linux",
        expect(dead_code, reason = "WebKitGTK has no process shared by all the views")
    )]
    /// The whole engine stopped: every view is dead.
    Engine,
    /// The process of this page stopped.
    Page,
    #[cfg_attr(
        target_os = "linux",
        expect(dead_code, reason = "the browser has nothing to do for such a page")
    )]
    Unresponsive,
}

/// The keys that Brume uses for itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Key {
    /// Always a capital.
    Letter(char),
    Digit(u8),
    /// F1 is 1.
    Function(u8),
    Tab,
    Escape,
    PageUp,
    PageDown,
    Left,
    Right,
    Plus,
    Minus,
    Comma,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeyPress {
    pub key: Key,
    pub control: bool,
    pub shift: bool,
    pub alt: bool,
}

/// Receives what happens in a view.
pub trait ViewClient {
    fn event(&self, event: ViewEvent);

    /// Called before each navigation of the page. Returning `false` cancels it.
    fn allow_navigation(&self, navigation: &Navigation) -> bool;

    /// Called for keys that are not plain text. Returning `true` hides the key from the page.
    fn shortcut(&self, key: KeyPress) -> bool;

    /// The same for each repeat of a key that stays down.
    #[cfg(windows)]
    fn repeated_shortcut(&self, key: KeyPress) -> bool;

    /// Called for each letter that a window receives before what is in it can have the keyboard. Returning `true` hides it from
    /// the engine.
    #[cfg(windows)]
    fn typed(&self, letter: char) -> bool;

    /// Called just before the user gives something to the page: a key, a text or a file.
    #[cfg(target_os = "linux")]
    fn receives(&self) {}

    /// Tells whether the user has asked for another page, whose address is already shown. What is typed is not for the page that
    /// is still on the screen, which could pass for the next one, or read it when it wakes up.
    #[cfg(target_os = "linux")]
    fn is_leaving(&self) -> bool {
        false
    }
}
