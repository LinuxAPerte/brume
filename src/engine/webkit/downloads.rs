//! Files sent by the sites. The engine asks where to write them; the browser answers later.

use std::{
    cell::Cell,
    path::{Path, PathBuf},
    rc::Rc,
};

use gtk::{gdk, glib, prelude::*};

use super::{requests::PermissionRequest, views::Page};
use crate::{
    engine::{ViewEvent, downloads::DownloadState},
    platform::Result,
    platform::shell,
};

/// Files that a page can send without a question once the user did several things in it: two links can be
/// clicked before the first one answers.
const MOST_FILES: u8 = 3;
/// Files that wait for the answer of the user, for all the pages together. Each one holds a connection: this is as many
/// as the engine opens to one site, which then sends the next ones after the answer, and less than all those of the engine.
/// The files of other sites are refused meanwhile.
const MOST_WAITING: usize = 6;

thread_local! {
    /// One more copy for each file that waits.
    static WAITING: Rc<()> = Rc::default();
}

/// What a page may still send by itself. Another engine asks by itself when a page sends many files.
pub(super) struct Files {
    left: Cell<u8>,
}

impl Default for Files {
    fn default() -> Self {
        Self { left: Cell::new(1) }
    }
}

impl Files {
    /// Each click and each key in the page gives it the right to send one more file. A page cannot make them.
    pub fn follow_gestures(self: &Rc<Self>, web: &webkit::WebView) {
        let files = self.clone();
        let gestures = gtk::EventControllerLegacy::new();
        gestures.set_propagation_phase(gtk::PropagationPhase::Capture);
        gestures.connect_event(move |_, event| {
            use gdk::EventType as Type;
            if let Type::ButtonPress | Type::KeyPress | Type::TouchBegin = event.event_type() {
                files.left.set(MOST_FILES.min(files.left.get() + 1));
            }
            glib::Propagation::Proceed
        });
        web.add_controller(gestures);
    }
}

/// Every download of the engine arrives here first, then goes to the view that asked for it.
pub(super) fn listen(session: &webkit::NetworkSession) {
    session.connect_download_started(|_, download| {
        // The lists of the blocker are not asked by a page.
        let Some(web) = download.web_view() else {
            return;
        };
        let Some(page) = Page::of(&web) else {
            return download.cancel();
        };
        let (client, files) = (page.client.clone(), page.files.clone());
        // The address of the view can already be the one of the file, which says nothing of who sends it.
        let sender = page.address();
        download.connect_decide_destination(move |download, name| {
            let request = DownloadRequest::new(download, name);
            let left = files.left.get();
            let place = WAITING.with(Rc::clone);
            if left > 0 {
                files.left.set(left - 1);
                client.event(ViewEvent::Download(request));
            } else if Rc::strong_count(&place) <= MOST_WAITING + 1 {
                let question =
                    PermissionRequest::for_file(sender.clone(), request, client.clone(), place);
                client.event(ViewEvent::Permission(question));
            }
            // The place is given later.
            true
        });
    });
}

/// A download about to start. Dropping it cancels the download.
pub struct DownloadRequest {
    pub url: String,
    /// Path proposed by the engine.
    pub path: PathBuf,
    download: webkit::Download,
    is_accepted: bool,
}

impl DownloadRequest {
    fn new(download: &webkit::Download, name: &str) -> Self {
        let url = download.request().and_then(|request| request.uri());
        Self {
            url: url.map(Into::into).unwrap_or_default(),
            path: shell::downloads_folder().unwrap_or_default().join(name),
            download: download.clone(),
            is_accepted: false,
        }
    }

    /// The engine never resumes a download.
    pub fn received(&self) -> u64 {
        0
    }

    /// Starts the download to `path`. `changed` is called when its progress or state changes.
    pub fn accept(mut self, path: &Path, changed: Rc<dyn Fn()>) -> Result<Download> {
        self.is_accepted = true;
        let download = Download::watch(&self.download, changed);
        // The browser has already chosen a free name, or asked whether to replace the file.
        self.download.set_allow_overwrite(true);
        self.download.set_destination(&path.to_string_lossy());
        Ok(download)
    }

    /// Cancels the download. `changed` is called when the engine has done it.
    pub fn refuse(self, changed: Rc<dyn Fn()>) -> Result<Download> {
        Ok(Download::watch(&self.download, changed))
    }
}

impl Drop for DownloadRequest {
    fn drop(&mut self) {
        if !self.is_accepted {
            self.download.cancel();
        }
    }
}

