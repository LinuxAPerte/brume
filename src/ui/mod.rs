//! Files of the interface, embedded in the program.

mod cells;
mod icons;

use std::fs;

pub use icons::Icons;
use icons::{CLOSED, file_of};

use crate::{
    engine::content::{Content, ORIGIN},
    timeline,
};

/// Start page of the interface. `ui/demo.js` reads the end of the address.
pub fn address(is_demo: bool) -> String {
    format!("{ORIGIN}/index.html{}", if is_demo { "?demo" } else { "" })
}

/// The page, with its scripts and its style sheets: see `build/interface.rs`.
const PAGE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/interface.html"));

/// Lists the other files with their type. The path is the one used by the page.
macro_rules! files {
    ($($path:literal => $mime:literal),+ $(,)?) => {
        &[$(($path, $mime, include_bytes!(concat!("../../ui", $path)) as &[u8])),+]
    };
}

const FILES: &[(&str, &str, &[u8])] = files! {
    "/art/coast-day.png" => "image/png",
    "/art/trait-dark.svg" => "image/svg+xml",
    "/art/trait-light.svg" => "image/svg+xml",
    "/art/coast-night.png" => "image/png",
    "/art/gesture-block.png" => "image/png",
    "/art/gesture-forget.png" => "image/png",
    "/art/gesture-hold.png" => "image/png",
    "/art/gesture-isolate.png" => "image/png",
    "/art/logo.png" => "image/png",
    "/art/mist-day.webp" => "image/webp",
    "/art/mist-far.webp" => "image/webp",
    "/art/mist-near.webp" => "image/webp",
    "/art/mist-night.webp" => "image/webp",
    "/art/look/cells-dark.webp" => "image/webp",
    "/art/look/cells-light.webp" => "image/webp",
    "/art/look/cells-narrow-dark.webp" => "image/webp",
    "/art/look/cells-narrow-light.webp" => "image/webp",
    "/art/look/cells-top-dark.webp" => "image/webp",
    "/art/look/cells-top-light.webp" => "image/webp",
    "/art/look/simple-dark.webp" => "image/webp",
    "/art/look/simple-light.webp" => "image/webp",
    "/art/look/simple-narrow-dark.webp" => "image/webp",
    "/art/look/simple-narrow-light.webp" => "image/webp",
    "/art/look/simple-top-dark.webp" => "image/webp",
    "/art/look/simple-top-light.webp" => "image/webp",
    "/art/trait-asleep-still.png" => "image/png",
    "/art/trait-asleep.png" => "image/png",
    "/art/trait-cle-still.png" => "image/png",
    "/art/trait-cle.png" => "image/png",
    "/art/trait-danger-still.png" => "image/png",
    "/art/trait-danger.png" => "image/png",
    "/art/trait-downloading-still.png" => "image/png",
    "/art/trait-downloading.png" => "image/png",
    "/art/trait-error-still.png" => "image/png",
    "/art/trait-error.png" => "image/png",
    "/art/trait-idle-still.png" => "image/png",
    "/art/trait-idle.png" => "image/png",
    "/art/trait-loading-still.png" => "image/png",
    "/art/trait-loading.png" => "image/png",
    "/art/trait-nothing-still.png" => "image/png",
    "/art/trait-nothing.png" => "image/png",
    "/art/trait-plateau-still.png" => "image/png",
    "/art/trait-plateau.png" => "image/png",
    "/art/trait-searching-still.png" => "image/png",
    "/art/trait-searching.png" => "image/png",
    "/art/trait-signet-still.png" => "image/png",
    "/art/trait-signet.png" => "image/png",
    "/art/trait-waiting-still.png" => "image/png",
    "/art/trait-waiting.png" => "image/png",
    "/fonts/atkinson-hyperlegible-next.woff2" => "font/woff2",
    "/fonts/departure-mono.woff2" => "font/woff2",
};

/// The type of a file that can be shown behind the new tab.
pub fn image_type(image: &[u8]) -> Option<&'static str> {
    match image {
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [0xff, 0xd8, 0xff, ..] => Some("image/jpeg"),
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => Some("image/webp"),
        _ => None,
    }
}

