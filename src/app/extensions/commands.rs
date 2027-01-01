//! What the interface asks about the extensions.

use serde::Deserialize;

use super::{App, window::Place};

#[derive(Deserialize)]
#[serde(
    tag = "cmd",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
pub enum ExtensionCommand {
    /// The link of an extension, or nothing for the one of the page.
    AddExtension {
        link: Option<String>,
    },
    AddExtensionFile {
        file: String,
    },
    AcceptExtension,
    /// Shows what its newer version asks for.
    ShowExtensionUpdate {
        id: String,
    },
    ForgetExtension,
    /// The user looks at the extensions.
    AskExtensions,
    OpenExtension {
        id: String,
    },
    /// Where its small window goes, or nothing once its card is closed.
    PlaceExtension {
        place: Option<Place>,
    },
    OpenExtensionOptions {
        id: String,
    },
    TurnExtension {
        id: String,
        is_on: bool,
    },
    PinExtension {
        id: String,
        is_pinned: bool,
    },
    RemoveExtension {
        id: String,
    },
}

impl App {
    pub(in crate::app) fn extension_command(&mut self, command: ExtensionCommand) {
        match command {
            ExtensionCommand::AddExtension { link } => {
                let page = || self.tabs.active().map(|tab| tab.url.clone());
                if let Some(link) = link.or_else(page) {
                    self.add(|app| app.add_extension(&link));
                }
            }
            ExtensionCommand::AddExtensionFile { file } => {
                self.add(|app| app.add_extension_file(&file));
            }
            ExtensionCommand::AcceptExtension => self.accept_extension(),
            ExtensionCommand::ShowExtensionUpdate { id } => self.show_update(&id),
            ExtensionCommand::AskExtensions => self.ask_extensions(),
            ExtensionCommand::ForgetExtension => self.forget_adding(),
            ExtensionCommand::OpenExtension { id } => self.ask_for_extension(id),
            ExtensionCommand::PlaceExtension { place } => self.place_extension(place),
            ExtensionCommand::OpenExtensionOptions { id } => self.open_extension_options(&id),
            ExtensionCommand::TurnExtension { id, is_on } => self.turn_extension(&id, is_on),
            ExtensionCommand::PinExtension { id, is_pinned } => self.pin_extension(&id, is_pinned),
            ExtensionCommand::RemoveExtension { id } => self.remove_extension(&id),
        }
    }
}