pub struct Download {
    download: webkit::Download,
    state: Rc<Cell<DownloadState>>,
}

impl Download {
    fn watch(download: &webkit::Download, changed: Rc<dyn Fn()>) -> Self {
        let state = Rc::new(Cell::new(DownloadState::Running));
        let progress = changed.clone();
        download.connect_received_data(move |_, _| progress());
        let (failed, told) = (state.clone(), changed.clone());
        download.connect_failed(move |_, error| {
            failed.set(match error.kind::<webkit::DownloadError>() {
                Some(webkit::DownloadError::CancelledByUser) => DownloadState::Cancelled,
                Some(webkit::DownloadError::Destination) => DownloadState::DiskError,
                _ => DownloadState::Failed,
            });
            told();
        });
        // Also comes after a failure.
        let ended = state.clone();
        download.connect_finished(move |download| {
            if ended.get() == DownloadState::Running {
                ended.set(if is_cut_short(download) {
                    // The engine has already given it its final name.
                    if let Some(file) = download.destination() {
                        let _ = std::fs::remove_file(file.as_str());
                    }
                    DownloadState::Failed
                } else {
                    DownloadState::Done
                });
            }
            changed();
        });
        Self {
            download: download.clone(),
            state,
        }
    }

    pub fn received(&self) -> u64 {
        self.download.received_data_length()
    }

    pub fn total(&self) -> Option<u64> {
        announced_size(&self.download)
    }

    /// Whether Brume would know that the file was cut short.
    pub fn is_end_known(&self) -> bool {
        let is_in_pieces = header(&self.download, "Transfer-Encoding").is_some();
        // Older versions take a missing last piece for the end: seen with 3.0.7, no more with 3.6.6.
        self.total().is_some() || (is_in_pieces && soup::check_version(3, 6, 6))
    }

    pub fn can_resume(&self) -> bool {
        false
    }

    pub fn state(&self) -> DownloadState {
        self.state.get()
    }

    /// The engine cannot pause: the interface does not propose it.
    pub fn pause(&self) {}

    pub fn resume(&self) {}

    pub fn cancel(&self) {
        self.download.cancel();
    }
}

fn header(download: &webkit::Download, name: &str) -> Option<glib::GString> {
    download.response()?.http_headers()?.one(name)
}

/// Size announced by the server. Unknown for a packed file: the bytes are counted once unpacked.
fn announced_size(download: &webkit::Download) -> Option<u64> {
    if header(download, "Content-Encoding").is_some_and(|name| name != "identity") {
        return None;
    }
    let size = download.response()?.content_length();
    // Without an announce, the engine also says zero.
    (size > 0 || header(download, "Content-Length").is_some()).then_some(size)
}

/// The engine takes a connection that closes too early for the end of the file.
fn is_cut_short(download: &webkit::Download) -> bool {
    announced_size(download).is_some_and(|size| download.received_data_length() < size)
}

/// The engine never holds a file back: the browser looks at every type itself.
pub struct FileCheck {
    pub path: PathBuf,
}

impl FileCheck {
    pub fn accept(self) {}
}

/// What a site gave, whole.
pub(super) struct Answer {
    pub status: u32,
    /// Where the redirections ended.
    pub address: String,
    pub text: String,
}

/// Reads a small text through `file`, which is then deleted. Returns nothing when it did not come whole.
pub(super) async fn fetch(
    session: &webkit::NetworkSession,
    address: &str,
    file: &Path,
) -> Option<Answer> {
    let download = session.download_uri(address)?;
    download.set_allow_overwrite(true);
    let place = file.to_string_lossy().into_owned();
    download.connect_decide_destination(move |download, _| {
        download.set_destination(&place);
        true
    });
    let (sender, receiver) = futures_channel::oneshot::channel();
    let answer = Rc::new(Cell::new(Some(sender)));
    let refused = answer.clone();
    download.connect_failed(move |download, _| {
        // The engine also says that an answer such as 404 failed.
        let answered = |response: &webkit::URIResponse| response.status_code() >= 400;
        if let Some(sender) = refused.take() {
            let _ = sender.send(download.response().filter(answered));
        }
    });
    download.connect_finished(move |download| {
        let response = download.response().filter(|_| !is_cut_short(download));
        if let Some(sender) = answer.take() {
            let _ = sender.send(response);
        }
    });
    let response = receiver.await.ok().flatten();
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let _ = std::fs::remove_file(file);
    let response = response?;
    Some(Answer {
        status: response.status_code(),
        address: response.uri()?.into(),
        text,
    })
}
