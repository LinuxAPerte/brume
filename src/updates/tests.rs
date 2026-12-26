//! The search and the download, with a false GitHub. What the engine does is tried in `tests/browser/updates.rs`.

use std::{collections::HashMap, env};

use base64::{Engine, engine::general_purpose::STANDARD};
use minisign::{KeyAlgorithm, KeyPair};

use super::*;

const SETUP: &[u8] = b"MZ the installer";
const FILES: &str = "https://github.com/LinuxAPerte/brume/releases/download/v9.1.0/";
const STORE: &str = "https://release-assets.githubusercontent.com/";

/// What the site does with a request.
#[derive(Clone)]
enum Answer {
    Text(Vec<u8>),
    Status(u16),
    Moved(String),
    /// The connection is lost after these bytes.
    Cut(Vec<u8>),
}

/// The version 9.1.0 on a false GitHub, and the browser that looks for it.
struct World {
    answers: HashMap<String, Answer>,
    asked: Vec<String>,
    updates: Updates,
    key: KeyPair,
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.updates.folder);
    }
}

fn manifest(version: &str) -> String {
    let sha256 = crate::platform::hash::sha256(SETUP).unwrap();
    json!({
        "version": version,
        "notes": { "fr": ["Un"], "en": ["One"] },
        "files": [{ "name": format!("brume-{version}-setup.exe"), "size": SETUP.len(), "sha256": sha256 }],
    })
    .to_string()
}

impl World {
    fn new(name: &str) -> Self {
        let folder = env::temp_dir().join(format!("brume-updates-{name}-{}", std::process::id()));
        let key = KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).unwrap();
        let mut updates = Updates::new(folder);
        updates.current = Version::new(9, 0, 0);
        updates.key = key.pk.to_box().unwrap().into_string().leak();
        let mut world = Self {
            answers: HashMap::new(),
            asked: Vec::new(),
            updates,
            key,
        };
        world.publish("9.1.0", &manifest("9.1.0"), "brume 9.1.0");
        world
    }

    /// Everything that a version holds, on the page of the version 9.1.0.
    fn publish(&mut self, listed: &str, manifest: &str, comment: &str) {
        let signature =
            minisign::sign(None, &self.key.sk, manifest.as_bytes(), Some(comment), None);
        let setup = format!("brume-{listed}-setup.exe");
        let files = [
            (MANIFEST, manifest.as_bytes().to_vec()),
            (SIGNATURE, signature.unwrap().into_string().into_bytes()),
            (&*setup, SETUP.to_vec()),
        ];
        let assets = files.each_ref().map(
            |(name, _)| json!({ "name": name, "browser_download_url": format!("{FILES}{name}") }),
        );
        let list = json!([{ "tag_name": format!("v{listed}"), "assets": assets }]);
        self.answer(&release::list(), Answer::Text(list.to_string().into()));
        for (name, content) in files {
            // GitHub keeps the files elsewhere.
            self.answer(
                &format!("{FILES}{name}"),
                Answer::Moved(format!("{STORE}{name}")),
            );
            self.answer(&format!("{STORE}{name}"), Answer::Text(content));
        }
    }

    fn answer(&mut self, address: &str, answer: Answer) {
        self.answers.insert(address.to_owned(), answer);
    }

    /// Plays the engine until nothing more is asked.
    fn play(&mut self, mut request: Option<Fetch>) {
        while let Some(Fetch { id, address, .. }) = request.take() {
            let answer = self.answers.get(&address).cloned();
            self.asked.push(address);
            let mut say = |news| self.updates.follow(Fetched { id, news });
            let mut send = |bytes: Vec<u8>, status| {
                for piece in bytes.chunks(7) {
                    assert!(say(News::Piece(STANDARD.encode(piece))).is_none());
                }
                say(News::Ended(status))
            };
            request = match answer.expect("an address of the false GitHub") {
                Answer::Text(bytes) => send(bytes, 200),
                Answer::Cut(bytes) => send(bytes, 0),
                Answer::Status(status) => send(Vec::new(), status),
                Answer::Moved(to) => say(News::Moved(to)),
            };
        }
    }

    fn search(&mut self) -> (Phase, Option<Trouble>) {
        let request = self.updates.search();
        self.play(request);
        (self.updates.phase, self.updates.trouble)
    }

    fn download(&mut self) -> (Phase, Option<Trouble>) {
        let request = self.updates.download();
        self.play(request);
        (self.updates.phase, self.updates.trouble)
    }

    fn setup(&self) -> PathBuf {
        self.updates.folder.join("brume-9.1.0-setup.exe")
    }
}

