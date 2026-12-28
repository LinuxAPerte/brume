//! The list of a folded group, while the mouse is on its icons or on its tag. The keyboard stays in the page.

use serde_json::json;

use crate::{
    bars::simple::column::is_narrow,
    column::Column,
    interface::Interface,
    scene::Id,
    state::{State, Tab},
};

/// Milliseconds before it opens and before it leaves, as in `ui/column.js`.
const LINGER: u64 = 160;

/// What can be pressed there, beside the tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InList {
    Frame,
    Add,
    Edit,
}

#[derive(Debug)]
pub struct GroupList {
    pub group: u32,
    /// The corner of its button, in pixels.
    pub place: (i32, i32),
    /// The tab under the mouse, whose page is shown.
    pub look: Option<u32>,
    pub scroll: f64,
    /// The mouse is elsewhere: it leaves then.
    until: Option<u64>,
}

impl GroupList {
    /// The tab that it shows: the last one under the mouse, or the one in use.
    pub fn shown<'a>(&self, state: &'a State) -> Option<&'a Tab> {
        let tabs = || state.tabs.in_group(Some(self.group));
        let find = |id: Option<u32>| tabs().find(|tab| Some(tab.id) == id);
        find(self.look)
            .or_else(|| find(state.tabs.active))
            .or_else(|| tabs().next())
    }
}

impl Interface {
    /// A folded group whose tabs are out of sight, under the mouse, and the corner where its list opens.
    fn listed_group(&self) -> Option<(u32, (i32, i32))> {
        let hover = self.view.hover?;
        let Id::Column(Column::Group(id)) = hover else {
            return None;
        };
        let State { settings, tabs, .. } = &self.state;
        let is_folded = tabs.groups.iter().any(|one| one.id == id && one.is_folded);
        let width = f64::from(self.size.0) / self.units.scale;
        let is_offered = settings.is_simple()
            && is_folded
            && (!settings.is_vertical() || is_narrow(settings, width));
        let area = self.scene.part(hover).filter(|_| is_offered)?.area;
        let place = if settings.is_vertical() {
            (area.right, area.top)
        } else {
            (area.left, area.bottom)
        };
        Some((id, place))
    }

    pub(crate) fn is_in_group_list(&self) -> bool {
        let is_there = |(x, y)| self.panel.scene.at(x, y).is_some();
        self.view.group.is_some()
            && self.view.hover.is_some()
            && self.mouse.place.is_some_and(is_there)
    }

    pub(crate) fn follow_group_list(&mut self) {
        let now = self.view.now;
        if self.has_keyboard() || self.mouse.held.is_some() {
            self.view.group = None;
        }
        let head = self.listed_group().filter(|_| !self.has_keyboard());
        let waiting = self
            .mouse
            .waiting
            .filter(|(id, _)| Some(*id) == head.map(|(id, _)| id));
        self.mouse.waiting = head.map(|(id, _)| waiting.unwrap_or((id, now)));
        let is_inside = self.is_in_group_list();
        if let Some((group, place)) = head
            && self
                .view
                .group
                .as_ref()
                .is_none_or(|list| list.group != group)
            && self
                .mouse
                .waiting
                .is_some_and(|(_, since)| now >= since + LINGER)
        {
            self.view.group = Some(GroupList {
                group,
                place,
                look: None,
                scroll: 0.0,
                until: None,
            });
            self.send(json!({ "cmd": "previews" }));
        }
        let hover = self.view.hover;
        let Some(list) = &mut self.view.group else {
            return;
        };
        let is_kept = is_inside || head.is_some();
        list.until = (!is_kept).then(|| list.until.unwrap_or(now + LINGER));
        if let (true, Some(Id::Tab(id) | Id::CloseTab(id) | Id::MuteTab(id))) = (is_inside, hover) {
            list.look = Some(id);
        }
        let is_empty = self.state.tabs.in_group(Some(list.group)).next().is_none();
        if is_empty || list.until.is_some_and(|end| end <= now) {
            self.view.group = None;
        }
    }

    /// When it opens or leaves without another gesture.
    pub(crate) fn end_of_group_list(&self) -> Option<u64> {
        let opened = self.view.group.as_ref();
        let coming = (self.mouse.waiting)
            .filter(|(id, _)| opened.is_none_or(|list| list.group != *id))
            .map(|(_, since)| since + LINGER);
        coming.or_else(|| opened?.until)
    }

    pub(crate) fn use_group_list(&mut self, part: InList) {
        let Some(list) = self.view.group.take_if(|_| part != InList::Frame) else {
            return;
        };
        let scale = self.units.scale;
        let (x, y) = (
            f64::from(list.place.0) / scale,
            f64::from(list.place.1) / scale,
        );
        self.send(if part == InList::Add {
            json!({ "cmd": "group", "action": "add", "id": list.group })
        } else {
            let data = json!({ "group": list.group, "x": x, "y": y });
            json!({ "cmd": "open", "panel": "group-edit", "data": data })
        });
    }
}
