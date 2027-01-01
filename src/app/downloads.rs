//! Files being downloaded, and those of this session.

use std::{
    path::{Path, PathBuf},
    rc::Rc,
};

use url::Url;

use super::{
    App,
    file_checks::Reception,
    free_path::free_path,
    quarantine::{Inspection, Waiting},
    tab::{Kind, Tab, TabId},
};
use crate::{
    engine::{
        downloads::{Download, DownloadRequest, DownloadState},
        view::View,
    },
    network::virustotal::Analysis,
    platform::{dialogs, shell},
    privacy::{file_names, file_types, origin_mark},
};

pub struct Item {
    pub id: u32,
    /// Tab whose view started the download.
    tab: TabId,
    pub url: String,
    /// Asked again in an ordinary tab, its address could tell what the user typed in the bubble.
    pub is_from_bubble: bool,
    /// Where the user finds the file, once it is there.
    pub path: PathBuf,
    pub download: Download,
    /// Set while a file that can harm the computer is kept out of the way.
    pub waiting: Option<Waiting>,
    pub inspection: Option<Inspection>,
    /// What VirusTotal knows about it, once the user asked.
    pub analysis: Option<Analysis>,
    /// The user sent it to VirusTotal.
    pub is_sent: bool,
    /// The user refused the file after its arrival.
    pub is_deleted: bool,
    /// Operations that the engine has resumed. Without them, it stops reporting the current one.
    former: Vec<Download>,
    pub reception: Reception,
    /// Most bytes ever received: the engine counts from zero again when a server cannot resume.
    progress: u64,
    /// The user asked to resume it.
    is_resumed: bool,
    /// Windows no longer keeps the address of the file.
    is_unmarked: bool,
    /// Tab that asks for the same file again.
    retried_by: Option<TabId>,
}

#[derive(Default)]
pub struct Downloads {
    pub items: Vec<Item>,
    /// Downloads whose folder is being chosen.
    waiting: Vec<(u32, TabId, bool, DownloadRequest)>,
    /// Downloads refused by the user, until the engine has cancelled them.
    refused: Vec<(TabId, Download)>,
    /// Closed tabs that a download still needs.
    pub parked: Vec<Tab>,
    /// Types that the engine held back although they are not in our list.
    pub held_types: Vec<String>,
    next_id: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DownloadAction {
    Open,
    Reveal,
    Pause,
    Resume,
    Cancel,
    Retry,
    Forget,
    /// Saves a file whose type can harm the computer.
    Keep,
    Delete,
}

impl Item {
    pub fn state(&self) -> DownloadState {
        match self.reception.state(&self.download) {
            DownloadState::Done if self.is_deleted => DownloadState::Deleted,
            DownloadState::Done => {
                (self.waiting.as_ref()).map_or(DownloadState::Done, Waiting::state)
            }
            state => state,
        }
    }

    /// Where the file is now.
    pub fn location(&self) -> &Path {
        self.waiting
            .as_ref()
            .map_or(&self.path, |waiting| &waiting.file)
    }

    pub fn can_harm(&self) -> bool {
        self.inspection.is_some() || self.waiting.is_some()
    }

    /// The engine asks to start the download again each time it resumes it, by itself or for the user.
    /// The former operation then stays "running" for ever, with the same number of bytes. A file that is
    /// complete is never written again: the user may already have read what Brume says about it.
    fn is_continued_by(&self, tab: TabId, request: &DownloadRequest) -> bool {
        let is_same = || {
            (self.progress > 0 || request.received() > 0)
                && self.download.received() == request.received()
        };
        (self.tab, &self.url) == (tab, &request.url)
            && match self.state() {
                DownloadState::Running | DownloadState::Paused => self.is_resumed || is_same(),
                // The engine can ask before it says that the former operation runs again.
                DownloadState::Failed => self.is_resumed,
                _ => false,
            }
    }

    /// The whole file is on the disk.
    pub fn is_received(&self) -> bool {
        !self.is_deleted && self.reception.state(&self.download) == DownloadState::Done
    }

