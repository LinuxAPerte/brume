//! Brume in the list of browsers of Windows, for this account only. Windows then lets the person choose it: nothing here
//! chooses in their place.

use std::io;

use crate::{
    places::Places,
    platform::{
        command_line,
        registry::{Registry, Value, Values},
    },
};

const NAME: &str = "Brume";
/// How Brume opens a link or a page. The program looks for the same name.
const KIND: &str = "BrumeLink";
const CLIENT: &str = r"Software\Clients\StartMenuInternet\Brume";
/// The browsers of the account, each with a value of its own.
const LIST: &str = r"Software\RegisteredApplications";

fn keys(places: &Places) -> Vec<(String, Values)> {
    let text = |text: &str| Value::Text(text.into());
    let program = places.program_file().display().to_string();
    let icon = text(&format!("{program},0"));
    let command = command_line::command(&places.program_file(), &places.program_options());
    // Whatever another program gives after `--link` stays an address, even with quotes in it.
    let open = text(&format!("{command} --link \"%1\""));
    let kind = format!(r"Software\Classes\{KIND}");
    let capabilities = format!(r"{CLIENT}\Capabilities");
    let associations = |names: [&'static str; 2]| names.map(|name| (name, text(KIND))).into();
    vec![
        (
            kind.clone(),
            vec![("", text(NAME)), ("URL Protocol", text(""))],
        ),
        (format!(r"{kind}\DefaultIcon"), vec![("", icon.clone())]),
        (format!(r"{kind}\shell\open\command"), vec![("", open)]),
        (CLIENT.into(), vec![("", text(NAME))]),
        (format!(r"{CLIENT}\DefaultIcon"), vec![("", icon.clone())]),
        (
            format!(r"{CLIENT}\shell\open\command"),
            vec![("", text(&command))],
        ),
        (
            capabilities.clone(),
            vec![
                ("ApplicationName", text(NAME)),
                ("ApplicationDescription", text(NAME)),
                ("ApplicationIcon", icon),
            ],
        ),
        (
            format!(r"{capabilities}\StartMenu"),
            vec![("StartMenuInternet", text(NAME))],
        ),
        (
            format!(r"{capabilities}\UrlAssociations"),
            associations(["http", "https"]),
        ),
        (
            format!(r"{capabilities}\FileAssociations"),
            associations([".htm", ".html"]),
        ),
        // The last one: until then, Windows does not show Brume.
        (LIST.into(), vec![(NAME, text(&capabilities))]),
    ]
}

/// Brume works as well without it: a refusal of Windows does not stop an installation, and leaves nothing.
pub fn declare(places: &Places) {
    let mut keys = keys(places).into_iter();
    let result = keys.try_for_each(|(key, values)| places.registry.write(&key, &values));
    if result.is_err() {
        let _ = forget(&places.registry);
    }
}

pub fn forget(registry: &Registry) -> io::Result<()> {
    registry.delete_value(LIST, NAME)?;
    registry.delete(CLIENT)?;
    registry.delete(&format!(r"Software\Classes\{KIND}"))
}

#[cfg(test)]
pub fn is_declared(registry: &Registry) -> bool {
    !registry.read(LIST, &[NAME]).unwrap().is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_folder::TestFolder;

    #[test]
    fn windows_finds_how_brume_opens_a_link_and_nothing_is_left_after() {
        let folder = TestFolder::new();
        let places = Places::under(folder.path());
        let registry = &places.registry;
        let others = vec![("Other", Value::Text("one".into()))];
        registry.write(LIST, &others).unwrap();
        assert!(!is_declared(registry));
        declare(&places);
        assert!(is_declared(registry));

        let read = |key: &str, name| match registry.read(key, &[name]).unwrap().pop() {
            Some((_, Value::Text(text))) => text,
            _ => String::new(),
        };
        let capabilities = read(LIST, NAME);
        let kind = read(&format!(r"{capabilities}\UrlAssociations"), "https");
        let command = read(&format!(r"Software\Classes\{kind}\shell\open\command"), "");
        let program = places.program_file().display().to_string();
        assert!(command.starts_with(&format!("\"{program}\"")), "{command}");
        assert!(command.ends_with("--link \"%1\""), "{command}");

        forget(registry).unwrap();
        // Twice, as after an uninstallation that was stopped.
        forget(registry).unwrap();
        for (key, values) in keys(&places) {
            let names: Vec<_> = values.iter().map(|(name, _)| *name).collect();
            assert!(registry.read(&key, &names).unwrap().is_empty(), "{key}");
        }
        assert_eq!(registry.read(LIST, &["Other"]).unwrap(), others);
    }
}
