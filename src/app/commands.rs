//! What the interface can ask.

use serde::Deserialize;

use super::{
    App,
    analysis::AnalysisCommand,
    downloads::DownloadAction,
    grouping::GroupCommand,
    importing::ImportCommand,
    layout::{Above, Insets},
    preferences::{Change, SiteList},
    private::VaultCommand,
    shortcuts::Action,
    tab::TabId,
    updating::UpdateCommand,
};
use crate::{
    engine::{ViewEvent, requests::Permission, sign_in::Credentials, view::View},
    platform::window::DragArea,
    privacy::sealed::Kind,
};

#[derive(Deserialize)]
#[serde(
    tag = "cmd",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
enum Command {
    Ready,
    Drawn,
    Layout {
        insets: Insets,
        fullscreen: bool,
    },
    Overlay(Above),
    /// The page of the interface shows something that the bars of Brume do not have.
    Used {
        used: bool,
    },
    /// The pages of the settings that the user can go back to, or forward.
    SettingsWays {
        back: bool,
        forward: bool,
    },
    /// Opens a panel of the interface, or closes it.
    Open {
        panel: String,
        #[serde(default)]
        data: serde_json::Value,
    },
    /// The notice of the full screen can be shown above the page.
    NoticeReady {
        id: u32,
    },
    Drag {
        area: DragArea,
    },
    Window {
        action: WindowAction,
    },
    Run {
        action: Action,
    },
    /// Draws the pages that have no picture yet: a view of several tabs has just opened.
    Previews,
    /// The mouse rests on a tab.
    ApproachTab {
        id: TabId,
    },
    SelectTab {
        id: TabId,
    },
    CloseTab {
        id: TabId,
    },
    CloseOtherTabs {
        id: TabId,
    },
    DuplicateTab {
        id: TabId,
    },
    MoveTab {
        id: TabId,
        index: usize,
    },
    MuteTab {
        id: TabId,
        muted: bool,
    },
    Group(GroupCommand),
    Navigate {
        input: String,
        #[serde(default)]
        new_tab: bool,
        #[serde(default)]
        background: bool,
    },
    Search {
        text: String,
    },
    /// Asks whether a text is an address.
    Guess {
        input: String,
    },
    /// Asks for the pages of the imported history.
    SearchHistory {
        text: String,
    },
    FocusPage,
    /// The bars drawn by Brume took or left some place.
    FollowBars,
    /// The user uses the page, although it may not be drawn yet.
    LeavePicture,
    AcceptHttp {
        remember: bool,
    },
    Find {
        term: String,
        match_case: bool,
    },
    FindNext {
        backwards: bool,
    },
    FindStop {
        #[serde(default)]
        keeps_keyboard: bool,
    },
    AddBookmark {
        title: String,
        url: String,
        folder: String,
    },
    EditBookmark {
        id: u32,
        title: String,
        url: String,
        folder: String,
    },
    RemoveBookmark {
        id: u32,
    },
    MoveBookmark {
        id: u32,
        index: usize,
    },
    ImportBookmarks,
    /// The image behind the new tab.
    ChooseBackdrop,
    RemoveBackdrop,
    Import(ImportCommand),
    Vault(VaultCommand),
    Analysis(AnalysisCommand),
    ExportBookmarks,
    Set {
        change: Change,
    },
    SetSite {
        site: String,
        list: SiteList,
        included: bool,
    },
    SetPermission {
        origin: String,
        permission: Permission,
        allow: Option<bool>,
    },
    ChooseDownloadFolder,
    AnswerPermission {
        id: u32,
        allow: bool,
        remember: bool,
    },
    DismissPermission {
        id: u32,
    },
    AnswerDialog {
        id: Option<u32>,
        accept: bool,
        text: String,
        silence: bool,
    },
    AnswerOutside {
        id: u32,
        accept: bool,
    },
    AnswerSignIn {
        id: u32,
        credentials: Option<Credentials>,
    },
    AnswerLeaving {
        leave: bool,
    },
    AnswerRestarting {
        accept: bool,
    },
    Menu {
        command: Option<i32>,
    },
    OpenFromMenu {
        image: bool,
        background: bool,
    },
    BubbleFromMenu,
    /// Copies the link of the menu, without what follows the user.
    CopyFromMenu,
    /// The address of a tab, from its menu.
    CopyAddress {
        id: TabId,
    },
    Download {
        id: u32,
        action: DownloadAction,
    },
    ForgetDownloads,
    OpenInSandbox {
        id: u32,
        network: bool,
    },
    /// Opens the page in spite of the filter lists.
    OpenBlockedPage,
    /// Opens the window that the page wanted, or forgets it.
    OpenBlockedWindow {
        open: bool,
        /// The one that the notice named: the page can ask for another one meanwhile.
        address: Option<String>,
    },
    /// Lets this site receive the kind of text that the notice named, or only closes the notice.
    AnswerSealed {
        allow: Option<String>,
        kind: Option<Kind>,
    },
    UpdateFilters,
    CheckProxy,
    /// Asks whether the proxy answers, before the mode is turned on.
    ProbeProxy,
    #[serde(untagged)]
    Update(UpdateCommand),
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum WindowAction {
    Minimize,
    Maximize,
    Close,
    Menu,
}

impl App {
    pub(super) fn interface_event(&mut self, event: ViewEvent) {
        match event {
            ViewEvent::Message(json) => {
                // The interface is ours: an unknown command is a programming error.
                match serde_json::from_str(&json) {
                    Ok(command) => self.run(command),
                    // The message is not printed: it may hold a password.
                    Err(error) => debug_assert!(false, "{error}"),
                }
            }
            ViewEvent::ContextMenu(request) if request.target.editable => {
                self.open_menu(request, false);
            }
            ViewEvent::Failed(failure) => self.interface_failed(failure),
            _ => {}
        }
    }