    /// Leaving now would lose the file.
    pub fn is_running(&self) -> bool {
        matches!(
            self.state(),
            DownloadState::Running
                | DownloadState::Paused
                | DownloadState::Dangerous
                | DownloadState::Held
        )
    }
}

impl Downloads {
    pub fn running(&self) -> usize {
        self.items.iter().filter(|item| item.is_running()).count()
    }

    pub fn get_mut(&mut self, id: u32) -> Option<&mut Item> {
        self.items.iter_mut().find(|item| item.id == id)
    }

    /// Before any progress, a download that the engine resumes looks like a second request for the same
    /// file. Once the second one ends, the first has no use in both cases.
    fn merge_repeated(&mut self) {
        while let Some((old, new)) = self.repeated() {
            let old = self.items.remove(old);
            let new = &mut self.items[new - 1];
            if new.state() == DownloadState::Done {
                old.download.cancel();
            }
            new.former.push(old.download);
        }
    }

    fn repeated(&self) -> Option<(usize, usize)> {
        self.items.iter().enumerate().find_map(|(index, old)| {
            let is_ended = |item: &Item| {
                (item.tab, &item.url) == (old.tab, &old.url)
                    && matches!(
                        item.state(),
                        DownloadState::Done | DownloadState::Dangerous | DownloadState::Failed
                    )
            };
            if old.progress > 0 || !old.is_running() {
                return None;
            }
            let newer = self.items[index + 1..].iter().position(is_ended)?;
            Some((index, index + 1 + newer))
        })
    }

    /// The engine stops: none of its objects can be used any more.
    pub fn clear(&mut self) {
        self.items.clear();
        self.waiting.clear();
        self.refused.clear();
        self.parked.iter_mut().for_each(Tab::lose_view);
        self.parked.clear();
    }

    /// The view that asked for these files gets another number.
    pub fn follow_view(&mut self, id: TabId, new: TabId) {
        let items = self.items.iter_mut().map(|item| &mut item.tab);
        let waiting = self.waiting.iter_mut().map(|(_, tab, ..)| tab);
        let refused = self.refused.iter_mut().map(|(tab, _)| tab);
        for tab in items.chain(waiting).chain(refused) {
            if *tab == id {
                *tab = new;
            }
        }
    }

    /// Whether closing the view of this tab would lose something.
    pub fn need_tab(&self, id: TabId) -> bool {
        self.waiting.iter().any(|(_, tab, ..)| *tab == id)
            || self.refused.iter().any(|(tab, _)| *tab == id)
            || self
                .items
                .iter()
                .any(|item| item.tab == id && (item.is_running() || item.download.can_resume()))
    }
}

impl App {
    /// The folder chosen by the user, or the one of Windows when it is missing.
    pub(super) fn download_folder(&self) -> Option<PathBuf> {
        let chosen = self.settings.download_folder.clone();
        chosen
            .filter(|folder| folder.is_dir())
            .or_else(shell::downloads_folder)
    }

    fn is_download_folder_missing(&self) -> bool {
        let chosen = self.settings.download_folder.as_ref();
        chosen.is_some_and(|folder| !folder.is_dir())
    }

    /// Without this, the engine prepares each file in the Downloads folder of Windows.
    pub(super) fn apply_download_folder(&self, view: &View) {
        let folder = if self.is_download_folder_missing() {
            // Nothing stays there.
            Some(self.paths.engine.clone())
        } else {
            self.download_folder()
        };
        if let Some(folder) = folder {
            view.set_download_folder(&folder);
        }
    }

