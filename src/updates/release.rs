//! The versions that GitHub lists. Nothing here is believed before the signature is: the list only says where to look.

use semver::Version;
use serde::Deserialize;
use url::Url;

use super::manifest::{MANIFEST, SIGNATURE};

/// The site of the project, as written in `Cargo.toml`.
const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");

/// GitHub keeps the files of the versions on the last two.
const HOSTS: [&str; 4] = [
    "github.com",
    "api.github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];

#[derive(Debug, Clone, Deserialize)]
pub struct Release {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Debug, Clone, Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
}

impl Release {
    fn version(&self) -> Option<Version> {
        Version::parse(self.tag_name.strip_prefix('v')?).ok()
    }

    pub fn address_of(&self, name: &str) -> Option<&str> {
        let asset = self.assets.iter().find(|asset| asset.name == name)?;
        Some(&asset.browser_download_url)
    }
}

/// The whole list: a trial version is not in `releases/latest`.
pub fn list() -> String {
    let project = REPOSITORY.trim_start_matches("https://github.com/");
    format!("https://api.github.com/repos/{project}/releases")
}

/// The page that says what changes.
pub fn page(version: &Version) -> String {
    format!("{REPOSITORY}/releases/tag/v{version}")
}

/// Whether a request may leave for this address.
pub fn is_from_github(address: &str) -> bool {
    Url::parse(address).is_ok_and(|url| {
        url.scheme() == "https"
            && url.port().is_none()
            && url.username().is_empty()
            && url.password().is_none()
            && url.host_str().is_some_and(|host| HOSTS.contains(&host))
    })
}

/// The newest version of the list that says to be newer than this one and is signed.
pub fn newest(list: &str, current: &Version) -> serde_json::Result<Option<Release>> {
    let list: Vec<Release> = serde_json::from_str(list)?;
    let is_signed = |release: &Release| {
        let has = |name| release.address_of(name).is_some();
        has(MANIFEST) && has(SIGNATURE)
    };
    Ok(list
        .into_iter()
        .filter(|release| !release.draft && is_signed(release))
        .filter_map(|release| Some((release.version()?, release)))
        .filter(|(version, _)| version > current)
        .max_by(|(one, _), (other, _)| one.cmp(other))
        .map(|(_, release)| release))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn release(tag: &str, files: &[&str]) -> serde_json::Value {
        let assets = files.iter().map(|name| {
            json!({ "name": name, "browser_download_url": format!("https://github.com/{tag}/{name}") })
        });
        json!({ "tag_name": tag, "prerelease": true, "assets": assets.collect::<Vec<_>>() })
    }

    #[test]
    fn the_newest_signed_version_is_chosen() {
        let signed = [MANIFEST, SIGNATURE];
        let mut draft = release("v3.0.0", &signed);
        draft["draft"] = true.into();
        let list = json!([
            release("v0.9.0", &signed),
            release("v0.10.0-beta", &signed),
            release("v0.10.0", &signed),
            release("v2.0.0", &[MANIFEST]),
            release("nightly", &signed),
            draft,
        ])
        .to_string();
        let newest = |current: &str| {
            let found = newest(&list, &current.parse().unwrap()).unwrap();
            found.map(|release| release.tag_name)
        };
        assert_eq!(newest("0.9.0").as_deref(), Some("v0.10.0"));
        assert_eq!(newest("0.10.0-beta").as_deref(), Some("v0.10.0"));
        assert_eq!(newest("0.10.0"), None);
        assert_eq!(newest("0.11.0"), None);
        assert!(super::newest(r#"{"message":"Moved"}"#, &Version::new(0, 1, 0)).is_err());
    }

    #[test]
    fn requests_only_leave_for_github() {
        assert!(is_from_github(&list()), "{}", list());
        for address in [
            "https://github.com/a/b/releases/download/v1/update.json",
            "https://release-assets.githubusercontent.com/x?sig=a%2Fb",
            "https://objects.githubusercontent.com/x",
        ] {
            assert!(is_from_github(address), "{address}");
        }
        for address in [
            "http://github.com/a",
            "https://github.com.evil.test/a",
            "https://evil.test/github.com",
            "https://gist.github.com/a",
            "https://raw.githubusercontent.com/a",
            "https://github.com:8443/a",
            "https://github.com@evil.test/a",
            "https://user@github.com/a",
            "https://127.0.0.1/a",
            "http://localhost/a",
            "file:///C:/a",
            "github.com/a",
            "",
        ] {
            assert!(!is_from_github(address), "{address}");
        }
    }
}
