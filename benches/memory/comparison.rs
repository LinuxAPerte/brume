//! The rounds, and what they give.

#[path = "../browsers/mod.rs"]
#[allow(dead_code)]
mod browsers;
mod film;
mod local;
mod options;
mod record;
mod returning;
mod video;

use std::{
    fs,
    path::Path,
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};

use browsers::{Browser, Kind, Session, wait_for};
use film::Film;
use local::Site;
use options::Options;
use record::Record;
use returning::Returns;

/// Ordinary pages that need no account.
const PAGES: [&str; 10] = [
    "https://en.wikipedia.org/wiki/Web_browser",
    "https://github.com/servo/servo",
    "https://developer.mozilla.org/en-US/docs/Web/HTML",
    "https://www.lemonde.fr/",
    "https://www.bbc.com/news",
    "https://stackoverflow.com/questions",
    "https://www.openstreetmap.org/",
    "https://news.ycombinator.com/",
    "https://www.rust-lang.org/",
    "https://www.theguardian.com/international",
];
/// Page in front of the video when it is hidden.
const LIGHT: &str = "https://example.com/";
/// Time left to a browser to finish what it does, before its memory is read.
const CALM: Duration = Duration::from_secs(45);
const BETWEEN_TABS: Duration = Duration::from_secs(4);
/// Time in front for each site when its cookies are accepted, with a banner or not.
const FOR_COOKIES: Duration = Duration::from_secs(8);

pub fn run() {
    let options = Options::read();
    // Neither in the temporary files nor in the profile of Windows: Firefox would see a copy.
    let folder =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("memory-{}", std::process::id()));
    // One set of browsers for each round made at the same time.
    let sets = 1..=options.at_once.min(options.rounds);
    let sets: Vec<Vec<Browser>> = sets
        .map(|set| browsers(&options, &folder.join(set.to_string())))
        .collect();
    let bench = Bench {
        film: options.wants_case("video").then(|| Film::serve(&folder)),
        record: Record::new(&options.output, "memory"),
        behind: Record::new(&options.output, "memory-background"),
        returns: Returns::default(),
        refused: Mutex::default(),
        options,
    };
    in_parallel(sets.iter().flatten(), |browser| {
        println!("{}: {}", browser.name, browser.prepare(LIGHT));
    });
    for round in (0..bench.options.rounds).step_by(sets.len()) {
        let last = bench.options.rounds.min(round + sets.len());
        let sets = &sets[..last - round];
        in_parallel(sets.iter().flatten(), |browser| bench.measure(browser));
        println!("round {last} of {}", bench.options.rounds);
    }
    // What could not be removed is in the build folder.
    let _ = fs::remove_dir_all(&folder);
    let names: Vec<_> = sets[0]
        .iter()
        .map(|browser| browser.name.as_str())
        .collect();
    bench.record.report(&names);
    if bench.options.wants_case("background") {
        println!("\nNot the same work: a browser can wait before it loads a tab opened behind.");
    }
    bench.behind.report(&names);
    bench.returns.report(&names);
}

fn browsers(options: &Options, folder: &Path) -> Vec<Browser> {
    let mut browsers = Vec::new();
    match &options.brume {
        Some(program) => browsers.push(Browser::other_brume("Brume", program.clone(), folder)),
        None => browsers.extend(Browser::new(Kind::Brume, folder)),
    }
    if let Some(times) = &options.sleep_after {
        browsers[0].more = format!(" --sleep-after {times}");
    }
    for kind in [Kind::Edge, Kind::Brave, Kind::Firefox] {
        browsers.extend(Browser::new(kind, folder));
    }
    if let Some(program) = &options.before {
        browsers.push(Browser::other_brume(
            "Brume-before",
            program.clone(),
            folder,
        ));
    }
    browsers.retain(|browser| options.wants(&browser.name));
    browsers
}

/// The browsers go through the same steps at the same time: the pages and the network are the same.
/// Each one is on its own desktop, and the private memory of one does not depend on the others.
/// The failure of one browser does not lose the figures of the others.
fn in_parallel<'a>(browsers: impl Iterator<Item = &'a Browser>, work: impl Fn(&Browser) + Sync) {
    let work = &work;
    thread::scope(|scope| {
        let started: Vec<_> = browsers
            .map(|browser| (browser, scope.spawn(move || work(browser))))
            .collect();
        for (browser, work) in started {
            if work.join().is_err() {
                println!("{}: ROUND LOST, the reason is above", browser.name);
            }
        }
    });
}

struct Bench {
    options: Options,
    record: Record,
    /// Tabs opened behind, which some browsers do not load: never in the same table.
    behind: Record,
    returns: Returns,
    film: Option<Film>,
    /// Browsers to which YouTube asked for an account. It is not asked again.
    refused: Mutex<Vec<String>>,
}

