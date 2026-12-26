//! French texts of the dialogs.

use super::{Folders, Offers, Screen, Words};
#[cfg(windows)]
use crate::platform::dialog::StyleWords;
use crate::{
    install::Step,
    uninstall::{Data, Report},
};

/// The words that depend on the system.
#[cfg(windows)]
mod system {
    pub const REGISTRATION: &str = "Étape 4 sur 4 : ajout aux applications de Windows.";
    pub const MENU: &str = "le menu Démarrer";
    pub const NAME: &str = "Windows";
    pub const ERASED: &str = "Supprimer mes données : favoris, réglages, mots de passe enregistrés et sites qui restent \
         connectés";
    pub const FORGOTTEN: &str = "Cookies, cache et historique sont effacés à la fermeture, sauf pour les sites que vous \
         gardez.";
    pub const SHIELD: &str = "Le bouclier de la barre d’adresse compte les blocages.";
}
#[cfg(target_os = "linux")]
mod system {
    pub const REGISTRATION: &str = "Étape 4 sur 4 : inscription de la version.";
    pub const MENU: &str = "le menu des applications";
    pub const NAME: &str = "Le système";
    pub const ERASED: &str = "Supprimer mes données : favoris et réglages";
    pub const FORGOTTEN: &str = "Cookies, cache et historique sont effacés à la fermeture.";
    pub const SHIELD: &str = "Le bouclier de la barre d’adresse coupe le bloqueur pour un site.";
}

pub const OFFERS: Offers = Offers {
    data_choices: ["Garder mes données", system::ERASED],
    desktop_shortcut: "Raccourci sur le bureau",
    promises: [
        "Cette installation n’envoie rien sur Internet.",
        "Brume bloque pubs et pisteurs, et nettoie les liens.",
        system::FORGOTTEN,
    ],
    first_steps: [
        "Vos favoris sont dans un autre navigateur ? Réglages, puis Import.",
        system::SHIELD,
        "Vous avez le VPN Mullvad ? Son mode est à côté de la barre d’adresse.",
    ],
};

#[cfg(windows)]
pub const STYLES: StyleWords = StyleWords {
    labels: [
        "Simple : clair et moderne, sans pixels.",
        "Pixel : le style d’origine de Brume, dessiné au pixel.",
    ],
    pictures: ["Voir Simple en grand", "Voir Pixel en grand"],
    trials: ["Essayer Simple en vrai", "Essayer Pixel en vrai"],
    shades: ["Voir en sombre", "Voir en clair"],
    hints: [
        "Cochez au moins un style.",
        "Pixel est déjà dans le programme : vous pourrez l’ajouter dans les réglages, sans rien télécharger.",
        "Simple est déjà dans le programme : vous pourrez l’ajouter dans les réglages, sans rien télécharger.",
        "Vous passerez d’un style à l’autre quand vous voulez, sans redémarrer Brume.",
    ],
    face_to_face: "Les deux styles, côte à côte",
    back: "Retour",
};

