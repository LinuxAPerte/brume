//! Writes the extension in the data folder, where the engine loads it.

use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::Path,
};

use super::{kept, lists};
use crate::privacy::{
    filters::{self, Cosmetics, Stats},
    phishing::{self, Phishing},
};

#[cfg(windows)]
const FILES: &[(&str, &str)] = &[
    ("manifest.json", include_str!("extension/manifest.json")),
    ("control.html", include_str!("extension/control.html")),
    ("connections.js", include_str!("extension/connections.js")),
    ("frames.js", include_str!("extension/frames.js")),
    ("has-article.js", include_str!("extension/has-article.js")),
    ("reader.js", include_str!("extension/reader.js")),
    ("readability.js", include_str!("extension/readability.js")),
    ("article.js", include_str!("extension/article.js")),
    ("control.js", include_str!("extension/control.js")),
    ("content.js", include_str!("extension/content.js")),
    ("work.js", include_str!("extension/work.js")),
    ("look.js", include_str!("extension/look.js")),
    ("turbo.js", include_str!("extension/turbo.js")),
    ("refusal.js", include_str!("extension/refusal.js")),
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
    /// The rules are not those of the last time.
    pub is_new: bool,
    pub phishing: Phishing,
}

pub fn extension_folder(blocker: &Path) -> std::path::PathBuf {
    blocker.join("extension")
}

/// Hosts that only exist for ads and tracking. Slow: meant for a worker thread.
pub fn tracker_hosts(blocker: &Path) -> HashSet<String> {
    lists::tracker_hosts(&lists::read(&lists::files(blocker)))
}

/// Stores new lists, then does the same as `prepare`.
pub fn install_lists(
    blocker: &Path,
    mut received: HashMap<String, String>,
) -> io::Result<Prepared> {
    if let Some(text) = received.remove(lists::PHISHING.name) {
        phishing::store(blocker, &text)?;
    }
    lists::store(blocker, received)?;
    prepare(blocker)
}

/// Does the same as `prepare`, without the list of the banners.
pub fn remove_banners(blocker: &Path) -> io::Result<Prepared> {
    lists::remove(blocker, &lists::BANNERS)?;
    prepare(blocker)
}

/// Reading is nearly always enough. An antivirus looks again at a file that was written, even with the same bytes.
#[cfg(windows)]
fn write_if_other(file: &Path, content: &[u8]) -> io::Result<()> {
    if fs::read(file).is_ok_and(|known| known == content) {
        return Ok(());
    }
    fs::write(file, content)
}

/// Writes the extension from the stored lists. Slow: meant for a worker thread. Always checks or writes everything: a damaged
/// file would leave the user without protection.
pub fn prepare(blocker: &Path) -> io::Result<Prepared> {
    let files = lists::files(blocker);
    let updated = lists::updated(&files);
    let phishing = Phishing::load(blocker);
    let folder = extension_folder(blocker);
    fs::create_dir_all(&folder)?;
    #[cfg(windows)]
    for (name, text) in FILES {
        write_if_other(&folder.join(name), text.as_bytes())?;
    }
    let rules_file = folder.join("rules.json");
    let source = kept::source_of(&files);
    let former = source
        .as_ref()
        .and_then(|source| kept::read(blocker, &rules_file, source));
    if let Some((cosmetics, stats)) = former {
        return Ok(Prepared {
            cosmetics,
            stats,
            updated,
            is_new: false,
            phishing,
        });
    }
    kept::forget(blocker)?;
    let lists = lists::read(&files);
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
        is_new: true,
        phishing,
    })
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn a_script_that_was_changed_is_written_again() {
        let blocker = std::env::temp_dir().join(format!("brume-files-{}", std::process::id()));
        let _ = fs::remove_dir_all(&blocker);
        prepare(&blocker).unwrap();
        for (name, text) in FILES {
            let file = extension_folder(&blocker).join(name);
            let longer = format!("{text} ");
            for bad in ["", &text[1..], &longer] {
                fs::write(&file, bad).unwrap();
                prepare(&blocker).unwrap();
                assert!(fs::read(&file).unwrap() == text.as_bytes(), "{name}");
            }
            fs::remove_file(&file).unwrap();
        }
        prepare(&blocker).unwrap();
        let is_there = |(name, _): &(&str, _)| extension_folder(&blocker).join(name).exists();
        assert!(FILES.iter().all(is_there));
        fs::remove_dir_all(blocker).unwrap();
    }
}
