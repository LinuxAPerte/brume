use super::*;

struct Folder(std::path::PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let folder = env::temp_dir().join(format!("brume-release-{name}-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    fn write(&self, name: &str, content: &str) {
        fs::write(self.0.join(name), content).unwrap();
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_key_is_made_once_and_never_shown() {
    let folder = Folder::new("key");
    let public = new_key(&folder.0).unwrap();
    assert_eq!(public.lines().count(), 2);
    // The mark of Ed25519, the only algorithm that Brume then accepts.
    assert!(public.lines().last().unwrap().starts_with("RW"));

    let sealed = fs::read(folder.0.join(KEY)).unwrap();
    let secret = read_key(&folder.0).unwrap();
    let secret = str::from_utf8(secret.bytes()).unwrap();
    let hidden = secret.lines().last().unwrap();
    assert!(!public.contains(hidden) && !String::from_utf8_lossy(&sealed).contains(hidden));

    assert!(new_key(&folder.0).unwrap_err().contains("déjà"));
    assert_eq!(fs::read(folder.0.join(KEY)).unwrap(), sealed);
}

#[test]
fn a_version_is_signed_for_the_key_that_the_program_knows() {
    let folder = Folder::new("sign");
    let public = new_key(&folder.0).unwrap();
    let sign = |version: &str, known: &str| sign(&folder.0, version, read_key(&folder.0)?, known);

    folder.write("nouveautes.fr.txt", "\u{feff}Un\r\n\r\nDeux\r\n");
    folder.write("nouveautes.en.txt", "One\nTwo");
    assert!(
        sign("1.2.3", &public)
            .unwrap_err()
            .contains("brume-1.2.3-setup.exe")
    );

    folder.write("brume-1.2.3-setup.exe", "abc");
    folder.write("brume_1.2.3_amd64.deb", "abc");
    folder.write("PKGBUILD", "abc");
    folder.write("other.txt", "not published");
    assert!(sign("1.2", &public).is_err());
    assert!(sign("1.2.3", KNOWN).unwrap_err().contains("clé"));
    assert!(!folder.0.join(MANIFEST).exists());

    let manifest = sign("1.2.3", &public).unwrap();
    assert_eq!(manifest.notes.fr, ["Un", "Deux"]);
    let names = ["PKGBUILD", "brume-1.2.3-setup.exe", "brume_1.2.3_amd64.deb"];
    assert!(manifest.files.iter().map(|file| &*file.name).eq(names));
    let digest = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    let is_right = |file: &File| file.size == 3 && file.sha256 == digest;
    assert!(manifest.files.iter().all(is_right));
    let read = |name| fs::read_to_string(folder.0.join(name)).unwrap();
    let found = manifest::read(&read(MANIFEST), &read(SIGNATURE), &public);
    assert_eq!(found, Some(manifest));

    folder.write("nouveautes.en.txt", "1\n2\n3\n4");
    assert!(sign("1.2.3", &public).is_err());
}

#[test]
fn a_copy_gives_the_key_back_to_who_knows_the_phrase() {
    const PHRASE: &str = "un café très serré, à l'aube";
    let phrase = |text: &str| Secret::new(text.into());
    let (folder, elsewhere) = (Folder::new("copied"), Folder::new("restored"));
    let public = new_key(&folder.0).unwrap();
    let copy = folder.0.join("copy.txt");
    let make = |text| copy::make(&folder.0, &copy, &phrase(text));

    assert!(make("fifteen letters").unwrap_err().contains("courte"));
    assert!(!copy.exists());
    assert!(make(PHRASE).unwrap().contains("vérifiée"));
    let written = fs::read_to_string(&copy).unwrap();
    assert!(make(PHRASE).is_err());
    assert_eq!(fs::read_to_string(&copy).unwrap(), written);
    let key = read_key(&folder.0).unwrap();
    let hidden = str::from_utf8(key.bytes()).unwrap().lines().last();
    // The first letters only say which method protects the rest.
    assert!(!written.contains(&hidden.unwrap()[80..]) && !written.contains(PHRASE));

    let restore = |text| copy::restore(&copy, &elsewhere.0, &phrase(text));
    assert!(
        restore("un cafe tres serre, a l'aube")
            .unwrap_err()
            .contains("fausse")
    );
    elsewhere.write(PUBLIC_KEY, "the public half of\nanother key");
    assert!(restore(PHRASE).unwrap_err().contains("autre clé"));
    assert!(!elsewhere.0.join(KEY).exists());
    fs::remove_file(elsewhere.0.join(PUBLIC_KEY)).unwrap();
    restore(PHRASE).unwrap();
    assert!(restore(PHRASE).unwrap_err().contains("déjà"));
    assert_eq!(read_key(&elsewhere.0).unwrap().bytes(), key.bytes());

    // What the restored key signs is accepted under the public key of the lost one.
    fs::remove_file(folder.0.join(KEY)).unwrap();
    for name in [
        "nouveautes.fr.txt",
        "nouveautes.en.txt",
        "brume-1.2.3-setup.exe",
    ] {
        elsewhere.write(name, "abc");
    }
    let restored = read_key(&elsewhere.0).unwrap();
    sign(&elsewhere.0, "1.2.3", restored, &public).unwrap();
}
