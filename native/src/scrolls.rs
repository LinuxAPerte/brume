//! How far each thing is scrolled, once drawn: what the user asked for can be past the end.

use crate::interface::View;

#[derive(Debug, Clone, Copy, Default)]
pub struct Scrolls {
    pub tabs: f64,
    /// The page of a new tab.
    pub page: f64,
    /// How many lines of the message of a question are above.
    pub question: f64,
    /// The list of the downloads.
    pub list: f64,
    /// The folders of the bookmarks.
    pub folders: f64,
    pub site: f64,
    /// The addresses that were blocked, in the panel of the site.
    pub hosts: f64,
    /// The accounts of a site, the panel of the Mullvad mode, or the palette.
    pub panel: f64,
}

impl Scrolls {
    /// What is open starts from here the next time, and the part that has the keyboard is in sight.
    pub(crate) fn keep(self, view: &mut View) {
        (view.tabs_scroll, view.page_scroll) = (self.tabs, self.page);
        if let Some(asking) = &mut view.asking {
            asking.scroll = self.question;
        }
        if let Some(list) = &mut view.list {
            (list.scroll, list.is_followed) = (self.list, false);
        }
        let form = view.form.as_mut();
        if let Some(folders) = form.and_then(|form| form.folders.as_mut()) {
            (folders.scroll, folders.is_followed) = (self.folders, false);
        }
        if let Some(site) = &mut view.site {
            (site.scroll, site.hosts_scroll) = (self.site, self.hosts);
            site.is_followed = false;
        }
        if let Some(accounts) = &mut view.accounts {
            (accounts.scroll, accounts.is_followed) = (self.panel, false);
        }
        if let Some(mullvad) = &mut view.mullvad {
            (mullvad.scroll, mullvad.is_followed) = (self.panel, false);
        }
        if let Some(list) = &mut view.group {
            list.scroll = self.panel;
        }
        if let Some(palette) = &mut view.palette {
            (palette.scroll, palette.is_followed) = (self.panel, false);
        }
    }
}
