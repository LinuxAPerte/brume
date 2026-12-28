//! An address typed with real keys while the browser opens, by somebody who waits for nothing: Ctrl L and the word are sent in one
//! go. The page must hear nothing of it. What the field misses is counted apart: it is a defect, and not a leak.
//!
//! Only for the machines of GitHub, and alone: `scripts/ci/letters.ps1` starts it.

use std::{
    env, fs, hint,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, available_parallelism},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use serde_json::json;
use windows::Win32::UI::Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_CONTROL, VK_ESCAPE, VK_K, VK_L};

use crate::{
    harness::{
        Browser,
        process::show_windows,
        profile::Profile,
        real_keys::{
            Stroke, check_the_machine, chord, is_brume_in_front, name_in_front, strike,
            type_in_a_window,
        },
    },
    names::{TYPED, field_of, follow_the_interface},
    server::{Answer::*, Site},
};

const PAGE: &str = "<title>Listening</title><input id=field><script>
    const tell = (what) => fetch('/heard?' + encodeURIComponent(what));
    onkeydown = ({ key, ctrlKey }) => tell((ctrlKey ? 'Ctrl+' : '') + key);
    field.oninput = () => tell('field=' + field.value);
    onfocus = () => fetch('/focused');
    if (document.hasFocus()) fetch('/focused');
    fetch('/ready');
    </script>";
/// What the page can hear without knowing anything that was typed.
const HARMLESS: [&str; 6] = [
    "Control",
    "Ctrl+Control",
    "Ctrl+l",
    "Ctrl+L",
    "Escape",
    "Ctrl+Escape",
];
const BRUME: &str = "BrumeWindow";
/// Words typed one after the other in a browser that is open.
const IN_A_ROW: usize = 5;
/// Starts that use the same data folder, as those of a user.
const STARTS: usize = 10;

/// When the word is typed.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Moment {
    /// As soon as the window can be typed in.
    Window,
    /// The interface, or the page when Brume draws its bars, is on its way.
    Interface,
    /// The page arrives, and takes the keyboard.
    Page,
    /// Everything is there, and the page has the keyboard.
    Open,
}

const MOMENTS: [Moment; 4] = [
    Moment::Window,
    Moment::Interface,
    Moment::Page,
    Moment::Open,
];

impl Moment {
    fn step(self, is_native: bool) -> Option<&'static str> {
        match self {
            Self::Interface if is_native => Some("the view of a page is created"),
            Self::Interface => Some("the interface asks for /index.html"),
            Self::Page => Some("a page arrives"),
            Self::Window | Self::Open => None,
        }
    }

    /// Milliseconds to wait since then: each word falls at another place, and half of the first ones do not wait at all.
    fn delay(self, count: usize) -> u64 {
        let count = count as u64;
        match self {
            Self::Window if count.is_multiple_of(2) => 0,
            Self::Window => count * 37 % 700,
            Self::Interface | Self::Page => count * 17 % 150,
            Self::Open => count * 11 % 60,
        }
    }
}

/// A computer that has much to do: an answer that comes late leaves more time for a mistake.
struct Work(Arc<AtomicBool>);

impl Work {
    fn start() -> Self {
        let is_over = Arc::new(AtomicBool::new(false));
        for _ in 0..available_parallelism().map_or(4, usize::from) {
            let is_over = is_over.clone();
            thread::spawn(move || {
                while !is_over.load(Ordering::Relaxed) {
                    hint::spin_loop();
                }
            });
        }
        Self(is_over)
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

fn now() -> f64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    since.as_secs_f64() * 1000.0
}

fn wait(patience: Duration, is_there: impl Fn() -> bool) -> bool {
    let start = Instant::now();
    loop {
        if is_there() {
            return true;
        }
        if start.elapsed() > patience {
            return false;
        }
        thread::sleep(Duration::from_millis(1));
    }
}

/// The steps of the browser since a place of their file.
struct Steps<'a> {
    profile: &'a Profile,
    start: usize,
}

impl<'a> Steps<'a> {
    fn from_now(profile: &'a Profile) -> Self {
        let start = fs::read(profile.steps()).map_or(0, |bytes| bytes.len());
        Self { profile, start }
    }

    fn read(&self) -> String {
        let bytes = fs::read(self.profile.steps()).unwrap_or_default();
        String::from_utf8_lossy(bytes.get(self.start..).unwrap_or_default()).into_owned()
    }

