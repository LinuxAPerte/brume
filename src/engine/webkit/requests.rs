//! Questions asked by a page that wait for an answer. Dropping one without answering refuses it.

use std::{cell::RefCell, rc::Rc};

use gtk::{gdk, glib, prelude::*};
use webkit::prelude::*;

use super::{downloads::DownloadRequest, view::View};
use crate::{
    engine::{
        ViewClient, ViewEvent,
        requests::{MenuItem, MenuTarget, Permission},
    },
    platform::Result,
};

pub struct PermissionRequest {
    pub address: String,
    pub permission: Permission,
    asked: Asked,
}

enum Asked {
    Engine(webkit::PermissionRequest),
    /// The page sends one more file. Dropped, it is not received.
    File {
        file: DownloadRequest,
        client: Rc<dyn ViewClient>,
        _place: Rc<()>,
    },
    Answered,
}

impl PermissionRequest {
    /// Returns `None` for what is refused without asking: identifiers of the devices, protected media,
    /// data of other sites and other rarely used features.
    pub(super) fn read(address: String, request: &webkit::PermissionRequest) -> Option<Self> {
        let media = request.downcast_ref::<webkit::UserMediaPermissionRequest>();
        let permission = if let Some(media) = media {
            if webkit::functions::user_media_permission_is_for_display_device(media) {
                return None;
            }
            if webkit::functions::user_media_permission_is_for_video_device(media) {
                Permission::Camera
            } else {
                Permission::Microphone
            }
        } else if request.is::<webkit::GeolocationPermissionRequest>() {
            Permission::Location
        } else if request.is::<webkit::NotificationPermissionRequest>() {
            Permission::Notifications
        } else if request.is::<webkit::ClipboardPermissionRequest>() {
            Permission::Clipboard
        } else {
            return None;
        };
        Some(Self {
            address,
            permission,
            asked: Asked::Engine(request.clone()),
        })
    }

    pub(super) fn for_file(
        address: String,
        file: DownloadRequest,
        client: Rc<dyn ViewClient>,
        place: Rc<()>,
    ) -> Self {
        Self {
            address,
            permission: Permission::Downloads,
            asked: Asked::File {
                file,
                client,
                _place: place,
            },
        }
    }

    pub fn answer(mut self, allow: bool) {
        if allow {
            match std::mem::replace(&mut self.asked, Asked::Answered) {
                Asked::Engine(request) => request.allow(),
                Asked::File { file, client, .. } => client.event(ViewEvent::Download(file)),
                Asked::Answered => {}
            }
        }
    }
}

impl Drop for PermissionRequest {
    fn drop(&mut self) {
        if let Asked::Engine(request) = &self.asked {
            request.deny();
        }
    }
}

/// A page wants to open a new window. It becomes a tab.
pub struct NewWindowRequest {
    pub url: String,
    pub user_initiated: bool,
    /// Ctrl or the middle button was held: the user wants to stay on the current page.
    pub background: bool,
    /// None is made for a page that asks without a click: it could ask for thousands of them.
    popup: Option<Popup>,
    /// An extension only gave the address, from one of its own pages.
    is_address: bool,
}

/// A question of the engine, and what it is about.
type Held = (webkit::PolicyDecision, webkit::PolicyDecisionType);

/// The engine wants the view at once, long before the tab exists. Its questions wait for the tab.
pub(super) struct Popup {
    pub web: webkit::WebView,
    listener: Option<glib::SignalHandlerId>,
    held: Rc<RefCell<Vec<Held>>>,
}

impl Popup {
    pub fn new(web: webkit::WebView) -> Self {
        let held = Rc::new(RefCell::new(Vec::new()));
        let kept = held.clone();
        let listener = web.connect_decide_policy(move |_, decision, kind| {
            kept.borrow_mut().push((decision.clone(), kind));
            true
        });
        Self {
            web,
            listener: Some(listener),
            held,
        }
    }

    /// Gives back the questions that were asked meanwhile.
    pub fn release(mut self) -> Vec<Held> {
        if let Some(listener) = self.listener.take() {
            self.web.disconnect(listener);
        }
        self.held.take()
    }
}

impl Drop for Popup {
    fn drop(&mut self) {
        // Otherwise the engine takes the silence for an agreement.
        for (decision, _) in self.held.take() {
            decision.ignore();
        }
    }
}

/// Whether the tab that a click asks for stays behind. Nothing for a click that asks for no tab.
pub(super) fn stays_behind(action: &mut webkit::NavigationAction) -> Option<bool> {
    let held = gdk::ModifierType::from_bits_truncate(action.modifiers());
    let is_in_front = held.contains(gdk::ModifierType::SHIFT_MASK);
    let is_asked = is_in_front
        || held.contains(gdk::ModifierType::CONTROL_MASK)
        || action.mouse_button() == gdk::BUTTON_MIDDLE;
    is_asked.then_some(!is_in_front)
}