    pub(super) fn start_download(&mut self, tab: TabId, request: DownloadRequest) {
        let watcher = self.download_watcher();
        let mut items = self.downloads.items.iter_mut();
        if let Some(item) = items.find(|item| item.is_continued_by(tab, &request)) {
            match request.accept(item.location(), watcher) {
                Ok(download) => {
                    let former = std::mem::replace(&mut item.download, download);
                    item.former.push(former);
                    item.is_resumed = false;
                }
                Err(_) => self.toast("download-failed"),
            }
            return;
        }
        if !self.settings.ask_download_folder && self.is_download_folder_missing() {
            // Another folder would hide the file from the user.
            self.toast("download-failed");
            self.refuse_download(tab, request);
            return self.leave_empty_tab(tab);
        }
        // The tab may already be closed, or be so before the user has chosen a place.
        let is_from_bubble = (self.tabs.iter())
            .chain(&self.downloads.parked)
            .any(|known| known.id == tab && known.bubble.is_some());
        let folder = self
            .download_folder()
            .or_else(|| request.path.parent().map(Path::to_path_buf))
            .unwrap_or_default();
        let name = request.path.file_name().unwrap_or_default();
        let name = file_names::without_tricks(&name.to_string_lossy());
        let mut name = file_names::shortened(&name);
        if name.is_empty() {
            name.push_str("download");
        }
        if !self.settings.ask_download_folder {
            let path = free_path(&folder, &name, |path| self.is_taken(path));
            self.accept_download(tab, is_from_bubble, request, &path, false);
            return self.leave_empty_tab(tab);
        }
        self.downloads.next_id += 1;
        let ticket = self.downloads.next_id;
        self.downloads
            .waiting
            .push((ticket, tab, is_from_bubble, request));
        self.leave_empty_tab(tab);
        let remote = self.queue.remote();
        dialogs::ask(
            &self.window,
            dialogs::FileDialog::SaveAny { folder, name },
            move |path| remote.run(move |app| app.download_placed(ticket, path)),
        );
    }

    /// The user chose where to save a file, or gave up.
    fn download_placed(&mut self, ticket: u32, path: Option<PathBuf>) {
        let waiting = &mut self.downloads.waiting;
        let Some(index) = waiting.iter().position(|(known, ..)| *known == ticket) else {
            return;
        };
        let (_, tab, is_from_bubble, request) = waiting.remove(index);
        if let Some(path) = path {
            // Windows has already asked whether to replace the file that is there, and only this one.
            let replaces = path.exists();
            self.accept_download(tab, is_from_bubble, request, &path, replaces);
        } else {
            self.refuse_download(tab, request);
        }
        self.downloads_changed();
    }

    fn refuse_download(&mut self, tab: TabId, request: DownloadRequest) {
        if let Ok(download) = request.refuse(self.download_watcher()) {
            self.downloads.refused.push((tab, download));
        }
    }

    /// A tab opened only for a file has nothing to show, unless a message took the place of its page.
    pub(super) fn leave_empty_tab(&mut self, id: TabId) {
        let Some(tab) = self.tabs.get_mut(id) else {
            return;
        };
        if let (true, Some(view)) = (tab.return_from_file(), &tab.view) {
            // The file was the last thing that the user chose: nothing else could replace it.
            self.policy.give_up(id);
            return view.back();
        }
        if tab.painted {
            return;
        }
        if tab.opener.is_some() && !tab.can_go_back {
            self.close_tab(id);
        } else {
            tab.kind = Kind::NewTab;
        }
    }

    fn download_watcher(&self) -> Rc<dyn Fn()> {
        let queue = self.queue.clone();
        Rc::new(move || queue.then(Self::downloads_changed))
    }

    /// The progress or the state of a download changed. The new state is then published.
    fn downloads_changed(&mut self) {
        self.downloads
            .refused
            .retain(|(_, download)| download.state() == DownloadState::Running);
        let mut received = Vec::new();
        for item in &mut self.downloads.items {
            if item.download.received() > item.progress {
                item.progress = item.download.received();
                // The engine went on without asking.
                item.is_resumed = false;
            }
            if !item.is_unmarked && item.is_received() {
                item.is_unmarked = true;
                // Not every disk keeps a mark.
                let _ = origin_mark::clean(item.location());
                if item.waiting.is_some() {
                    received.push(item.id);
                }
            }
        }
        for id in received {
            self.inspect_file(id);
        }
        self.downloads.merge_repeated();
        self.release_parked_tabs();
        self.end_download_questions();
    }