    fn run(&mut self, command: Command) {
        match command {
            Command::Ready if self.may_show_interface() => self.listen_to_interface(),
            Command::Ready => {}
            Command::Drawn => self.interface_has_drawn(),
            Command::Layout { insets, fullscreen } => self.set_insets(insets, fullscreen),
            Command::Overlay(above) => self.hear_overlay(&above),
            Command::Used { used } => self.use_helper(used),
            Command::SettingsWays { back, forward } => self.settings_ways(back, forward),
            Command::Open { panel, data } => self.open_panel_about(&panel, &data),
            Command::NoticeReady { id } => self.notice_ready(id),
            Command::Drag { area } => self.window.start_drag(area),
            Command::Window { action } => match action {
                WindowAction::Minimize => self.window.minimize(),
                WindowAction::Maximize => self.window.toggle_maximized(),
                WindowAction::Close => self.window.request_close(),
                WindowAction::Menu => self.window.show_system_menu(),
            },
            Command::Run { action } => self.run_action(action),
            Command::Previews => self.draw_next_preview(),
            Command::ApproachTab { id } => self.approach_tab(id),
            Command::SelectTab { id } => self.select_tab(id),
            Command::CloseTab { id } => self.ask_to_close(id),
            Command::CloseOtherTabs { id } => self.close_other_tabs(id),
            Command::DuplicateTab { id } => self.duplicate_tab(id),
            Command::MoveTab { id, index } => self.move_tab(id, index),
            Command::Group(command) => self.group_command(command),
            Command::MuteTab { id, muted } => {
                if let Some(tab) = self.tabs.get_mut(id) {
                    // A closed view receives it when it comes back.
                    tab.muted = muted;
                    if let Some(view) = &tab.view {
                        view.set_muted(muted);
                    }
                }
            }
            Command::Navigate {
                input,
                new_tab,
                background,
            } => {
                self.open_typed(&input, new_tab, background);
            }
            Command::Search { text } => self.go(&super::address::search(&text), true, false),
            Command::Guess { input } => {
                self.expect_page();
                self.guess(&input);
            }
            Command::SearchHistory { text } => self.search_history(&text),
            Command::FocusPage => self.focus_view(),
            Command::FollowBars => {} // Every command ends with it.
            Command::LeavePicture => self.show_drawn_page(),
            Command::AcceptHttp { remember } => self.accept_http(remember),
            Command::Find { term, match_case } => {
                // The page sees what is selected in it.
                self.cut_wire();
                self.on_page(|view| {
                    if let Some(finder) = view.finder() {
                        let _ = finder.start(&term, match_case);
                    }
                });
            }
            Command::FindNext { backwards } => self.find_next(backwards),
            Command::FindStop { keeps_keyboard } => {
                self.outbox.found = None;
                self.on_page(|view| {
                    if let Some(finder) = view.finder() {
                        let _ = finder.stop();
                    }
                });
                if !keeps_keyboard {
                    self.focus_view();
                }
            }
            Command::AddBookmark { title, url, folder } => self.add_bookmark(&title, &url, &folder),
            Command::EditBookmark {
                id,
                title,
                url,
                folder,
            } => {
                let mut all = self.bookmarks.items().iter();
                let former = all.find(|bookmark| bookmark.id == id).cloned();
                if self.bookmarks.edit(id, &title, &url, &folder) {
                    self.forget_icon(former);
                    self.save_bookmarks();
                } else {
                    self.toast("bookmark-refused");
                }
            }
            Command::RemoveBookmark { id } => {
                let removed = self.bookmarks.remove(id);
                self.forget_icon(removed);
                self.save_bookmarks();
            }
            Command::MoveBookmark { id, index } => {
                self.bookmarks.reorder(id, index);
                self.save_bookmarks();
            }
            Command::ImportBookmarks => self.import_bookmarks(),
            Command::ChooseBackdrop => self.choose_backdrop(),
            Command::RemoveBackdrop => self.remove_backdrop(),
            Command::ExportBookmarks => self.export_bookmarks(),
            Command::Set { change } => self.change_setting(change),
            Command::SetSite {
                site,
                list,
                included,
            } => self.set_site(&site, list, included),
            Command::SetPermission {
                origin,
                permission,
                allow,
            } => {
                self.set_permission(&origin, permission, allow);
            }
            Command::ChooseDownloadFolder => self.choose_download_folder(),
            Command::AnswerPermission {
                id,
                allow,
                remember,
            } => {
                self.answer_permission(id, allow, remember);
            }
            Command::DismissPermission { id } => self.dismiss_permission(id),
            Command::AnswerDialog { id, .. } if !self.is_dialog_on_screen(id) => {}
            Command::AnswerDialog {
                accept,
                text,
                silence,
                ..
            } => self.answer_dialog(accept, &text, silence),
            Command::AnswerOutside { id, accept } => self.answer_outside(id, accept),
            Command::AnswerSignIn { id, credentials } => self.answer_sign_in(id, credentials),
            Command::AnswerLeaving { leave } => self.answer_leaving(leave),
            Command::AnswerRestarting { accept } => self.answer_restarting(accept),
            Command::Menu { command } => self.close_menu(command),
            Command::OpenFromMenu { image, background } => self.open_from_menu(image, background),
            Command::BubbleFromMenu => self.bubble_from_menu(),
            Command::CopyFromMenu => self.copy_from_menu(),
            Command::CopyAddress { id } => self.copy_address(id),
            Command::Download { id, action } => self.download_action(id, action),
            Command::ForgetDownloads => self.forget_downloads(),
            Command::OpenInSandbox { id, network } => self.open_in_sandbox(id, network),
            Command::OpenBlockedPage => self.open_blocked_page(),
            Command::AnswerSealed { allow, kind } => {
                if let Some(tab) = self.tabs.active_mut() {
                    match allow.zip(kind) {
                        Some((host, kind)) => tab.sealing.allow(&host, kind),
                        None => tab.sealing.stopped.clear(),
                    }
                }
            }
            Command::OpenBlockedWindow { open, address } => {
                self.open_blocked_window(open, address.as_deref());
            }
            Command::Import(command) => self.import_command(command),
            Command::Vault(command) => self.vault_command(command),
            Command::Analysis(command) => self.analysis_command(command),
            Command::UpdateFilters => self.blocker.update(),
            Command::CheckProxy => self.check_proxy(),
            Command::ProbeProxy => self.probe_proxy(),
            Command::Update(command) => self.update_command(command),
        }
    }