#[test]
fn a_version_is_found_then_downloaded_after_a_click() {
    let mut world = World::new("found");
    assert!(world.updates.is_due());
    assert_eq!(world.search(), (Phase::Found, None));
    assert!(!world.updates.is_due() && world.updates.has_news());
    assert!(world.asked.iter().all(|address| !address.contains("setup")));
    assert!(!world.updates.folder.exists());
    let state = world.updates.state();
    assert_eq!(
        (&state["version"], &state["notes"]["fr"][0]),
        (&json!("9.1.0"), &json!("Un"))
    );
    let page = "https://github.com/LinuxAPerte/brume/releases/tag/v9.1.0";
    assert_eq!(world.updates.page().as_deref(), Some(page));

    assert_eq!(world.download(), (Phase::Ready, None));
    assert_eq!(fs::read(world.setup()).unwrap(), SETUP);
    assert!(world.updates.folder.join(SIGNATURE).exists());
    // Nothing is asked again once it waits for the end of Brume.
    assert_eq!(world.updates.search(), None);
}

#[test]
fn the_next_search_comes_about_a_day_later() {
    let mut world = World::new("day");
    world.search();
    let wait = world.updates.next - clock::now();
    assert!((19 * HOUR..=28 * HOUR).contains(&wait), "{wait}");
}

#[test]
fn a_project_that_is_not_there_is_no_trouble() {
    let mut world = World::new("missing");
    world.answer(&release::list(), Answer::Status(404));
    assert_eq!(world.search(), (Phase::Idle, None));
    assert!(world.updates.checked.is_some() && !world.updates.has_news());
}

#[test]
fn without_internet_the_next_hour_tries_again() {
    let mut world = World::new("offline");
    world.answer(&release::list(), Answer::Status(0));
    assert_eq!(world.search(), (Phase::Idle, Some(Trouble::Offline)));
    assert!(world.updates.is_due() && world.updates.checked.is_none());
}

#[test]
fn an_answer_that_is_not_a_list_is_refused() {
    let mut world = World::new("strange");
    for answer in [
        Answer::Status(403),
        Answer::Status(500),
        Answer::Text(b"<html>".into()),
        Answer::Text(vec![0xff]),
        Answer::Moved(release::list()),
    ] {
        world.answer(&release::list(), answer);
        assert_eq!(world.search(), (Phase::Idle, Some(Trouble::Unexpected)));
    }
}

#[test]
fn a_false_signature_is_refused() {
    let mut world = World::new("signature");
    let text = manifest("9.1.0");
    // The same version, signed by somebody else.
    let other = KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).unwrap();
    let signed = minisign::sign(None, &other.sk, text.as_bytes(), Some("brume 9.1.0"), None);
    let signed = signed.unwrap().into_string().into_bytes();
    let real = world.answers[&format!("{STORE}{SIGNATURE}")].clone();
    let refused = (Phase::Idle, Some(Trouble::Signature));
    for answer in [Answer::Text(signed), Answer::Text(Vec::new())] {
        world.answer(&format!("{STORE}{SIGNATURE}"), answer);
        assert_eq!(world.search(), refused);
    }
    // The real signature, and another manifest.
    world.answer(&format!("{STORE}{SIGNATURE}"), real);
    let changed = text.replace("Un", "Deux").into_bytes();
    world.answer(&format!("{STORE}{MANIFEST}"), Answer::Text(changed));
    assert_eq!(world.search(), refused);
    // The version of the signature is not the one of the manifest.
    world.publish("9.1.0", &text, "brume 9.2.0");
    assert_eq!(world.search(), refused);
    assert!(!world.updates.has_news());
}

