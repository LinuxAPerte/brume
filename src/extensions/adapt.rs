//! What an extension needs to work in Brume, besides what [`super::package`] corrects in every file.

#[cfg(test)]
mod tests;

use std::{fs, io, path::Path};

use percent_encoding::utf8_percent_encode;
use serde_json::{Map, Value, json};

use super::{
    links::PLAIN,
    package::{Package, Refusal, inside},
    rights,
};

/// What the engine only gives with an interface of its own, then what Brume keeps for itself.
const TEXT: &str = concat!(
    include_str!("shim/tabs.js"),
    include_str!("shim/stand-ins.js")
);
/// The page that presses the button of an extension without a small window, and the one that saves a file for its background
/// code. It has nothing but the shim.
pub const PRESS: &str = "brume-page.html";
/// Its name is also in the two texts below.
const SHIM: &str = "brume-shim.js";
const TAG: &[u8] = b"<script src=\"/brume-shim.js\"></script>";
const START: &str = "brume-start.js";
/// Tells `shim/tabs.js` whether the user has just added the extension.
const FIRST: &str = "brume-first.js";

/// Puts the shim before the scripts of every page, and before the background code. Once is enough.
pub fn adapt(package: &mut Package) -> Result<(), Refusal> {
    let is_page = |name: &&str| {
        name.rsplit_once('.').is_some_and(|(_, end)| {
            let end = end.to_ascii_lowercase();
            ["html", "htm", "xhtml"].contains(&end.as_str())
        })
    };
    let pages: Vec<String> = package.files().filter(is_page).map(str::to_owned).collect();
    for name in pages {
        let page = package.text(&name).ok_or(Refusal::TooBig)?;
        // The pages without a script stay as they are: some are pieces of other pages.
        if has(&page, b"<script") {
            let (before, after) = page.split_at(start_of_content(&page));
            package.put(&name, [before, TAG, after].concat())?;
        }
    }
    package.put(SHIM, TEXT.into())?;
    package.put(PRESS, [b"<!doctype html>\n", TAG].concat())?;
    correct_rights(package.manifest_mut());
    package.put(FIRST, b"globalThis.brumeIsNew = true;\n".to_vec())?;
    start_with_shim(package)
}

/// For an extension that is already in this folder, before the engine loads it again. `former` is the version that this one
/// has just replaced. An older Brume can have written the other file.
pub fn no_longer_new(folder: &Path, former: Option<&str>) -> io::Result<()> {
    let text = match former {
        Some(version) => format!("globalThis.brumeFormer = {};\n", Value::from(version)),
        None => String::new(),
    };
    fs::write(folder.join(FIRST), text)?;
    fs::write(folder.join(SHIM), TEXT)
}

/// The engine only hears of what it may give. The card of the extension told the user the rest: see [`rights::read`].
fn correct_rights(manifest: &mut Map<String, Value>) {
    let mut is_pressed = false;
    let list = manifest.get_mut("permissions");
    if let Some(list) = list.and_then(Value::as_array_mut) {
        is_pressed = list.contains(&rights::ACTIVE_TAB.into());
        list.retain(|permission| !permission.as_str().is_some_and(rights::is_taken_out));
    }
    let add = |manifest: &mut Map<String, Value>, key: &str, value: &str| {
        let list = manifest.entry(key).or_insert(json!([]));
        if let Some(list) = list.as_array_mut().filter(|it| !it.contains(&value.into())) {
            list.push(value.into());
        }
    };
    if is_pressed {
        add(manifest, "host_permissions", "<all_urls>");
    }
    // Chrome gives the address and the title of the tabs to the one that reads every page. The engine hides them.
    if rights::reads_every_page(manifest) {
        add(manifest, "permissions", "tabs");
    }
}

/// A new file starts the background code, beside the old one: the addresses that this code uses start from there.
fn start_with_shim(package: &mut Package) -> Result<(), Refusal> {
    let background = package.manifest().get("background");
    let worker = background.and_then(|it| it.get("service_worker"));
    let Some(worker) = worker.and_then(Value::as_str).map(inside) else {
        return Ok(());
    };
    let is_module = background.and_then(|it| it.get("type")) == Some(&"module".into());
    let (folder, name) = worker.rsplit_once('/').unwrap_or(("", worker));
    let name = utf8_percent_encode(name, PLAIN);
    let text = match is_module {
        true => format!("import \"/{FIRST}\";\nimport \"/{SHIM}\";\nimport \"./{name}\";\n"),
        false => format!("importScripts(\"/{FIRST}\", \"/{SHIM}\", \"{name}\");\n"),
    };
    let start = format!("{folder}/{START}");
    let start = inside(&start);
    package.put(start, text.into())?;
    package.manifest_mut()["background"]["service_worker"] = start.into();
    Ok(())
}

/// Where the head of a page starts, or what is in the place of its head.
fn start_of_content(page: &[u8]) -> usize {
    let mut at = if page.starts_with(b"\xef\xbb\xbf") {
        3
    } else {
        0
    };
    loop {
        let left = &page[at..];
        let end = if left.first().is_some_and(u8::is_ascii_whitespace) {
            Some(1)
        } else if left.starts_with(b"<!--") {
            find(left, b"-->").map(|end| end + 3)
        } else if left.starts_with(b"<!") || left.starts_with(b"<?") {
            find(left, b">").map(|end| end + 1)
        } else if is_tag(left, b"<html") || is_tag(left, b"<head") {
            end_of_tag(left)
        } else {
            None
        };
        match end {
            Some(end) => at += end,
            None => return at,
        }
    }
}

fn is_tag(text: &[u8], tag: &[u8]) -> bool {
    text.split_at_checked(tag.len())
        .is_some_and(|(start, rest)| {
            let is_over = |it: &u8| it.is_ascii_whitespace() || *it == b'>';
            start.eq_ignore_ascii_case(tag) && rest.first().is_some_and(is_over)
        })
}

/// A value between quotes can have a `>`.
fn end_of_tag(text: &[u8]) -> Option<usize> {
    let mut quote = None;
    for (at, byte) in text.iter().enumerate() {
        match (quote, byte) {
            (None, b'>') => return Some(at + 1),
            (None, b'"' | b'\'') => quote = Some(byte),
            (Some(open), byte) if open == byte => quote = None,
            _ => {}
        }
    }
    None
}

fn find(text: &[u8], wanted: &[u8]) -> Option<usize> {
    text.windows(wanted.len()).position(|it| it == wanted)
}

fn has(text: &[u8], wanted: &[u8]) -> bool {
    text.windows(wanted.len())
        .any(|it| it.eq_ignore_ascii_case(wanted))
}
