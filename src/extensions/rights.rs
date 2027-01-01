//! What an extension is and what it will be able to do, for the card that asks the user, and why Brume refuses some.

mod permissions;
mod sites;
#[cfg(test)]
mod tests;

use std::{collections::BTreeMap, io::Cursor};

use base64::{Engine, prelude::BASE64_STANDARD};
use serde_json::{Map, Value};

pub use self::permissions::{ACTIVE_TAB, is_harmless, is_taken_out};
use self::{permissions::Meaning, sites::Sites};
use super::{
    adapt::PRESS,
    numbers,
    package::{Origin, Package, inside},
    texts::{Texts, clean},
};

/// The icons tried have at most 1,024 pixels on a side.
const LARGEST_ICON: u32 = 1_024;
const LONGEST_ICON: usize = 2_000_000;

/// Extensions that load and then do nothing at all. Tampermonkey and Violentmonkey run scripts with `chrome.userScripts`,
/// which the engine does not give.
const DO_NOTHING: &[&str] = &[
    "dhdgffkkebhmkfjojejmpbldmpobfkfo",
    "jinjaccalgkegednnccohejagnlnfdag",
];

/// Parts of a manifest that only ChromeOS knows. `app` is for the old applications of Chrome, which only stay there.
const CHROME_OS: &[&str] = &[
    "app",
    "chromeos_system_extension",
    "file_browser_handlers",
    "file_system_provider_capabilities",
    "input_components",
];

/// Simple rights, from the strongest to the weakest.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "kebab-case")]
pub enum Right {
    /// Reads and changes all the pages, and what is typed there.
    AllPages,
    /// Reads and changes the cookies of the sites that it reads: they are the sessions of the user.
    Cookies,
    /// Sees what these sites ask for and what is sent to them.
    Requests,
    /// Knows the pages visited since Brume was opened.
    History,
    /// Sees the address and the title of every tab.
    Tabs,
    ReadClipboard,
    Location,
    /// Reads and changes the pages of [`Rights::sites`].
    SomePages,
    /// Stops what pages ask for, or sends it elsewhere.
    Blocking,
    WriteClipboard,
    Notifications,
}

/// What an extension will not be able to do in Brume, although it works.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "kebab-case")]
pub enum Limit {
    /// The scripts that the user adds to it do not run.
    UserScripts,
    /// In Chrome it would only have the page where the user clicks.
    EveryPage,
    /// It does not reach a program that has to be installed on the computer.
    Programs,
    /// Its files go through the checks of Brume, and it does not see the other ones.
    Downloads,
    /// It does not film the screen nor a tab.
    Recording,
    /// It does not change the settings of Brume nor erase its data.
    Control,
    /// Something that Brume does not know.
    Unknown,
}

/// Why Brume does not add an extension whose file is good.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Refusal {
    /// The manifest has no name, no version, or is not one.
    Manifest,
    /// Manifest 2 or older.
    TooOld,
    Theme,
    ChromeOs,
    /// Its background code is for Firefox.
    OtherBrowser,
    /// It would load and do nothing.
    DoesNothing,
    /// It asks for this, which acts on Brume or on its protections.
    Permission(String),
}

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rights {
    /// The strongest first.
    pub list: Vec<Right>,
    /// With [`Right::SomePages`]: `www.a.example`, `*.a.example` with its subdomains, or `file://` for local files.
    pub sites: Vec<String>,
}

/// Also kept with the extension once it is added.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Details {
    pub source: Origin,
    pub name: String,
    /// Empty when the extension does not say it, like the description. Nobody checked these texts.
    pub author: String,
    pub description: String,
    pub version: String,
    pub rights: Rights,
    pub limits: Vec<Limit>,
    /// The largest one, a PNG in base64.
    pub icon: Option<String>,
    /// The page of its small window, like `popup.html?from=button`.
    pub popup: Option<String>,
    pub options: Option<String>,
}

type Object = Map<String, Value>;

/// `language` is the one of Brume, like `fr`.
pub fn read(package: &Package, language: &str) -> Result<Details, Refusal> {
    let manifest = package.manifest();
    check_kind(package.id(), manifest)?;
    let (rights, limits) = rights(manifest)?;
    let texts = Texts::new(package.archive(), manifest, language);
    let version = manifest.get("version").and_then(Value::as_str);
    let version = version.filter(|version| numbers(version).is_some());
    let page = |parent: &str, name: &str| page(package, manifest.get(parent)?.get(name)?);
    let old_options = || self::page(package, manifest.get("options_page")?);
    let button = || manifest.contains_key("action").then(|| PRESS.to_owned());
    let details = Details {
        source: package.origin().clone(),
        name: texts.name(),
        author: texts.author(),
        description: texts.description(),
        version: version.ok_or(Refusal::Manifest)?.to_owned(),
        rights,
        limits,
        icon: icon(package),
        popup: page("action", "default_popup").or_else(button),
        options: page("options_ui", "page").or_else(old_options),
    };
    match details.name.is_empty() {
        true => Err(Refusal::Manifest),
        false => Ok(details),
    }
}