impl NewWindowRequest {
    pub(super) fn new(action: &mut webkit::NavigationAction, web: Option<webkit::WebView>) -> Self {
        Self {
            url: action
                .request()
                .and_then(|request| request.uri())
                .map(Into::into)
                .unwrap_or_default(),
            user_initiated: action.is_user_gesture(),
            background: stays_behind(action) == Some(true),
            popup: web.map(Popup::new),
            is_address: false,
        }
    }

    /// The user pressed something in a page of an extension, which opens this address.
    pub(super) fn asked(url: String) -> Self {
        Self {
            url,
            user_initiated: true,
            background: false,
            popup: None,
            is_address: true,
        }
    }

    /// The small window that asks is only closed.
    pub fn close_after(&mut self, view: View) {
        drop(view);
    }

    /// Lets the page keep a link with its new window, which login windows need. `view` must be new.
    pub fn open_in(self, view: &View) -> Result<()> {
        if let Some(popup) = self.popup {
            view.adopt(popup);
        } else if self.is_address {
            view.navigate(&self.url)?;
        }
        Ok(())
    }
}

pub struct ContextMenuRequest {
    pub target: MenuTarget,
    pub items: Vec<MenuItem>,
    menu: webkit::ContextMenu,
    web: glib::WeakRef<webkit::WebView>,
    client: Rc<dyn ViewClient>,
}

impl ContextMenuRequest {
    pub(super) fn new(
        web: &webkit::WebView,
        menu: &webkit::ContextMenu,
        hit: &webkit::HitTestResult,
        (x, y): (i32, i32),
        from: String,
        client: Rc<dyn ViewClient>,
    ) -> Self {
        let items = menu
            .items()
            .iter()
            .enumerate()
            .filter_map(|(index, item)| {
                Some(MenuItem {
                    name: name_of(item.stock_action())?.to_owned(),
                    label: String::new(),
                    command: index as i32,
                    enabled: item.gaction().is_none_or(|action| action.is_enabled()),
                })
            })
            .collect();
        let text =
            |is_there: bool, text: Option<glib::GString>| text.filter(|_| is_there).map(Into::into);
        Self {
            target: MenuTarget {
                x,
                y,
                from,
                link: text(hit.context_is_link(), hit.link_uri()),
                link_text: text(hit.context_is_link(), hit.link_label()),
                image: text(hit.context_is_image(), hit.image_uri()),
                // The engine only tells that there is one.
                selection: hit.context_is_selection().then(String::new),
                editable: hit.context_is_editable(),
            },
            items,
            menu: menu.clone(),
            web: web.downgrade(),
            client,
        }
    }

    /// Runs one of the commands listed in `items`. The ones of the engine only work in its own menu, which is never shown.
    pub fn choose(self, command: i32) {
        use webkit::ContextMenuAction as Action;
        let item = u32::try_from(command)
            .ok()
            .and_then(|index| self.menu.item_at_position(index));
        let (Some(item), Some(web)) = (item, self.web.upgrade()) else {
            return;
        };
        let save = |address: Option<&String>| {
            if let Some(address) = address {
                web.download_uri(address);
            }
        };
        match item.stock_action() {
            Action::GoBack => web.go_back(),
            Action::GoForward => web.go_forward(),
            Action::Reload => web.reload(),
            Action::Copy => web.execute_editing_command("Copy"),
            Action::Cut => web.execute_editing_command("Cut"),
            Action::Paste => {
                self.client.receives();
                web.execute_editing_command("Paste");
            }
            Action::SelectAll => web.execute_editing_command("SelectAll"),
            Action::DownloadLinkToDisk => save(self.target.link.as_ref()),
            Action::DownloadImageToDisk => save(self.target.image.as_ref()),
            Action::CopyImageUrlToClipboard => {
                if let Some(address) = &self.target.image {
                    web.clipboard().set_text(address);
                }
            }
            _ => {}
        }
    }
}

/// The names that the interface knows. The other commands are not proposed: the engine gives no other way to copy the points
/// of an image.
fn name_of(action: webkit::ContextMenuAction) -> Option<&'static str> {
    use webkit::ContextMenuAction as Action;
    Some(match action {
        Action::GoBack => "back",
        Action::GoForward => "forward",
        Action::Reload => "reload",
        Action::Copy => "copy",
        Action::Cut => "cut",
        Action::Paste => "paste",
        Action::SelectAll => "selectAll",
        Action::DownloadLinkToDisk => "saveLinkAs",
        Action::CopyImageUrlToClipboard => "copyImageLocation",
        Action::DownloadImageToDisk => "saveImageAs",
        _ => return None,
    })
}
