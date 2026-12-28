//! What comes when the mouse rests on a tab: its page, if it is asleep, then a card that shows what it looks like.

use serde_json::json;

use crate::{interface::Interface, scene::Id, state::Tab};

/// Milliseconds that the mouse stays on a tab before a press is likely.
const APPROACH: u64 = 80;
/// The same before the card, as in `ui/column.js`.
const REST: u64 = 600;

impl Interface {
    /// Whether the mouse can use what is above the page. A notice leaves it to the page.
    pub const fn is_panel_used(&self) -> bool {
        self.has_keyboard()
            || self.view.typing.is_some()
            || self.has_picture
            || self.view.group.is_some()
    }

    /// The pages of other tabs are shown: what is missing has to be drawn.
    pub const fn shows_other_pages(&self) -> bool {
        self.view.look.is_some() || self.view.group.is_some()
    }

    /// The page of a sleeping tab is opened when the mouse rests on it: it is there sooner.
    fn follow_approach(&mut self) {
        let over = match self.view.hover {
            Some(Id::Tab(id)) => {
                let is_closed = |tab: &Tab| tab.id == id && tab.sleep == "closed";
                self.state.tabs.list.iter().any(is_closed).then_some(id)
            }
            _ => None,
        };
        let now = self.view.now;
        self.mouse.approach = match (over, self.mouse.approach) {
            (None, _) => None,
            (Some(id), Some((same, time))) if id == same => match time {
                Some(time) if time <= now => {
                    self.send(json!({ "cmd": "approach-tab", "id": id }));
                    Some((id, None))
                }
                time => Some((id, time)),
            },
            (Some(id), _) => Some((id, Some(now + APPROACH))),
        };
        if let Some((_, Some(time))) = self.mouse.approach {
            self.wake_at(time);
        }
    }

    /// Something changes by itself then.
    fn wake_at(&mut self, time: u64) {
        let left = time.saturating_sub(self.view.now) as u32;
        self.next_move = Some(self.next_move.map_or(left, |next| next.min(left)));
    }

    /// The card of the tab under the mouse, next to the column. Nothing can be pressed there.
    pub(crate) fn follow_look(&mut self) {
        let settings = &self.state.settings;
        let is_offered = settings.hover_preview && settings.is_simple() && settings.is_vertical();
        let is_free =
            !self.has_keyboard() && self.mouse.held.is_none() && self.view.group.is_none();
        let over = match self.view.hover {
            Some(Id::Tab(id) | Id::CloseTab(id) | Id::MuteTab(id)) => Some(id),
            _ => None,
        };
        let over = over.filter(|&id| is_offered && is_free && Some(id) != self.state.tabs.active);
        let now = self.view.now;
        let known = self.mouse.rested;
        self.mouse.rested =
            over.map(|id| known.filter(|&(same, _)| same == id).unwrap_or((id, now)));
        let rested = (self.mouse.rested).filter(|(_, since)| now.saturating_sub(*since) >= REST);
        let place = |id| self.scene.part(Id::Tab(id)).map(|part| part.area.top);
        let look = rested.and_then(|(id, _)| Some((id, place(id)?)));
        if look.is_some() && self.view.look.is_none() {
            // The pages that nobody has looked at yet are drawn once.
            self.send(json!({ "cmd": "previews" }));
        }
        self.view.look = look;
    }

    /// Comes back when something changes without another gesture.
    pub(crate) fn follow_time(&mut self) {
        self.follow_approach();
        if let Some(end) = self.end_of_branch() {
            self.wake_at(end);
        }
        if let Some(end) = self.end_of_group_list() {
            self.wake_at(end);
        }
        if let (Some((_, since)), None) = (self.mouse.rested, self.view.look) {
            self.wake_at(since + REST);
        }
    }
}
