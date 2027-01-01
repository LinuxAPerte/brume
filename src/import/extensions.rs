//! The extensions of Chrome, Edge and Brave, so that Brume can offer the same ones. Only their name and their store are
//! read: Brume takes each one from the store again.

use std::{fs, io::Read, path::Path};

use serde_json::Value;

use crate::storage::limits;

/// Each store by the address that its extensions ask for updates, with the start of its pages.
const STORES: [(&str, &str); 2] = [
    (
        "https://clients2.google.com/service/update2/crx",
        "https://chromewebstore.google.com/detail/",
    ),
    (
        "https://edge.microsoft.com/extensionwebstorebase/v1/crx",
        "https://microsoftedge.microsoft.com/addons/detail/",
    ),
];
/// Those that the browsers put there themselves.
const OF_THE_BROWSER: [&str; 3] = [
    "ghbmnnjooekpmoecnnnilnnbdlolhkhi",
    "nmmhkkegccagdldgiimedpiccmgmieda",
    "jmjflgjpcpepeafmmgdpfkogkghcpiha",
];
const MOST: usize = 60;
const LONGEST: u64 = 1 << 20;

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Extension {
    pub name: String,
    /// Its page in its store.
    pub link: String,
}

/// What cannot be read is left out.
pub fn read(profile: &Path) -> Vec<Extension> {
    let folders = fs::read_dir(profile.join("Extensions"));
    let folders = folders.into_iter().flatten().flatten();
    let mut found: Vec<_> = folders
        .filter_map(|folder| {
            let id = folder.file_name().into_string().ok()?;
            let is_id = id.len() == 32 && id.bytes().all(|byte| matches!(byte, b'a'..=b'p'));
            let is_wanted = is_id && !OF_THE_BROWSER.contains(&&*id);
            is_wanted.then(|| extension(&id, &folder.path()))?
        })
        .take(MOST)
        .collect();
    found.sort_by_key(|extension| extension.name.to_lowercase());
    found
}

fn extension(id: &str, folder: &Path) -> Option<Extension> {
    // Two versions are there during an update: any of them has the name.
    let version = fs::read_dir(folder).ok()?.flatten().next()?.path();
    let manifest = object(&version.join("manifest.json"))?;
    if manifest.get("theme").is_some() {
        return None;
    }
    let updates = manifest["update_url"].as_str()?;
    let (_, pages) = STORES.iter().find(|(address, _)| *address == updates)?;
    let name = name(&manifest, &version)?;
    Some(Extension {
        name: limits::name(name.trim()).into(),
        link: format!("{pages}{id}"),
    })
}

fn name(manifest: &Value, version: &Path) -> Option<String> {
    let name = manifest["name"].as_str()?;
    let Some(key) = name
        .strip_prefix("__MSG_")
        .and_then(|key| key.strip_suffix("__"))
    else {
        return Some(name.to_owned());
    };
    let language = manifest["default_locale"].as_str()?;
    // It is the name of a folder.
    let is_plain = |letter: char| letter.is_ascii_alphanumeric() || matches!(letter, '_' | '-');
    if !language.chars().all(is_plain) {
        return None;
    }
    let texts = object(
        &version
            .join("_locales")
            .join(language)
            .join("messages.json"),
    )?;
    let mut texts = texts.as_object()?.iter();
    let (_, text) = texts.find(|(known, _)| known.eq_ignore_ascii_case(key))?;
    Some(text["message"].as_str()?.to_owned())
}

fn object(file: &Path) -> Option<Value> {
    let mut text = Vec::new();
    let file = fs::File::open(file).ok()?;
    file.take(LONGEST).read_to_end(&mut text).ok()?;
    let text = text.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&text);
    serde_json::from_slice(text).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_extensions_of_a_store_are_offered() {
        let name = format!("brume-import-extensions-{}", std::process::id());
        let profile = std::env::temp_dir().join(name);
        let google = STORES[0].0;
        let write = |id: &str, name: &str, content: &str| {
            let folder = profile.join("Extensions").join(id).join("1.0_0");
            let file = folder.join(name);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, content).unwrap();
        };
        let id = |letter: &str| letter.repeat(32);
        let manifest = |name: &str, more: &str| format!(r#"{{"name":"{name}"{more}}}"#);
        let from = |store: &str| format!(r#","update_url":"{store}""#);
        write(&id("a"), "manifest.json", &manifest("Zebra", &from(google)));
        let named = format!(r#","default_locale":"en"{}"#, from(STORES[1].0));
        write(
            &id("b"),
            "manifest.json",
            &manifest("__MSG_appName__", &named),
        );
        write(
            &id("b"),
            "_locales/en/messages.json",
            r#"{"appname":{"message":"Ants"}}"#,
        );
        let outside = format!(r#","default_locale":"../../x"{}"#, from(google));
        write(&id("c"), "manifest.json", &manifest("__MSG_a__", &outside));
        write(&id("d"), "manifest.json", &manifest("From a folder", ""));
        write(
            &id("e"),
            "manifest.json",
            &manifest("Theme", &format!(r#","theme":{{}}{}"#, from(google))),
        );
        write(&id("f"), "manifest.json", "{");
        write(
            OF_THE_BROWSER[0],
            "manifest.json",
            &manifest("Docs", &from(google)),
        );
        write("Temp", "manifest.json", &manifest("Temp", &from(google)));
        let found = read(&profile);
        let found: Vec<_> = found.iter().map(|it| (&*it.name, &*it.link)).collect();
        let links = [
            format!("{}{}", STORES[1].1, id("b")),
            format!("{}{}", STORES[0].1, id("a")),
        ];
        assert_eq!(found, [("Ants", &*links[0]), ("Zebra", &*links[1])]);
        fs::remove_dir_all(profile).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn brume_knows_the_links_that_it_offers() {
        for (_, pages) in STORES {
            let link = crate::extensions::links::find(&format!("{pages}{}", "a".repeat(32)));
            assert_eq!(link.unwrap().id(), "a".repeat(32));
        }
    }
}
