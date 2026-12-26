//! Questions asked by a page that wait for an answer. Dropping one without answering refuses it.

pub use super::backend::requests::{ContextMenuRequest, NewWindowRequest, PermissionRequest};

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "kebab-case")]
pub enum Permission {
    Camera,
    Microphone,
    Location,
    Notifications,
    Clipboard,
    /// Several downloads started by the page itself.
    Downloads,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct MenuItem {
    /// Stable name given by the engine, such as `copy` or `reload`.
    pub name: String,
    pub label: String,
    pub command: i32,
    pub enabled: bool,
}

/// What is under the pointer when a context menu opens.
#[derive(Debug, Clone, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MenuTarget {
    pub x: i32,
    pub y: i32,
    /// Site of the frame that holds what was pressed. Empty when it is not known.
    pub from: String,
    pub link: Option<String>,
    pub link_text: Option<String>,
    pub image: Option<String>,
    pub selection: Option<String>,
    pub editable: bool,
}
