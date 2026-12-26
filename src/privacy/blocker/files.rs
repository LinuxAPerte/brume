//! Writes the extension in the data folder, where the engine loads it.

use std::{fs, io, path::Path};

use super::{kept, lists};
use crate::privacy::filters::{self, Cosmetics, Stats};

#[cfg(windows)]
const FILES: &[(&str, &str)] = &[
    ("manifest.json", include_str!("extension/manifest.json")),
    ("control.html", include_str!("extension/control.html")),
    ("connections.js", include_str!("extension/connections.js")),
    ("frames.js", include_str!("extension/frames.js")),
    ("control.js", include_str!("extension/control.js")),
    ("content.js", include_str!("extension/content.js")),
    ("work.js", include_str!("extension/work.js")),
    ("look.js", include_str!("extension/look.js")),
    ("turbo.js", include_str!("extension/turbo.js")),
    ("seal.js", include_str!("extension/seal.js")),
    ("links.js", include_str!("extension/links.js")),
    ("releases.js", include_str!("extension/releases.js")),
    (
        "control-links.js",
        include_str!("extension/control-links.js"),
    ),
];

pub struct Prepared {
    pub cosmetics: Cosmetics,
    pub stats: Stats,
    pub updated: Option<u64>,
}

pub fn extension_folder(blocker: &Path) -> std::path::PathBuf {
    blocker.join("extension")
}

/// Always checks or writes everything: a damaged file would leave the user without protection.
pub fn prepare(blocker: &Path) -> io::Result<Prepared> {
    let (lists, updated) = lists::load(blocker);
    let folder = extension_folder(blocker);
    fs::create_dir_all(&folder)?;
    #[cfg(windows)]
    for (name, text) in FILES {
        fs::write(folder.join(name), text)?;
    }
    let rules_file = folder.join("rules.json");
    let source = kept::source_of(&lists);
    let former = source
        .as_ref()
        .and_then(|source| kept::read(blocker, &rules_file, source));
    if let Some((cosmetics, stats)) = former {
        return Ok(Prepared {
            cosmetics,
            stats,
            updated,
        });
    }
    kept::forget(blocker)?;
    #[cfg_attr(windows, allow(unused_mut))]
    let (mut compiled, cosmetics) = std::thread::scope(|scope| {
        let cosmetics = scope.spawn(|| Cosmetics::new(&lists));
        (filters::compile(&lists), cosmetics.join())
    });
    #[cfg(windows)]
    let rules = compiled.for_extension();
    #[cfg(target_os = "linux")]
    let rules = compiled.for_webkit();
    fs::write(rules_file, &rules)?;
    let cosmetics = cosmetics.map_err(|_| io::Error::other("the filter lists cannot be read"))?;
    if let Some(source) = source {
        // Without it, the next start only does all this again.
        let _ = kept::write(blocker, source, &rules, &cosmetics, compiled.stats);
    }
    Ok(Prepared {
        cosmetics,
        stats: compiled.stats,
        updated,
    })
}
