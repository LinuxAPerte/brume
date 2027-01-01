//! What the hidden page is asked to do in the pages.

use serde_json::json;

use super::Blocker;
use crate::{engine::view::Picture, privacy::filters::PageStyle};

/// Frames of closed tabs stay until then. The others only receive their whole style sheet once more.
const MAX_STYLED: usize = 1000;

/// What a document received to hide its elements.
pub(super) struct Styled {
    document: u32,
    address: String,
    page: PageStyle,
}

impl Blocker {
    /// Asks what is typed now in some frames, before the answer `Message::Fields`.
    pub fn read_fields(&self, id: u32, tab: i64, frames: &[i64]) {
        self.post(&json!({ "op": "read-fields", "id": id, "tab": tab, "frames": frames }));
    }

    /// Hides in a document the elements named by the lists, when these classes and ids appear in it.
    pub fn hide(
        &mut self,
        (tab, frame): (i64, i64),
        document: u32,
        address: &str,
        classes: &[String],
        ids: &[String],
    ) {
        let Some(cosmetics) = &self.cosmetics else {
            return;
        };
        let former = self.styled.remove(&(tab, frame));
        let mut page = match former.filter(|former| former.document == document) {
            Some(former) if former.address == address => former.page,
            // A document can change its address, and keeps what it received.
            former => {
                let page = cosmetics.page(address);
                let former = former.map(|former| former.page);
                former.filter(|it| it.is_same(&page)).unwrap_or(page)
            }
        };
        let css = cosmetics.css_for(&mut page, classes, ids);
        if self.styled.len() >= MAX_STYLED {
            self.styled.clear();
        }
        let address = address.to_owned();
        let styled = Styled {
            document,
            address,
            page,
        };
        self.styled.insert((tab, frame), styled);
        if !css.is_empty() {
            self.post(&json!({ "op": "hide", "tab": tab, "frame": frame, "css": css }));
        }
    }

    /// Draws the lists of a page inside it, instead of a window for each. In all its frames without `frame`.
    pub fn draw_lists(&self, tab: i64, frame: Option<i64>, in_page: bool) {
        self.post(&json!({ "op": "lists", "tab": tab, "frame": frame, "in_page": in_page }));
    }

    /// Asks for the article of a page.
    pub fn read(&self, tab: i64, turn: u32) {
        self.post(&json!({ "op": "read", "tab": tab, "turn": turn }));
    }

    #[cfg(windows)]
    pub fn are_you_there(&self) {
        self.post(&json!({ "op": "alive" }));
    }

    /// Asks for pictures drawn again, as JPEG.
    pub fn draw(&self, tab: i64, turn: u32, pictures: &[Option<Picture>]) {
        self.post(&json!({ "op": "draw", "tab": tab, "turn": turn, "pictures": pictures }));
    }

    /// Asks what goes on in a page. There is no answer when the page cannot be read.
    pub fn look_at(&self, tab: i64, turn: u32) {
        self.post(&json!({ "op": "look", "tab": tab, "turn": turn }));
    }
}