    fn accept_download(
        &mut self,
        tab: TabId,
        is_from_bubble: bool,
        request: DownloadRequest,
        path: &Path,
        replaces: bool,
    ) {
        let url = request.url.clone();
        self.downloads.next_id += 1;
        let id = self.downloads.next_id;
        let extension = file_types::extension(path);
        let can_harm =
            file_types::can_harm(&extension) || self.downloads.held_types.contains(&extension);
        let asks = self.settings.isolate_files; // The engine never finishes it under its own name.
        let waiting = can_harm.then(|| Waiting::new(&self.paths.waiting, id, replaces, asks));
        let Ok(waiting) = waiting.transpose() else {
            self.toast("download-failed");
            return self.refuse_download(tab, request);
        };
        let destination = waiting.as_ref().map_or(path, |waiting| &waiting.file);
        // A tab opened to ask for a file again may have received a page, with its own downloads.
        let has_page = self.tabs.get(tab).is_some_and(|tab| tab.painted);
        match request.accept(destination, self.download_watcher()) {
            Ok(download) => {
                self.downloads
                    .items
                    .retain(|item| has_page || item.retried_by != Some(tab));
                self.downloads.items.push(Item {
                    id,
                    tab,
                    url,
                    is_from_bubble,
                    path: path.to_owned(),
                    download,
                    waiting,
                    inspection: None,
                    analysis: None,
                    is_sent: false,
                    is_deleted: false,
                    former: Vec::new(),
                    reception: Reception::default(),
                    progress: 0,
                    is_resumed: false,
                    is_unmarked: false,
                    retried_by: None,
                });
                self.start_held_timer();
                self.toast("download-started");
            }
            Err(_) => self.toast("download-failed"),
        }
    }

    fn is_taken(&self, path: &Path) -> bool {
        path.exists()
            || self
                .downloads
                .items
                .iter()
                .any(|item| item.path == path && item.is_running())
    }

    /// Empties the list, except for the downloads that are not finished.
    pub(super) fn forget_downloads(&mut self) {
        self.downloads.items.retain(Item::is_running);
        self.release_parked_tabs();
    }

    pub(super) fn download_action(&mut self, id: u32, action: DownloadAction) {
        let Some(item) = self.downloads.get_mut(id) else {
            return;
        };
        match action {
            // Brume never starts a program: the user does it from the folder.
            DownloadAction::Open => {
                if !item.can_harm() && !shell::open(&item.path) {
                    self.toast("file-missing");
                }
            }
            DownloadAction::Reveal => {
                if !shell::reveal(&item.path) {
                    self.toast("file-missing");
                }
            }
            DownloadAction::Pause => item.download.pause(),
            DownloadAction::Resume => {
                item.is_resumed = true;
                item.download.resume();
                self.start_held_timer();
            }
            DownloadAction::Cancel => item.download.cancel(),
            DownloadAction::Keep => self.keep_file(id),
            DownloadAction::Delete => self.delete_file(id),
            DownloadAction::Retry => self.retry_download(id),
            DownloadAction::Forget => {
                self.downloads.items.retain(|item| item.id != id);
                self.release_parked_tabs();
            }
        }
    }

    /// Asks for the file again in a tab that closes by itself, whatever the active one shows. The
    /// item stays in the list until the new download replaces it.
    fn retry_download(&mut self, id: u32) {
        let mut items = self.downloads.items.iter();
        let Some(item) = items.find(|item| item.id == id && !item.is_from_bubble) else {
            return;
        };
        let is_asked = item
            .retried_by
            .and_then(|tab| self.tabs.get(tab))
            .is_some_and(|tab| tab.loading);
        let (false, Ok(url)) = (is_asked, Url::parse(&item.url)) else {
            return;
        };
        if item.state() == DownloadState::Held {
            let extension = file_types::extension(&item.path);
            item.download.cancel();
            self.downloads.held_types.push(extension);
        }
        // Not `open_behind`: the user waits for the file.
        let tab = self.add_page(self.tabs.active_id()).id;
        self.open(tab, &url);
        if let Some(item) = self.downloads.get_mut(id) {
            item.retried_by = Some(tab);
        }
    }
}