fn check_kind(id: &str, manifest: &Object) -> Result<(), Refusal> {
    if manifest.contains_key("theme") {
        return Err(Refusal::Theme);
    }
    if CHROME_OS.iter().any(|part| manifest.contains_key(*part)) {
        return Err(Refusal::ChromeOs);
    }
    match manifest.get("manifest_version").and_then(Value::as_u64) {
        Some(3) => {}
        // The first manifests had no number.
        None | Some(1 | 2) => return Err(Refusal::TooOld),
        Some(_) => return Err(Refusal::Manifest),
    }
    if DO_NOTHING.contains(&id) {
        return Err(Refusal::DoesNothing);
    }
    match manifest.get("background") {
        Some(background) if background.get("service_worker").is_none() => {
            Err(Refusal::OtherBrowser)
        }
        _ => Ok(()),
    }
}

fn rights(manifest: &Object) -> Result<(Rights, Vec<Limit>), Refusal> {
    // This part of the manifest reads every window, without being a permission.
    if manifest.contains_key("automation") {
        return Err(Refusal::Permission("automation".into()));
    }
    let (mut list, mut limits) = (Vec::new(), Vec::new());
    let mut patterns = texts(manifest.get("host_permissions"))?;
    for script in values(manifest.get("content_scripts"))? {
        patterns.extend(texts(script.get("matches"))?);
    }
    for permission in texts(manifest.get("permissions"))? {
        if permission == "<all_urls>" || permission.contains("://") {
            patterns.push(permission);
            continue;
        }
        let name = || clean(permission, 80);
        match permissions::meaning(permission) {
            Some(Meaning::Gives(right)) => list.push(right),
            Some(Meaning::Nothing) => {}
            Some(Meaning::Limited(limit) | Meaning::TakenOut(limit)) => limits.push(limit),
            Some(Meaning::Refused) => return Err(Refusal::Permission(name())),
            Some(Meaning::ChromeOs) => return Err(Refusal::ChromeOs),
            None => limits.push(Limit::Unknown),
        }
    }
    let mut sites = sites::read(patterns.into_iter());
    if matches!(sites, Sites::All) {
        limits.retain(|limit| *limit != Limit::EveryPage);
    } else if limits.contains(&Limit::EveryPage) {
        sites = Sites::All;
    }
    let sites = match sites {
        Sites::All => {
            list.push(Right::AllPages);
            Vec::new()
        }
        Sites::These(sites) => sites,
    };
    if !sites.is_empty() {
        list.push(Right::SomePages);
    }
    list.sort_unstable();
    list.dedup();
    limits.sort_unstable();
    limits.dedup();
    Ok((Rights { list, sites }, limits))
}

pub fn reads_every_page(manifest: &Map<String, Value>) -> bool {
    let sites = manifest.get("host_permissions").and_then(Value::as_array);
    let sites = sites.into_iter().flatten().filter_map(Value::as_str);
    matches!(sites::read(sites), Sites::All)
}

fn values(list: Option<&Value>) -> Result<&[Value], Refusal> {
    match list {
        None => Ok(&[]),
        Some(Value::Array(list)) => Ok(list),
        Some(_) => Err(Refusal::Manifest),
    }
}

fn texts(list: Option<&Value>) -> Result<Vec<&str>, Refusal> {
    let texts = values(list)?.iter().map(Value::as_str);
    texts.collect::<Option<_>>().ok_or(Refusal::Manifest)
}

impl Rights {
    /// Tells whether an extension with these rights can do something that its older version could not. The user has to
    /// accept it first.
    pub fn exceed(&self, older: &Self) -> bool {
        let had_all = older.list.contains(&Right::AllPages);
        let had =
            |right: &Right| older.list.contains(right) || *right == Right::SomePages && had_all;
        let read =
            |site: &String| had_all || older.sites.iter().any(|old| sites::covers(old, site));
        !self.list.iter().all(had) || !self.sites.iter().all(read)
    }
}

/// A page of the extension, if its file is there.
fn page(package: &Package, path: &Value) -> Option<String> {
    let path = inside(path.as_str()?);
    let file = path.split(['?', '#']).next()?;
    package
        .files()
        .any(|name| name == file)
        .then(|| path.to_owned())
}

/// The largest icon that is a real PNG.
fn icon(package: &Package) -> Option<String> {
    let manifest = package.manifest();
    let button = manifest
        .get("action")
        .and_then(|action| action.get("default_icon"));
    let icons = [manifest.get("icons"), button].into_iter().flatten();
    let icons = icons.filter_map(Value::as_object).flatten();
    let by_size: BTreeMap<u32, &str> = icons
        .filter_map(|(size, path)| Some((size.parse().ok()?, path.as_str()?)))
        .collect();
    by_size.values().rev().find_map(|path| {
        let icon = package.archive().read(inside(path), LONGEST_ICON)?;
        let mut decoder = png::Decoder::new(Cursor::new(&icon));
        let header = decoder.read_header_info().ok()?;
        let is_small = header.width.max(header.height) <= LARGEST_ICON;
        is_small.then(|| BASE64_STANDARD.encode(icon))
    })
}
