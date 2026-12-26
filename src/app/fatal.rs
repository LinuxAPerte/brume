//! The reasons that stop the program. The interface cannot show them, so their texts are not in
//! `ui/texts`.

use std::path::PathBuf;

use crate::{platform::shell, storage::settings::Language};

const ENGINE: &str = if cfg!(windows) {
    "WebView2"
} else {
    "WebKitGTK"
};

/// The last value of a variant is the reason given by Windows, already in the language of the user.
#[derive(Debug)]
pub enum Fatal {
    NoUserFolder,
    NoDataFolder(PathBuf, String),
    LongDataFolder(PathBuf),
    AlreadyRunning,
    NoWebView,
    Settings(PathBuf, String),
    Bookmarks(PathBuf, String),
    LastSession(PathBuf, String),
    Window(String),
    Engine(String),
    Interface(String),
    EngineKeepsStopping,
}

impl Fatal {
    pub fn text(&self, language: Language) -> String {
        let is_french = match language {
            Language::System => shell::speaks_french(),
            Language::English => false,
            Language::French => true,
        };
        if is_french {
            self.french()
        } else {
            self.english()
        }
    }

    fn english(&self) -> String {
        match self {
            Self::NoUserFolder => "Brume cannot find your user folder.".into(),
            Self::NoDataFolder(folder, reason) => format!(
                "Brume cannot use its data folder.\n\n{}\n{reason}",
                folder.display()
            ),
            Self::LongDataFolder(folder) => format!(
                "The path of the data folder is too long for WebView2. Choose a shorter one.\n\n{}",
                folder.display()
            ),
            Self::AlreadyRunning => {
                "Brume is already running and does not answer. Wait a moment, or end it in the \
                 Task Manager, then start it again."
                    .into()
            }
            Self::NoWebView => "Microsoft Edge WebView2 Runtime is missing. Install it from \
                 https://developer.microsoft.com/microsoft-edge/webview2/ and start Brume again."
                .into(),
            Self::Settings(file, reason) => format!(
                "Brume did not start: it cannot read the settings, so it does not know your \
                 privacy choices.\n\n{}\n{reason}\n\nClose the program that uses this file, repair \
                 the file, or delete it to start again with the default settings.",
                file.display()
            ),
            Self::Bookmarks(file, reason) => format!(
                "Brume did not start: it cannot read the bookmarks, and would replace them with an \
                 empty list.\n\n{}\n{reason}\n\nClose the program that uses this file and start \
                 Brume again.",
                file.display()
            ),
            Self::LastSession(folder, reason) => format!(
                "Brume did not start: it cannot erase the data of the last session.\n\n{}\n\
                 {reason}\n\nClose the programs that use this folder and start Brume again.",
                folder.display()
            ),
            Self::Window(reason) => format!("Brume cannot open its window.\n\n{reason}"),
            Self::Engine(reason) => format!(
                "{ENGINE} cannot start. Restart the computer or repair {ENGINE}.\n\n{reason}"
            ),
            Self::Interface(reason) => format!("Brume cannot show its interface.\n\n{reason}"),
            Self::EngineKeepsStopping => {
                format!("{ENGINE} keeps stopping. Restart the computer or repair {ENGINE}.")
            }
        }
    }

    fn french(&self) -> String {
        match self {
            Self::NoUserFolder => "Brume ne trouve pas votre dossier d’utilisateur.".into(),
            Self::NoDataFolder(folder, reason) => format!(
                "Brume ne peut pas utiliser son dossier de données.\n\n{}\n{reason}",
                folder.display()
            ),
            Self::LongDataFolder(folder) => format!(
                "Le chemin du dossier de données est trop long pour WebView2. Choisissez-en un plus \
                 court.\n\n{}",
                folder.display()
            ),
            Self::AlreadyRunning => {
                "Brume est déjà ouvert et ne répond pas. Attendez un instant, ou arrêtez-le dans \
                 le Gestionnaire des tâches, puis relancez-le."
                    .into()
            }
            Self::NoWebView => "Il manque Microsoft Edge WebView2 Runtime. Installez-le depuis \
                 https://developer.microsoft.com/microsoft-edge/webview2/ puis relancez Brume."
                .into(),
            Self::Settings(file, reason) => format!(
                "Brume n’a pas démarré : il ne peut pas lire les réglages, donc il ne connaît pas \
                 vos choix de vie privée.\n\n{}\n{reason}\n\nFermez le programme qui utilise ce \
                 fichier, réparez le fichier, ou supprimez-le pour repartir avec les réglages par \
                 défaut.",
                file.display()
            ),
            Self::Bookmarks(file, reason) => format!(
                "Brume n’a pas démarré : il ne peut pas lire les favoris et les remplacerait par \
                 une liste vide.\n\n{}\n{reason}\n\nFermez le programme qui utilise ce fichier, \
                 puis relancez Brume.",
                file.display()
            ),
            Self::LastSession(folder, reason) => format!(
                "Brume n’a pas démarré : il ne peut pas effacer les données de la dernière \
                 session.\n\n{}\n{reason}\n\nFermez les programmes qui utilisent ce dossier, puis \
                 relancez Brume.",
                folder.display()
            ),
            Self::Window(reason) => format!("Brume ne peut pas ouvrir sa fenêtre.\n\n{reason}"),
            Self::Engine(reason) => format!(
                "{ENGINE} ne peut pas démarrer. Redémarrez l’ordinateur ou réparez {ENGINE}.\n\n\
                 {reason}"
            ),
            Self::Interface(reason) => {
                format!("Brume ne peut pas afficher son interface.\n\n{reason}")
            }
            Self::EngineKeepsStopping => {
                format!(
                    "{ENGINE} s’arrête sans cesse. Redémarrez l’ordinateur ou réparez {ENGINE}."
                )
            }
        }
    }
}