    pub(super) fn run_action(&mut self, action: Action) {
        // The engine does not say that the user is behind these navigations.
        if let Action::Reload | Action::Back | Action::Forward = action
            && let Some(id) = self.tabs.active_id()
        {
            self.questions.sign_ins.forget(id);
        }
        match action {
            Action::NewTab => self.new_tab(),
            Action::CloseTab => {
                if let Some(id) = self.tabs.active_id() {
                    self.ask_to_close(id);
                }
            }
            Action::ReopenTab => self.reopen_tab(),
            Action::NextTab | Action::PreviousTab => {
                let offset = if action == Action::NextTab { 1 } else { -1 };
                if let Some(id) = self.tabs.neighbour(offset) {
                    self.select_tab(id);
                }
            }
            Action::SelectTab(position) => {
                if let Some(id) = self.tabs.at_shortcut(position) {
                    self.select_tab(id);
                }
            }
            Action::FocusAddress => self.focus_address(),
            Action::Palette => self.open_panel("palette"),
            Action::Reload => self.reload(),
            Action::Stop => self.stop(),
            Action::Back => self.back(),
            Action::Forward => self.forward(),
            Action::Find => {
                if self.tabs.active().is_some_and(|tab| tab.shows_page()) {
                    self.open_panel("find");
                }
            }
            Action::FindNext => self.find_next(false),
            Action::FindPrevious => self.find_next(true),
            Action::ZoomIn | Action::ZoomOut | Action::ZoomReset => self.zoom(action),
            Action::Fullscreen => self.toggle_fullscreen(),
            Action::Veil => self.toggle_veil(),
            Action::Bookmark => self.ask_for_bookmark(),
            Action::Bubble => self.open_bubble(),
            Action::Group => self.turn_group(),
            Action::CutWire => self.cut_wire(),
            Action::Downloads => self.open_panel("downloads"),
            Action::Settings => self.open_settings(),
            Action::Print => self.on_page(View::print),
            Action::DevTools => {
                // What is typed in them can change the page.
                self.cut_wire();
                self.on_page(View::open_dev_tools);
            }
        }
    }

    fn find_next(&mut self, backwards: bool) {
        self.on_page(|view| {
            if let Some(finder) = view.finder() {
                let _ = finder.next(backwards);
            }
        });
    }
}
