//! Questions asked by a page that wait for an answer. Dropping one without answering refuses it.

use serde_json::json;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use windows::{
    Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VIRTUAL_KEY, VK_CONTROL, VK_MBUTTON, VK_SHIFT,
    },
    core::{Interface, Result},
};

use super::{protocol::call, spelling, view::View};
use crate::engine::requests::{MenuItem, MenuTarget, Permission};

/// Name given by the engine to a word that can take the place of a wrong one.
const CORRECTION: &str = "spellcheck";
/// The numbers of the engine for them, which no other command has.
const FIRST_CORRECTION: i32 = 41_000;

/// Outcome of `PermissionRequest::read`.
pub enum PermissionQuestion {
    Ask(PermissionRequest),
    /// Refused without asking: sensors, local fonts, MIDI and other rarely used features.
    Refused,
}

pub struct PermissionRequest {
    pub address: String,
    pub permission: Permission,
    args: ICoreWebView2PermissionRequestedEventArgs,
    deferral: ICoreWebView2Deferral,
}

impl PermissionRequest {
    pub(super) fn read(
        args: &ICoreWebView2PermissionRequestedEventArgs,
    ) -> Result<PermissionQuestion> {
        // Choices are stored in the settings of the browser, not in the profile, which is erased.
        // SAFETY: plain setter on a live object.
        unsafe {
            args.cast::<ICoreWebView2PermissionRequestedEventArgs3>()?
                .SetSavesInProfile(false)?;
        }
        let permission = match value!(args, PermissionKind)? {
            COREWEBVIEW2_PERMISSION_KIND_CAMERA => Permission::Camera,
            COREWEBVIEW2_PERMISSION_KIND_MICROPHONE => Permission::Microphone,
            COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION => Permission::Location,
            COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS => Permission::Notifications,
            COREWEBVIEW2_PERMISSION_KIND_CLIPBOARD_READ => Permission::Clipboard,
            COREWEBVIEW2_PERMISSION_KIND_MULTIPLE_AUTOMATIC_DOWNLOADS => Permission::Downloads,
            // Left to the engine: it only lets pages play sound after a click.
            COREWEBVIEW2_PERMISSION_KIND_AUTOPLAY => return Ok(PermissionQuestion::Refused),
            _ => {
                // SAFETY: plain setter on a live object.
                unsafe { args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)? };
                return Ok(PermissionQuestion::Refused);
            }
        };
        Ok(PermissionQuestion::Ask(Self {
            address: text!(args, Uri)?,
            permission,
            args: args.clone(),
            // SAFETY: completed when the request is dropped.
            deferral: unsafe { args.GetDeferral()? },
        }))
    }

    pub fn answer(self, allow: bool) {
        let state = if allow {
            COREWEBVIEW2_PERMISSION_STATE_ALLOW
        } else {
            COREWEBVIEW2_PERMISSION_STATE_DENY
        };
        // SAFETY: plain setter on an object kept alive by its deferral.
        let _ = unsafe { self.args.SetState(state) };
    }
}

impl Drop for PermissionRequest {
    fn drop(&mut self) {
        // SAFETY: the deferral is completed once. If the view is gone, the calls only fail.
        unsafe {
            if value!(self.args, State) == Ok(COREWEBVIEW2_PERMISSION_STATE_DEFAULT) {
                let _ = self.args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY);
            }
            let _ = self.deferral.Complete();
        }
    }
}

/// A page wants to open a new window. It becomes a tab.
pub struct NewWindowRequest {
    pub url: String,
    pub user_initiated: bool,
    /// Ctrl or the middle button was held: the user wants to stay on the current page.
    pub background: bool,
    args: ICoreWebView2NewWindowRequestedEventArgs,
    deferral: ICoreWebView2Deferral,
    /// The view that asked, when nothing else keeps it.
    opener: Option<View>,
}

impl NewWindowRequest {
    pub(super) fn new(args: &ICoreWebView2NewWindowRequestedEventArgs) -> Result<Self> {
        // SAFETY: without this, the engine would open its own window.
        unsafe { args.SetHandled(true)? };
        // SAFETY: plain queries of the keyboard and mouse state.
        let held = |key: VIRTUAL_KEY| unsafe { GetAsyncKeyState(i32::from(key.0)) < 0 };
        Ok(Self {
            url: text!(args, Uri)?,
            user_initiated: flag!(args, IsUserInitiated)?,
            background: (held(VK_CONTROL) || held(VK_MBUTTON)) && !held(VK_SHIFT),
            args: args.clone(),
            // SAFETY: completed when the request is dropped.
            deferral: unsafe { args.GetDeferral()? },
            opener: None,
        })
    }