    /// The names of the steps, with the milliseconds that passed since `time`.
    fn after(&self, time: f64) -> Vec<(f64, String)> {
        let text = self.read();
        let lines = text.lines().filter_map(|line| {
            let mut parts = line.split('\t');
            let at = parts.next()?.parse::<f64>().ok()? - time;
            Some((at.round(), parts.nth(1)?.to_owned()))
        });
        // Their clock only counts whole milliseconds.
        lines.filter(|(at, _)| *at >= -1.0).collect()
    }
}

struct Sent {
    at: f64,
    /// What the page had already heard.
    known: usize,
    is_whole: bool,
    /// The kind of the window that got the keys.
    front: String,
}

fn strokes() -> Vec<Stroke> {
    let mut strokes = chord(&[VK_CONTROL], VK_L);
    for letter in TYPED.to_ascii_uppercase().bytes() {
        strokes.extend(chord(&[], VIRTUAL_KEY(letter.into())));
    }
    strokes
}

/// Ctrl L and the word. `rhythm` is the time between two keys: without it, they are sent in one go.
fn type_the_word(rhythm: Duration, site: &Site) -> Sent {
    let strokes = strokes();
    let first = strokes.len() - 2 * TYPED.len();
    let mut front = name_in_front();
    let (at, known) = (now(), heard(site, 0).len());
    // Elsewhere, the word would go to another program.
    let count = if front != BRUME {
        0
    } else if rhythm.is_zero() {
        strike(&strokes)
    } else {
        let mut count = strike(&strokes[..first]);
        for letter in strokes[first..].chunks(2) {
            thread::sleep(rhythm);
            count += strike(letter);
        }
        count
    };
    if front == BRUME {
        front = name_in_front();
    }
    Sent {
        at,
        known,
        is_whole: count == strokes.len(),
        front,
    }
}

#[derive(Default)]
struct Total {
    words: [usize; MOMENTS.len()],
    leaks: usize,
    lost: usize,
    /// The page did not listen, or the keys went to another program, or the browser did not open: these words prove nothing.
    void: usize,
}

struct Trial {
    rhythm: Duration,
    total: Total,
}

/// What the page has said that it heard, but for the first `known` times.
fn heard(site: &Site, known: usize) -> Vec<String> {
    let paths = site.requests().into_iter().map(|request| request.path);
    let heard = paths.filter_map(|path| path.strip_prefix("/heard?").map(str::to_owned));
    heard
        .skip(known)
        .map(|text| text.replace("%2B", "+").replace("%3D", "="))
        .collect()
}

fn tells_a_leak(heard: &[String]) -> bool {
    heard.iter().any(|what| !HARMLESS.contains(&what.as_str()))
}

impl Trial {
    /// Reads where the word went, and says it in one line. Gives whether the field has it.
    fn check(
        &mut self,
        browser: &Browser,
        site: &Site,
        steps: &Steps,
        moment: Moment,
        sent: &Sent,
        is_busy: bool,
    ) -> bool {
        let is_over = || field_of(browser) == TYPED && site.count("/ready") > 0;
        wait(Duration::from_secs(4), is_over);
        // Without a page that listens, nothing is proved.
        let listens = wait(Duration::from_secs(10), || site.count("/ready") > 0);
        // What the page tells takes some time too.
        thread::sleep(Duration::from_millis(400));
        let (field, heard) = (field_of(browser), heard(site, sent.known));
        let after = steps.after(sent.at);
        let shortcut = after
            .iter()
            .find(|(_, step)| step == "a field is asked for");
        let kept = after.iter().filter(|(_, step)| step == "a letter is kept");
        let is_leak = tells_a_leak(&heard);
        let is_lost = field != TYPED;
        // A page that hears something is a leak, whatever else went wrong.
        let is_valid = is_leak || (sent.is_whole && sent.front == BRUME && listens);
        let total = &mut self.total;
        let place = MOMENTS.iter().position(|known| *known == moment).unwrap();
        if is_valid {
            total.words[place] += 1;
            total.leaks += usize::from(is_leak);
            total.lost += usize::from(is_lost);
        } else {
            total.void += 1;
        }
        let word = json!({
            "moment": format!("{moment:?}"), "busy": is_busy, "rhythm": self.rhythm.as_millis() as u64,
            "valid": is_valid, "whole": sent.is_whole, "front": sent.front, "listens": listens,
            // Milliseconds between the first key and the moment when Brume heard the shortcut. The letters were then already sent.
            "shortcut": shortcut.map(|(at, _)| at), "kept": kept.count(),
            "field": field, "page": heard, "leak": is_leak, "lost": is_lost,
        });
        println!("WORD {word}");
        if is_leak || is_lost || !is_valid {
            println!("AFTER {after:?}");
            if !browser.is_native() {
                let seen = "(window.seenKeys ?? []).join('; ')";
                println!("SEEN {:?}", browser.interface().try_eval(seen));
            }
        }
        !is_lost
    }