/// Finds a file of the interface or an icon. With `?cells=<number>`, the icon is drawn in this number of cells on a side.
pub fn content(address: &str, icons: &Icons) -> Option<Content> {
    let (path, query) = address.split_once('?').unwrap_or((address, ""));
    timeline::mark_name("the interface asks for", path);
    let cells = query
        .split('&')
        .find_map(|part| part.strip_prefix("cells="));
    let icon = |name: &str, file: &dyn Fn() -> Option<Vec<u8>>| {
        let body = match cells {
            Some(side) => {
                let side = side
                    .parse()
                    .ok()
                    .filter(|side| cells::SIDES.contains(side))?;
                icons.cells.get(name, side, file)?
            }
            None => file()?,
        };
        Some(Content {
            mime: "image/png",
            body,
        })
    };
    let of_closed = || path.strip_prefix("/icons/bookmarks/")?.strip_prefix(CLOSED);
    if let Some(rest) = path.strip_prefix("/icons/tabs/").or_else(of_closed) {
        let tab = rest.split('/').next()?.parse().ok()?;
        return icon(&format!("tabs/{tab}"), &|| icons.of_tab(tab));
    }
    if let Some(rest) = path.strip_prefix("/pictures/") {
        let tab = rest.split('/').next()?.parse().ok()?;
        return Some(Content {
            mime: "image/jpeg",
            body: icons.pictures.borrow().get(&tab)?.clone(),
        });
    }
    if let Some(rest) = path.strip_prefix("/articles/") {
        return Some(Content {
            mime: "image/jpeg",
            body: icons.article_picture(rest)?,
        });
    }
    if path.starts_with("/captures/") {
        return Some(Content {
            mime: "image/png",
            body: icons.capture()?,
        });
    }
    if let Some(name) = path.strip_prefix("/extensions/") {
        return Some(Content {
            mime: "image/png",
            body: icons.extension(name)?,
        });
    }
    if path.starts_with("/new-tab/") {
        let body = fs::read(icons.backdrop()).ok()?;
        return Some(Content {
            mime: image_type(&body)?,
            body,
        });
    }
    if let Some(name) = path.strip_prefix("/icons/bookmarks/").map(file_of) {
        let is_plain = name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.');
        return if is_plain {
            icon(&format!("bookmarks/{name}"), &|| {
                fs::read(icons.folder.join(name)).ok()
            })
        } else {
            None
        };
    }
    if path == "/index.html" {
        return Some(Content {
            mime: "text/html; charset=utf-8",
            body: PAGE.to_vec(),
        });
    }
    let (mime, body) = file(path)?;
    Some(Content {
        mime,
        body: body.to_vec(),
    })
}

/// Another file of the interface, with its type.
pub fn file(path: &str) -> Option<(&'static str, &'static [u8])> {
    let (_, mime, body) = FILES.iter().find(|(known, ..)| *known == path)?;
    Some((mime, body))
}

#[cfg(test)]
#[path = "../../build/interface.rs"]
mod assembly;
#[cfg(test)]
mod page;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serves_embedded_files_only() {
        let icons = Icons::new(std::env::temp_dir().join("brume-no-icons"));
        assert_eq!(
            content("/index.html", &icons).unwrap().mime,
            "text/html; charset=utf-8"
        );
        for path in [
            "/",
            "/../Cargo.toml",
            "/icons/bookmarks/../x",
            "/icons/tabs/x/1",
            "/nothing",
            // They are in the page.
            "/main.js",
            "/css/theme.css",
        ] {
            assert!(content(path, &icons).is_none(), "{path}");
        }
    }

    #[test]
    fn every_file_is_embedded() {
        fn visit(folder: &std::path::Path, root: &std::path::Path, found: &mut Vec<String>) {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    visit(&path, root, found);
                } else {
                    let name = path.strip_prefix(root).unwrap().to_string_lossy();
                    found.push(format!("/{}", name.replace('\\', "/")));
                }
            }
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
        let mut found = Vec::new();
        visit(&root, &root, &mut found);
        let interface = assembly::assemble(&root).unwrap();
        for name in found {
            let is_in_the_page = interface.files.iter().any(|path| name[1..] == *path);
            let is_served = FILES.iter().any(|(path, ..)| *path == name);
            assert!(
                name == "/index.html" || is_in_the_page != is_served,
                "{name}"
            );
        }
    }

    #[test]
    fn languages_have_the_same_texts() {
        let keys = |path: &str| -> Vec<String> {
            let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
            let text = fs::read_to_string(root.join("ui/texts").join(path)).unwrap();
            text.lines()
                .filter_map(|line| line.trim().strip_prefix('"')?.split_once("\":"))
                .map(|(key, _)| key.to_owned())
                .collect()
        };
        let main = keys("en.js");
        assert!(main.len() > 100);
        assert_eq!(main, keys("fr.js"));
        let data = keys("en-data.js");
        assert_eq!(data, keys("fr-data.js"));
        // The second file would hide a text of the first one.
        assert!(!data.is_empty() && data.iter().all(|key| !main.contains(key)));
    }
}
