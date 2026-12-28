//! The menu opened by a right click. The interface draws it; the engine runs its commands.

use url::Url;

use super::{App, behind::is_foreign, state::without_credentials, tab::TabId};
use crate::{
    engine::requests::{ContextMenuRequest, MenuItem, MenuTarget},
    platform,
    privacy::links,
};

pub struct Menu {
    pub target: MenuTarget,
    /// Address of the link without its tracking parameters.
    pub clean_link: Option<String>,
    /// What can be opened in a tab, which is not the case of an image written in the page or of a
    /// link to another application.
    pub link: Option<Url>,
    pub image: Option<Url>,
    pub items: Vec<MenuItem>,
    /// Opened on the page, or on a field of the interface.
    pub in_page: bool,
    request: ContextMenuRequest,
}

impl App {
    /// `in_page` tells whether the position is relative to the page or to the interface.
    pub(super) fn open_menu(&mut self, request: ContextMenuRequest, in_page: bool) {
        let mut target = request.target.clone();
        if in_page {
            let insets = self.insets();
            target.x += insets.left as i32;
            target.y += insets.top as i32;
        }
        let link = target
            .link
            .as_deref()
            .and_then(|link| Url::parse(link).ok());
        let image = target
            .image
            .as_deref()
            .and_then(|image| Url::parse(image).ok());
        let clean_link = link.as_ref().map(|url| links::clean(url).into());
        let is_file = self
            .tabs
            .active()
            .is_some_and(|tab| in_page && tab.url.starts_with("file:"));
        let opens = |url: &Url| match url.scheme() {
            "http" | "https" => true,
            "file" => is_file,
            _ => false,
        };
        let mut items = request.items.clone();
        if let Some(tab) = self.tabs.active() {
            // The engine always says that it is possible to go forward.
            for item in &mut items {
                match item.name.as_str() {
                    "back" => item.enabled = tab.can_go_back,
                    "forward" => item.enabled = tab.can_go_forward,
                    _ => {}
                }
            }
        }
        self.menu = Some(Menu {
            target,
            clean_link,
            link: link.filter(opens),
            image: image.filter(opens),
            items,
            in_page,
            request,
        });
    }

    /// Opens the link or the image of the menu in a new tab.
    pub(super) fn open_from_menu(&mut self, is_image: bool, background: bool) {
        let Some(menu) = self.menu.take() else { return };
        // The page may have written in the address what the user gave it.
        if menu.in_page && self.is_wire_cut() {
            return self.toast("bubble-cut");
        }
        let from = menu.target.from;
        let (address, text) = if is_image {
            (menu.image, None)
        } else {
            (menu.link, menu.target.link_text)
        };
        let Some(url) = address else { return };
        let mut target = self.chosen(&url);
        target.is_foreign = menu.in_page && is_foreign(&from, &target.url);
        let opener = self.tabs.active_id();
        if background {
            self.open_behind(opener, target, text);
        } else {
            self.open_in_front(opener, target);
        }
    }

    /// Opens the link of the menu apart from the other tabs.
    pub(super) fn bubble_from_menu(&mut self) {
        let Some(menu) = self.menu.take() else { return };
        if menu.in_page && self.is_wire_cut() {
            return self.toast("bubble-cut");
        }
        self.open_in_bubble(menu.link);
    }

    /// Copies the link of the menu without its tracking parameters.
    pub(super) fn copy_from_menu(&mut self) {
        let Some(menu) = self.menu.take() else { return };
        let Some(link) = menu.clean_link.or(menu.target.link) else {
            return;
        };
        let is_copied = platform::clipboard::copy(&link).is_ok();
        self.toast(if is_copied { "copied" } else { "copy-failed" });
    }

    pub(super) fn copy_address(&self, id: TabId) {
        let Some(tab) = self.tabs.get(id) else { return };
        let is_copied = platform::clipboard::copy(&without_credentials(tab.shown_url())).is_ok();
        self.toast(if is_copied { "copied" } else { "copy-failed" });
    }

    /// Runs a command of the menu, or closes it.
    pub(super) fn close_menu(&mut self, command: Option<i32>) {
        let Some(menu) = self.menu.take() else { return };
        let is_chosen = |item: &&MenuItem| Some(item.command) == command && item.enabled;
        if let (Some(command), Some(item)) = (command, menu.items.iter().find(is_chosen)) {
            // Same as for a link opened in a tab.
            if item.name.starts_with("save") && menu.in_page && self.is_wire_cut() {
                return self.toast("bubble-cut");
            }
            // Copying or pasting acts on the view that has the keyboard.
            if menu.in_page {
                self.set_overlay(false, false);
            }
            menu.request.choose(command);
        }
    }
}