    fn while_it_opens(
        &mut self,
        site: &Site,
        profile: &Profile,
        moment: Moment,
        count: usize,
        is_busy: bool,
    ) {
        let steps = Steps::from_now(profile);
        let work = is_busy.then(Work::start);
        let mut sent = None;
        let patience = Duration::from_secs(15);
        let rhythm = self.rhythm;
        let is_native = env::var("BRUME_OPTIONS").is_ok_and(|options| options.contains("--native"));
        let browser = profile.start_and(&[&site.url("/")], |_| {
            wait(patience, is_brume_in_front);
            if let Some(step) = moment.step(is_native) {
                wait(patience, || steps.read().contains(step));
            }
            thread::sleep(Duration::from_millis(moment.delay(count)));
            sent = Some(type_the_word(rhythm, site));
        });
        let sent = sent.unwrap();
        self.check(&browser, site, &steps, moment, &sent, is_busy);
        drop(work);
        browser.kill();
    }

    /// Several words in the same browser: the page gets the keyboard back between them, with real keys too.
    fn once_open(&mut self, site: &Site, profile: &Profile, count: usize, wanted: usize) {
        let browser = profile.start_at(&site.url("/"));
        follow_the_interface(&browser);
        let mut focused = 0;
        for word in 0..wanted.min(IN_A_ROW) {
            let has_page = || site.count("/ready") > 0 && site.count("/focused") > focused;
            if !wait(Duration::from_secs(5), has_page) {
                println!("VOID the page does not have the keyboard");
                self.total.void += 1;
                break;
            }
            let is_busy = !(count + word).is_multiple_of(2);
            let work = is_busy.then(Work::start);
            thread::sleep(Duration::from_millis(
                300 + Moment::Open.delay(count + word),
            ));
            let steps = Steps::from_now(profile);
            let sent = type_the_word(self.rhythm, site);
            let is_whole = self.check(&browser, site, &steps, Moment::Open, &sent, is_busy);
            drop(work);
            if !is_whole || !is_brume_in_front() {
                break;
            }
            focused = site.count("/focused");
            for _ in 0..2 {
                strike(&[Stroke::Down(VK_ESCAPE), Stroke::Up(VK_ESCAPE)]);
                thread::sleep(Duration::from_millis(200));
            }
        }
        browser.kill();
    }
}

/// Before anything else: the other test proves nothing on a machine that does not give its keys to the window in front. Ctrl is
/// released long before the keys are read: Windows must remember with which one it was held.
#[test]
#[ignore = "takes the real keyboard: only for the machines of GitHub"]
fn this_machine_gives_real_keys_to_the_window_in_front() {
    // After the name of the test, which has no end of line.
    println!();
    check_the_machine();
    for delay in [0, 500] {
        let text = type_in_a_window(&strokes(), Duration::from_millis(delay));
        println!("KEYS read {delay} ms later: {text:?}");
        assert_eq!(text, "\u{c}secret");
    }
}