#[test]
fn the_signed_version_counts_and_not_the_one_of_the_list() {
    let mut world = World::new("older");
    for signed in ["8.9.0", "9.0.0", "9.0.0-beta"] {
        world.publish("9.1.0", &manifest(signed), &format!("brume {signed}"));
        assert_eq!(
            world.search(),
            (Phase::Idle, Some(Trouble::Older)),
            "{signed}"
        );
    }
    // Nothing is even read of a version that says to be older.
    world.asked.clear();
    world.publish("8.0.0", &manifest("9.1.0"), "brume 9.1.0");
    assert_eq!(world.search(), (Phase::Idle, None));
    assert_eq!(world.asked, [release::list()]);
}

#[test]
fn a_file_that_is_not_the_signed_one_is_refused() {
    let mut world = World::new("content");
    let place = format!("{STORE}brume-9.1.0-setup.exe");
    let mut changed = SETUP.to_vec();
    changed[3] ^= 1;
    let short = SETUP[..SETUP.len() - 1].to_vec();
    let long = [SETUP, b"!"].concat();
    for content in [changed, short, long, Vec::new()] {
        world.search();
        world.answer(&place, Answer::Text(content));
        assert_eq!(world.download(), (Phase::Found, Some(Trouble::Content)));
        assert!(!world.updates.folder.exists());
    }
    world.search();
    world.answer(&place, Answer::Cut(SETUP[..9].to_vec()));
    assert_eq!(world.download(), (Phase::Found, Some(Trouble::Offline)));
    assert!(!world.updates.folder.exists());
    // The next click works.
    world.answer(&place, Answer::Text(SETUP.to_vec()));
    assert_eq!(world.download(), (Phase::Ready, None));
}

#[test]
fn no_request_leaves_github() {
    let mut world = World::new("address");
    for address in [
        "https://127.0.0.1/x",
        "http://github.com/x",
        "https://evil.test/x",
    ] {
        let moved = Answer::Moved(address.into());
        let setup = format!("{FILES}brume-9.1.0-setup.exe");
        world.search();
        world.answer(&setup, moved.clone());
        assert_eq!(world.download(), (Phase::Found, Some(Trouble::Address)));
        world.updates.offer = None;
        let former = world.answers.insert(release::list(), moved).unwrap();
        assert_eq!(world.search(), (Phase::Idle, Some(Trouble::Address)));
        world.answer(&release::list(), former);
    }
    assert!(world.asked.iter().all(|address| is_from_github(address)));
}

#[test]
fn the_requests_come_back_with_the_hidden_page() {
    let mut world = World::new("held");
    let lost = world.updates.search().unwrap();
    world.updates.hold();
    let again = world.updates.resume();
    // The answer of the former page comes too late.
    let late = Fetched {
        id: lost.id,
        news: News::Ended(404),
    };
    assert_eq!(world.updates.follow(late), None);
    assert_eq!(world.updates.resume(), None);
    world.play(again);
    assert_eq!(world.updates.phase, Phase::Found);

    world.updates.download().unwrap();
    world.updates.hold();
    let again = world.updates.resume();
    world.play(again);
    assert_eq!(world.updates.phase, Phase::Ready);

    let mut world = World::new("lost");
    world.updates.search().unwrap();
    world.updates.hold();
    world.updates.give_up();
    assert_eq!(world.updates.trouble, Some(Trouble::Offline));
}

/// Everybody knows the key of the tests.
#[cfg(not(feature = "update-tests"))]
#[test]
fn the_real_program_refuses_the_key_of_the_tests() {
    let public = include_str!("../../tests/updates/test.pub");
    let secret = include_str!("../../tests/updates/test.key");
    let secret = minisign::SecretKeyBox::from_string(secret).unwrap();
    let secret = secret.into_unencrypted_secret_key().unwrap();
    let text = manifest("9.1.0");
    let signature = minisign::sign(None, &secret, text.as_bytes(), Some("brume 9.1.0"), None);
    let signature = signature.unwrap().into_string();
    assert!(manifest::read(&text, &signature, public).is_some());
    assert!(manifest::read(&text, &signature, KEY).is_none());
    minisign_verify::PublicKey::decode(KEY).expect("the real key can be read");
}