impl Bench {
    fn measure(&self, browser: &Browser) {
        if let Some(film) = &self.film {
            let session = browser.start(None, true);
            session.resize();
            thread::sleep(CALM);
            self.record.add(&browser.name, "empty", &session, "");
            self.measure_video(browser, session, "local film", &film.address());
        }
        let is_refused = self.refused.lock().unwrap().contains(&browser.name);
        if self.options.wants_case("youtube") && !is_refused {
            let session = browser.start(None, true);
            session.resize();
            self.measure_video(browser, session, "YouTube", video::YOUTUBE);
        }
        // Firefox is driven another way, which has no press for the banners.
        if self.options.wants_case("tabs") && (browser.shows_new_tabs() || !self.options.consent) {
            self.measure_tabs(browser);
        }
        // On a desktop that is not shown, Firefox never puts another tab in front.
        if self.options.wants_case("background") && browser.shows_new_tabs() {
            self.measure_tabs_behind(browser);
        }
        if self.options.wants_case("return") && browser.shows_new_tabs() {
            let hidden = Duration::from_secs(self.options.hidden);
            self.returns.measure(browser, hidden);
        }
    }

    fn measure_video(&self, browser: &Browser, start: Session, name: &str, address: &str) {
        let is_alone = !browser.shows_new_tabs();
        let session = if is_alone {
            start.close();
            let session = browser.start(Some(address), true);
            session.resize();
            session
        } else {
            start.open(address);
            start
        };
        session.mute();
        if !video::play(&session, address) {
            println!("{}, {name}: REFUSED, an account is wanted", browser.name);
            self.refused.lock().unwrap().push(browser.name.clone());
            return session.close();
        }
        for (case, visibility) in [("shown", "visible"), ("hidden", "hidden")] {
            if case == "hidden" && is_alone {
                break;
            }
            if case == "hidden" {
                session.open(LIGHT);
            }
            thread::sleep(CALM);
            match video::state(&session, address, visibility) {
                Ok(state) => {
                    let case = format!("{name} {case}");
                    self.record.add(&browser.name, &case, &session, &state);
                }
                Err(state) => println!("{}, {name} {case}: NOT COUNTED, {state}", browser.name),
            }
        }
        session.close();
    }

    fn measure_tabs(&self, browser: &Browser) {
        let session = browser.start(Some(PAGES[0]), true);
        session.resize();
        let mut opened = Instant::now();
        let mut banners = Vec::new();
        let mut accept = |page, opened| {
            if self.options.consent {
                banners.extend(session.accept_cookies(page, opened + FOR_COOKIES));
            }
        };
        accept(PAGES[0], opened);
        for page in &PAGES[1..] {
            thread::sleep(BETWEEN_TABS);
            session.open(page);
            opened = Instant::now();
            accept(page, opened);
        }
        let (name, state) = if self.options.consent {
            let gone = banners.iter().filter(|&&is_gone| is_gone).count();
            let (count, sites) = (banners.len(), PAGES.len());
            (
                ", cookies accepted",
                format!("a banner on {count} of {sites} sites, {gone} gone after the press"),
            )
        } else {
            ("", String::new())
        };
        self.at_each_moment(opened, |minutes| {
            let case = format!("{} tabs{name}, {minutes} min", PAGES.len());
            self.record.add(&browser.name, &case, &session, &state);
        });
        session.close();
    }

    /// Opens the same sites with the middle button, from a page that stays in front.
    fn measure_tabs_behind(&self, browser: &Browser) {
        let site = Site::serve(&PAGES);
        let links = site.page("links");
        let session = browser.start(Some(&links), true);
        session.resize();
        wait_for("the links are shown", || {
            session.run_in(&links, "document.visibilityState")
        });
        let mut stayed = 0;
        for page in PAGES {
            thread::sleep(BETWEEN_TABS);
            stayed += usize::from(session.open_behind(&links, page));
        }
        let loaded = session.pages().len() - 1;
        self.at_each_moment(Instant::now(), |minutes| {
            let case = format!("{} background tabs, {minutes} min", PAGES.len());
            // A browser may have closed some of them, and the last one may have come since.
            let loaded = loaded.max(session.pages().len() - 1);
            let state = format!("{loaded} sites were loaded, {stayed} tabs opened behind");
            self.behind.add(&browser.name, &case, &session, &state);
        });
        session.close();
    }

    /// Counts the minutes from the last opening.
    fn at_each_moment(&self, opened: Instant, measure: impl Fn(u64)) {
        for &minutes in &self.options.minutes {
            let wait = Duration::from_secs(60 * minutes);
            thread::sleep(wait.saturating_sub(opened.elapsed()));
            measure(minutes);
        }
    }
}