    /// The engine stops the whole of Brume when the view that asked is closed before the answer: it closes after it.
    pub fn close_after(&mut self, opener: View) {
        opener.set_visible(false);
        self.opener = Some(opener);
    }

    /// Lets the page keep a link with its new window, which login windows need. `view` must be new.
    pub fn open_in(self, view: &View) -> Result<()> {
        // SAFETY: plain setter on an object kept alive by its deferral.
        unsafe { self.args.SetNewWindow(view.raw()) }
    }
}

impl Drop for NewWindowRequest {
    fn drop(&mut self) {
        // SAFETY: the deferral is completed once.
        let _ = unsafe { self.deferral.Complete() };
    }
}

pub struct ContextMenuRequest {
    pub target: MenuTarget,
    pub items: Vec<MenuItem>,
    page: ICoreWebView2,
    args: ICoreWebView2ContextMenuRequestedEventArgs,
    deferral: ICoreWebView2Deferral,
}

impl ContextMenuRequest {
    pub(super) fn new(
        page: &ICoreWebView2,
        args: &ICoreWebView2ContextMenuRequestedEventArgs,
    ) -> Result<Self> {
        // SAFETY: plain calls on live objects; the deferral is completed when dropped.
        unsafe {
            args.SetHandled(true)?;
            let target = args.ContextMenuTarget()?;
            let location = value!(args, Location)?;
            let optional = |present: Result<bool>, text: Result<String>| {
                if present.unwrap_or(false) {
                    text.ok().filter(|t| !t.is_empty())
                } else {
                    None
                }
            };
            let is_image = value!(target, Kind)? == COREWEBVIEW2_CONTEXT_MENU_TARGET_KIND_IMAGE;
            let collection = args.MenuItems()?;
            let mut items = Vec::new();
            for index in 0..value!(collection, Count)? {
                let item = collection.GetValueAtIndex(index)?;
                if value!(item, Kind)? == COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND {
                    items.push(MenuItem {
                        name: text!(item, Name)?,
                        label: text!(item, Label)?.replace('&', ""),
                        command: value!(item, CommandId)?,
                        enabled: flag!(item, IsEnabled)?,
                    });
                }
            }
            let selection = optional(flag!(target, HasSelection), text!(target, SelectionText));
            give_corrections(&mut items, selection.as_deref().unwrap_or_default());
            Ok(Self {
                target: MenuTarget {
                    x: location.x,
                    y: location.y,
                    from: text!(target, FrameUri).unwrap_or_default(),
                    link: optional(flag!(target, HasLinkUri), text!(target, LinkUri)),
                    link_text: optional(flag!(target, HasLinkText), text!(target, LinkText)),
                    // `HasSourceUri` is false even for images.
                    image: optional(Ok(is_image), text!(target, SourceUri)),
                    selection,
                    editable: flag!(target, IsEditable)?,
                },
                items,
                page: page.clone(),
                args: args.clone(),
                deferral: args.GetDeferral()?,
            })
        }
    }

    /// Runs one of the commands listed in `items`.
    pub fn choose(self, command: i32) {
        let mut items = self.items.iter();
        if let Some(word) = items.find(|item| item.command == command && item.name == CORRECTION) {
            // It takes the place of the wrong word, which is selected.
            let word = json!({ "text": word.label });
            return call(&self.page, "Input.insertText", &word, |_| {});
        }
        // SAFETY: plain setter on an object kept alive by its deferral.
        let _ = unsafe { self.args.SetSelectedCommandId(command) };
    }
}

/// The engine leaves the words empty: Windows gives them.
fn give_corrections(items: &mut Vec<MenuItem>, wrong: &str) {
    if !items.iter().any(|item| item.name == CORRECTION) {
        return;
    }
    items.retain(|item| item.name != CORRECTION);
    let words = spelling::corrections(wrong)
        .into_iter()
        .zip(FIRST_CORRECTION..);
    items.extend(words.map(|(label, command)| MenuItem {
        name: CORRECTION.into(),
        label,
        command,
        enabled: true,
    }));
}

impl Drop for ContextMenuRequest {
    fn drop(&mut self) {
        // SAFETY: the deferral is completed once.
        let _ = unsafe { self.deferral.Complete() };
    }
}
