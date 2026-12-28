//! What a page whose view was closed looked like, until the page itself is drawn again, see decision 57.

use serde_json::json;

use super::simple::look_at;
use crate::{
    geometry::Area,
    interface::Interface,
    palette,
    pen::Pen,
    scene::{Id, Role},
};

/// The bars show it behind the page, and above it too: the page can be drawn before it is where the user was.
pub fn draw(pen: &mut Pen<'_>, page: Area) -> Option<Area> {
    let version = pen.state.page.as_ref()?.picture?;
    let place = pen.units.rect(page);
    if place.is_empty() {
        return None;
    }
    let size = (place.width(), place.height());
    let picture = pen
        .gallery
        .page
        .covering((pen.state.tabs.active?, version), size)?;
    pen.picture(&picture, page.x, page.y, 1);
    Some(page)
}

/// The same above the page. The first press is for the page, which comes at once.
pub fn above(pen: &mut Pen<'_>, page: Area) -> Option<Area> {
    let area = draw(pen, page)?;
    pen.part(Id::PagePicture, area, Role::None, String::new());
    Some(area)
}

impl Interface {
    /// The tab and the version of the picture that the state names and that was not given yet.
    pub fn missing_picture(&self) -> Option<(u32, u32)> {
        let version = self.state.page.as_ref()?.picture?;
        let wanted = (self.state.tabs.active?, version);
        (!self.gallery.page.has(wanted)).then_some(wanted)
    }

    /// The picture of a page, as a JPEG file.
    pub fn set_picture(&mut self, wanted: (u32, u32), file: &[u8]) {
        self.gallery.page.set(wanted, file);
    }

    /// It takes as much memory as a window.
    pub(crate) fn follow_picture(&mut self) {
        let page = self.state.page.as_ref();
        if page.is_none_or(|page| page.picture.is_none()) {
            self.gallery.page.forget();
        }
    }

    /// The tab chosen in the palette of the simple style, and the version of its picture that was not given yet. Give it
    /// with `set_look`, then call `arrange`. The picture of before is forgotten when the palette goes away.
    pub fn missing_look(&mut self) -> Option<(u32, u32)> {
        let wanted = if let Some(palette) = &self.view.palette {
            let groups = palette::groups(&self.state, &palette.text, self.texts());
            let (tab, _) = palette::chosen(&self.state, &groups, palette.current)?;
            (tab.id, look_at::picture(tab)?)
        } else if let Some(list) = &self.view.group {
            let tab = list.shown(&self.state)?;
            (tab.id, look_at::picture(tab)?)
        } else if let Some((id, _)) = self.view.look {
            let tab = self.state.tabs.list.iter().find(|tab| tab.id == id)?;
            (id, look_at::picture(tab)?)
        } else {
            self.gallery.look.forget();
            return None;
        };
        (!self.gallery.look.has(wanted)).then_some(wanted)
    }

    pub fn set_look(&mut self, wanted: (u32, u32), file: &[u8]) {
        self.gallery.look.set(wanted, file);
    }

    /// Lets the page itself be seen, if it is there.
    pub(crate) fn leave_picture(&mut self) {
        self.send(json!({ "cmd": "leave-picture" }));
    }
}
