//! What the hidden tabs give back when the computer has almost no memory left.

use std::{env, fs, path::PathBuf, process, thread, time::Duration};

use serde_json::json;

use crate::{
    desk::{Desk, GESTURE},
    harness::wait_until,
    server::{Answer, Site},
};

/// Longer than what a tab waits for once it is chosen, and than two looks at the tabs.
const LONG_ENOUGH: Duration = Duration::from_secs(17);

/// Every page says all the time that it is there.
const PAGE: &str = r"<!doctype html><title>Page</title><textarea style='position:fixed;inset:0'></textarea><script>
setInterval(() => fetch(location.pathname + '/lives').catch(() => {}), 300);
</script>";
const SOUND: &str = r"<!doctype html><title>Sound</title><script>
setInterval(() => fetch(location.pathname + '/lives').catch(() => {}), 300);
onclick = () => {
    const audio = new AudioContext();
    const tone = audio.createOscillator();
    tone.connect(audio.destination);
    tone.start();
    fetch('/sound/plays');
};
</script>";
const GIVES: &str = r"<!doctype html><title>Gives</title><script>
setInterval(() => fetch(location.pathname + '/lives').catch(() => {}), 300);
setTimeout(() => location.href = '/file', 500);
</script>";

/// Without a shortage, nothing would close here: the sleep comes after ten minutes.
struct Trial {
    site: Site,
    desk: Desk,
    file: PathBuf,
}

impl Trial {
    fn start(name: &str) -> Self {
        let site = Site::start(&[
            ("/read", Answer::Page(PAGE)),
            ("/typed", Answer::Page(PAGE)),
            ("/bubble", Answer::Page(PAGE)),
            ("/sound", Answer::Page(SOUND)),
            ("/gives", Answer::Page(GIVES)),
            ("/file", Answer::SlowFile),
            ("/last", Answer::Page(PAGE)),
            ("/front", Answer::Page(PAGE)),
        ]);
        let file = env::temp_dir().join(format!("brume-memory-{name}-{}", process::id()));
        fs::write(&file, "50").unwrap();
        let memory = file.to_str().unwrap();
        let options = ["--sleep-after", "600,600", "--memory-file", memory];
        let desk = Desk::start_with(&options, &json!({}), &site.url("/read"));
        let trial = Self { site, desk, file };
        wait_until("the first page", || trial.lives("/read") > 0);
        trial
    }

    fn free(&self, percentage: &str) {
        fs::write(&self.file, percentage).unwrap();
    }

    fn lives(&self, path: &str) -> usize {
        self.site.count(&format!("{path}/lives"))
    }

    fn still_lives(&self, path: &str) -> bool {
        let known = self.lives(path);
        thread::sleep(Duration::from_secs(4));
        self.lives(path) > known
    }

    fn open(&self, path: &str) {
        self.desk.key("ctrl+t");
        self.desk.write(&self.site.url(path));
        self.desk.key("Return");
        wait_until(path, || self.lives(path) > 0);
    }
}

impl Drop for Trial {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.file);
    }
}

#[test]
fn a_tab_that_was_only_read_is_closed_when_the_memory_is_short() {
    let trial = Trial::start("read");
    trial.open("/typed");
    trial.desk.click(760, 400);
    trial.desk.write("unfinished");
    thread::sleep(GESTURE);
    trial.open("/last");
    trial.open("/front");
    thread::sleep(LONG_ENOUGH);
    assert!(trial.still_lives("/read"), "there is enough memory");

    trial.free("5");
    wait_until("the end of the page that was only read", || {
        !trial.still_lives("/read")
    });
    // This one waits for a minute.
    assert!(
        trial.still_lives("/last"),
        "the user often comes back to it"
    );
    thread::sleep(LONG_ENOUGH);
    assert!(trial.still_lives("/typed"), "a text is not lost");
    assert_eq!(trial.site.count("/read"), 1);
    trial.desk.key("ctrl+1");
    wait_until("the page again", || trial.site.count("/read") == 2);
}

#[test]
fn a_sound_a_file_and_a_bubble_stay_when_the_memory_is_short() {
    let trial = Trial::start("used");
    trial.open("/sound");
    trial.desk.click(760, 400);
    wait_until("the sound", || trial.site.count("/sound/plays") > 0);
    trial.open("/gives");
    wait_until("the file", || trial.site.count("/file") > 0);
    trial.open("/bubble");
    trial.desk.key("ctrl+shift+b");
    wait_until("the page in its bubble", || {
        trial.site.count("/bubble") == 2
    });
    trial.open("/last");
    trial.open("/front");
    trial.free("5");
    wait_until("the end of the page that was only read", || {
        !trial.still_lives("/read")
    });
    thread::sleep(LONG_ENOUGH);
    for path in ["/sound", "/gives", "/bubble"] {
        assert!(trial.still_lives(path), "{path}");
    }
}