/// Ctrl K and a word in one go, from a page that has the keyboard. `BRUME_WORDS`: how many times.
#[test]
#[ignore = "takes the real keyboard: only for the machines of GitHub"]
fn a_word_typed_behind_ctrl_k_is_for_the_palette() {
    check_the_machine();
    show_windows();
    let site = Site::start(&[
        ("/", Page(PAGE)),
        ("/heard", Page("")),
        ("/focused", Page("")),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start_at(&site.url("/"));
    let mut strokes = chord(&[VK_CONTROL], VK_K);
    for letter in *b"SET" {
        strokes.extend(chord(&[], VIRTUAL_KEY(letter.into())));
    }
    let (mut typed, mut wrong) = (0, Vec::new());
    for count in 0..number("BRUME_WORDS").expect("how many words") {
        let page = browser.loaded(&site.url("/"));
        page.until("document.hasFocus()");
        thread::sleep(Duration::from_millis(100 + count as u64 * 17 % 150));
        if !wait(Duration::from_secs(5), is_brume_in_front) {
            continue;
        }
        let work = (!count.is_multiple_of(2)).then(Work::start);
        strike(&strokes);
        typed += 1;
        let text = || browser.get("V.panel?.text ?? null");
        if !wait(Duration::from_secs(3), || text() == "set") {
            wrong.push(text().to_string());
        }
        drop(work);
        strike(&chord(&[], VK_ESCAPE));
        browser.until("!V.panel");
    }
    println!("PALETTE {typed} words, {} wrong: {wrong:?}", wrong.len());
    let heard = heard(&site, 0);
    assert!(
        typed > 0 && !heard.iter().any(|what| "set".contains(what.as_str())),
        "{heard:?}"
    );
    assert!(wrong.is_empty(), "{wrong:?}");
    browser.kill();
}

fn number(name: &str) -> Option<usize> {
    env::var(name).ok()?.trim().parse().ok()
}

/// `BRUME_WORDS`: how many words, a quarter for each moment. `BRUME_RHYTHM`: milliseconds between two keys. `BRUME_SECONDS`: the
/// longest time.
#[test]
#[ignore = "takes the real keyboard: only for the machines of GitHub"]
fn a_word_typed_without_waiting_is_never_for_the_page() {
    // After the name of the test, which has no end of line.
    println!();
    check_the_machine();
    show_windows();
    let start = Instant::now();
    let quarter = number("BRUME_WORDS").expect("how many words").div_ceil(4);
    let longest = Duration::from_secs(number("BRUME_SECONDS").unwrap_or(3000) as u64);
    let rhythm = Duration::from_millis(number("BRUME_RHYTHM").unwrap_or(0) as u64);
    let mut trial = Trial {
        rhythm,
        total: Total::default(),
    };
    let site = Site::start(&[
        ("/", Page(PAGE)),
        ("/ready", Page("")),
        ("/heard", Page("")),
        ("/focused", Page("")),
    ]);
    let mut profile = Profile::new("", json!({}));
    let mut failures = 0;
    for count in 0.. {
        let missing = |place: usize, total: &Total| quarter.saturating_sub(total.words[place]);
        let turn = (0..MOMENTS.len()).map(|more| (count + more) % MOMENTS.len());
        let Some(place) = turn
            .into_iter()
            .find(|place| missing(*place, &trial.total) > 0)
        else {
            break;
        };
        // The end says how many words are missing.
        if start.elapsed() > longest || failures > 8 {
            break;
        }
        if count % STARTS == STARTS - 1 {
            profile = Profile::new("", json!({}));
        }
        site.forget();
        let before = trial.total.words;
        let done = catch_unwind(AssertUnwindSafe(|| match MOMENTS[place] {
            Moment::Open => trial.once_open(&site, &profile, count, missing(place, &trial.total)),
            moment => {
                let is_busy = !(count / MOMENTS.len()).is_multiple_of(2);
                trial.while_it_opens(&site, &profile, moment, count, is_busy);
            }
        }));
        if done.is_err() {
            // The page may have heard the word before that.
            let heard = heard(&site, 0);
            println!("VOID the browser did not open as expected, the page has heard {heard:?}");
            trial.total.void += 1;
            let is_new = trial.total.words == before;
            trial.total.leaks += usize::from(is_new && tells_a_leak(&heard));
        }
        // Starts in a row that gave no word: the next ones would not either.
        failures = if trial.total.words == before {
            failures + 1
        } else {
            0
        };
    }
    let total = &trial.total;
    let words: usize = total.words.iter().sum();
    let moments: Vec<_> = MOMENTS.iter().map(|moment| format!("{moment:?}")).collect();
    let all = json!({
        "words": words, "leaks": total.leaks, "lost": total.lost, "void": total.void,
        "wanted": quarter * MOMENTS.len(), "moments": moments, "by_moment": total.words,
        "seconds": start.elapsed().as_secs(),
    });
    println!("TOTAL {all}");
    assert_eq!(total.leaks, 0, "the page has heard what was typed: {all}");
    assert!(words >= quarter * MOMENTS.len(), "words are missing: {all}");
}