pub fn words(screen: &Screen) -> Words {
    let (title, text, buttons): (_, String, &[_]) = match screen {
        Screen::Install { version, folder } => (
            "Installer Brume",
            format!(
                "Version {version}, pour vous uniquement.\nDossier : {}",
                folder.display()
            ),
            &["Installer", "Annuler"],
        ),
        Screen::Update { from, to } => (
            "Mettre à jour Brume",
            format!(
                "La version {from} est installée. La version {to} va la remplacer. Vos données sont \
                 gardées."
            ),
            &["Mettre à jour", "Annuler"],
        ),
        #[cfg(windows)]
        Screen::UpdateWithStyle { from, to } => (
            "Mettre à jour Brume",
            format!(
                "La version {from} est installée. La version {to} va la remplacer. Vos données et votre style \
                 sont gardés. Brume a aussi un nouveau style, Simple."
            ),
            &["Mettre à jour", "Voir le nouveau style", "Annuler"],
        ),
        #[cfg(windows)]
        Screen::Styles {
            version,
            folder,
            is_update,
        } => (
            "Choisissez votre style",
            if *is_update {
                format!("Mise à jour vers la version {version}.\nVos données sont gardées.")
            } else {
                format!("Brume {version}, pour vous uniquement.\nDossier : {}", folder.display())
            },
            if *is_update {
                &["Mettre à jour", "Annuler"]
            } else {
                &["Installer", "Annuler"]
            },
        ),
        #[cfg(windows)]
        Screen::Trial { is_open } => (
            "Essai de Brume",
            if *is_open {
                "Brume est ouvert, avec des pages d’exemple et sans Internet. Fermez sa fenêtre pour revenir ici."
            } else {
                "Préparation dans un dossier provisoire. Il sera effacé après l’essai."
            }
            .into(),
            &["Fermer"],
        ),
        #[cfg(windows)]
        Screen::TrialFailed(fault) => (
            "L’essai n’a pas marché",
            format!("Vous pouvez quand même installer Brume.\n\n{fault}"),
            &["Continuer"],
        ),
        #[cfg(windows)]
        Screen::FirstStyle(_) => (
            "Lequel ouvrir en premier ?",
            "Vous changerez quand vous voulez.".into(),
            &["Continuer", "Annuler"],
        ),
        Screen::InstallAgain { version } => (
            "Réinstaller Brume",
            format!("La version {version} est déjà installée. Vos données sont gardées."),
            &["Réinstaller", "Annuler"],
        ),
        Screen::Downgrade { from, to } => (
            "Revenir à une version plus ancienne ?",
            format!(
                "La version {from} est installée. La version {to}, plus ancienne, va la remplacer. \
                 Vos données sont gardées, mais l’ancienne version ne pourra peut-être pas les lire."
            ),
            &["Remplacer", "Annuler"],
        ),
        Screen::Installing(step) => (
            "Installation…",
            match step {
                Step::Files => "Étape 1 sur 4 : copie des fichiers.",
                Step::Replacement => "Étape 2 sur 4 : mise en place de Brume.",
                Step::Shortcuts => "Étape 3 sur 4 : création des raccourcis.",
                Step::Registration => system::REGISTRATION,
            }
            .into(),
            &["Fermer"],
        ),
        Screen::Installed { version } => (
            "Brume est installé",
            format!("Version {version}. Vous le trouverez dans {}.", system::MENU),
            &["Ouvrir Brume", "Fermer"],
        ),
        #[cfg(target_os = "linux")]
        Screen::NotReady { text, has_command } => (
            "Brume est installé, mais il lui manque quelque chose",
            (*text).to_owned(),
            if *has_command {
                &["Vérifier à nouveau", "Copier la commande", "Fermer"]
            } else {
                &["Vérifier à nouveau", "Fermer"]
            },
        ),
        Screen::StyleNotKept(fault) => (
            "Votre style n’a pas été gardé",
            format!("Brume est installé. Vous pourrez choisir son style dans les réglages.\n\n{fault}"),
            &["Continuer"],
        ),
        Screen::NotOpened(fault) => ("Brume ne s’est pas ouvert", fault.to_string(), &["Fermer"]),
        Screen::NotInstalled(fault) => (
            "Brume n’a pas été installé",
            format!("{}\n\nRien n’a été modifié.", fault),
            &["Fermer"],
        ),
        Screen::PartlyInstalled(fault) => (
            "Brume n’a pas été installé",
            format!(
                "{}\n\nLes anciens fichiers n’ont pas tous pu être remis en place. Relancez cette \
                 installation.",
                fault
            ),
            &["Fermer"],
        ),
        Screen::Damaged => (
            "Ce programme d’installation est abîmé",
            "Il est incomplet, ou il a été modifié. Rien n’a été installé. Téléchargez Brume à \
             nouveau."
                .into(),
            &["Fermer"],
        ),
        Screen::Uninstall { has_data } => (
            "Désinstaller Brume ?",
            if *has_data {
                "Que faire de vos données ?".into()
            } else {
                "Brume et ses raccourcis seront supprimés.".into()
            },
            &["Désinstaller", "Annuler"],
        ),
        Screen::Uninstalling => (
            "Désinstallation…",
            "Cela peut prendre quelques secondes.".into(),
            &["Fermer"],
        ),
        Screen::Uninstalled(report, folders) => (
            "Brume désinstallé",
            uninstalled(report, folders),
            &["Fermer"],
        ),
        Screen::NotUninstalled(fault) => (
            "Brume n’a pas été désinstallé",
            format!("{}\n\nRien n’a été modifié.", fault),
            &["Fermer"],
        ),
        Screen::PartlyUninstalled(fault) => (
            "Brume n’est pas entièrement désinstallé",
            format!(
                "{}\n\nVos données sont toujours là. Relancez la désinstallation.",
                fault
            ),
            &["Fermer"],
        ),
        Screen::LeftBehind(fault) => (
            "Il reste quelque chose",
            format!(
                "Brume est désinstallé, mais ceci n’a pas pu être supprimé. Vous pouvez le supprimer \
                 vous-même.\n\n{}",
                fault
            ),
            &["Fermer"],
        ),
        Screen::ProgramInUse => (
            "Fermez Brume pour continuer",
            "Brume est ouvert. Fermez sa fenêtre, puis choisissez « Réessayer ».".into(),
            &["Réessayer", "Annuler"],
        ),
        Screen::DataInUse => (
            "Vos données sont utilisées",
            "Brume ou un autre programme s’en sert, donc rien n’a été supprimé. Fermez ce programme, \
             puis choisissez « Réessayer »."
                .into(),
            &["Réessayer", "Annuler"],
        ),
        Screen::AlreadyAtWork => (
            "Brume est déjà en cours d’installation ou de désinstallation",
            "Attendez la fin, puis recommencez.".into(),
            &["Fermer"],
        ),
        Screen::NoUserFolder => (
            "Brume ne trouve pas votre dossier d’utilisateur",
            format!("{} ne dit pas où il est. Rien n’a été modifié.", system::NAME),
            &["Fermer"],
        ),
        Screen::WrongOption(option) => ("Option inconnue", (*option).into(), &["Fermer"]),
    };
    Words {
        title: title.into(),
        text,
        buttons,
    }
}

fn uninstalled(report: &Report, folders: &Folders) -> String {
    let others = report.has_other_files.then(|| {
        format!(
            "Ce dossier a été gardé, car il contient des fichiers qui ne viennent pas de \
             Brume :\n{}",
            folders.program.display()
        )
    });
    let data = match &report.data {
        Data::Missing => "Il ne reste rien.".into(),
        Data::Kept => format!(
            "Vos données ont été gardées dans ce dossier :\n{}",
            folders.data.display()
        ),
        Data::Deleted => "Vos données ont été supprimées.".into(),
        Data::LinkedTo(target) => format!(
            "Vos données étaient dans un autre dossier, qui n’a pas été supprimé :\n{}",
            target.display()
        ),
        Data::Left(fault) => format!(
            "Une partie de vos données n’a pas pu être supprimée. Vous pouvez supprimer ce dossier \
             vous-même :\n{fault}"
        ),
    };
    match (&report.data, others) {
        (_, None) => data,
        (Data::Missing, Some(others)) => others,
        (_, Some(others)) => format!("{data}\n\n{others}"),
    }
}
