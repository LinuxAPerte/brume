//! The rounds, and what they give.

#[path = "../browsers/mod.rs"]
#[allow(dead_code)]
mod browsers;
mod pages;
mod slow;

use std::{
    env,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

use browsers::{Browser, Kind, Session};
use pages::Pages;

/// Sessions of each browser. An even number, so that each one is as often the first.
const ROUNDS: usize = 12;
const TABS: usize = 10;
/// Time left to a browser to finish what follows its start, before its memory is read.
const CALM: Duration = Duration::from_secs(10);
/// Time during which a browser that nobody touches is watched.
const REST: Duration = Duration::from_secs(10);
/// Time between the first key of an address and the last one, for somebody who types fast.
const TYPING: Duration = Duration::from_millis(600);

const START: &str = "Start until the page is drawn, ms";
const LINK: &str = "Link in a new tab until the page is drawn, ms";
const TYPED: &str = "Address typed in a new tab until the page is drawn, ms";
const RETURN: &str = "Return to a closed page until it is drawn, ms";
const REST_OF_ONE: &str = "Processor at rest, 1 tab, ms per second";
const REST_OF_ALL: &str = "Processor at rest, 10 tabs, ms per second";
const PRIVATE_OF_ONE: &str = "Private memory, 1 tab, MB";
const PRIVATE_OF_ALL: &str = "Private memory, 10 tabs, MB";
const RESIDENT_OF_ONE: &str = "Resident memory, 1 tab, MB";
const RESIDENT_OF_ALL: &str = "Resident memory, 10 tabs, MB";

/// What was measured in one browser, in the order of the first round.
type Figures = Vec<(&'static str, Vec<f64>)>;

struct Options {
    rounds: usize,
    /// Rounds that only start each browser, before the others.
    starts: usize,
    /// Time between the page and the end of a start, in seconds: a trace of the engine needs more than the usual.
    stay: u64,
    /// Older build of Brume to measure too.
    before: Option<PathBuf>,
    /// The figures of Edge are not needed to compare two builds.
    has_edge: bool,
    /// Starts of each build of Brume whose steps are printed, once everything is measured.
    timelines: usize,
    /// Options of the engine to try in one more browser, with the same build.
    engine: Option<String>,
    /// More builds of Brume, each one as `--also "<name>;<program>;<options of the engine>"`. Without a program, it is this
    /// one. In the options, `{count}` is another number at each start.
    also: Vec<String>,
}

impl Options {
    fn read() -> Self {
        let value = |name: &str| {
            let mut arguments = env::args().skip_while(|argument| argument != name);
            arguments.nth(1)
        };
        Self {
            rounds: value("--rounds").map_or(ROUNDS, |rounds| rounds.parse().expect("a number")),
            starts: value("--starts").map_or(0, |count| count.parse().expect("a number")),
            stay: value("--stay").map_or(2, |seconds| seconds.parse().expect("a number")),
            before: value("--before").map(|path| std::path::absolute(path).expect("a path")),
            has_edge: !env::args().any(|argument| argument == "--no-edge"),
            timelines: value("--timelines").map_or(0, |count| count.parse().expect("a number")),
            engine: value("--engine"),
            also: env::args()
                .zip(env::args().skip(1))
                .filter(|(name, _)| name == "--also")
                .map(|(_, build)| build)
                .collect(),
        }
    }
}

pub fn run() {
    let options = Options::read();
    let folder = env::temp_dir().join(format!("brume-speed-{}", std::process::id()));
    let pages = Pages::serve();
    let mut browsers = vec![Browser::new(Kind::Brume, &folder).expect("Brume is built")];
    if let Some(engine) = options.engine {
        let program = env!("CARGO_BIN_EXE_brume").into();
        let mut other = Browser::other_brume("Brume with options", program, &folder);
        other.more = format!(" --engine-options \"{engine}\"");
        browsers.push(other);
    }
    for build in &options.also {
        let mut parts = build.splitn(3, ';');
        let mut part = || parts.next().unwrap_or_default();
        let (name, program, engine) = (part(), part(), part());
        let program = if program.is_empty() {
            env!("CARGO_BIN_EXE_brume")
        } else {
            program
        };
        let mut other = Browser::other_brume(name, program.into(), &folder);
        if !engine.is_empty() {
            other.more = format!(" --engine-options \"{engine}\"");
        }
        browsers.push(other);
    }
    if let Some(before) = options.before {
        browsers.push(Browser::other_brume("Brume before", before, &folder));
    }
    if options.has_edge {
        browsers.push(Browser::new(Kind::Edge, &folder).expect("Edge is installed"));
    }
    for browser in &browsers {
        println!("{}: {}", browser.name, browser.prepare(&pages.first()));
        pages.drawn();
    }
    let mut figures = vec![Figures::new(); browsers.len()];
    for round in 0..options.starts + options.rounds {
        // Each one takes its turn at the first place.
        for place in 0..browsers.len() {
            let index = (round + place) % browsers.len();
            let note = |name, figure| {
                println!(
                    "{}\t{}\t{name}\t{figure:.1}",
                    round + 1,
                    browsers[index].name
                );
                let known = figures[index].iter_mut().find(|(known, _)| *known == name);
                match known {
                    Some((_, list)) => list.push(figure),
                    None => figures[index].push((name, vec![figure])),
                }
            };
            let is_whole = round >= options.starts;
            let stay = Duration::from_secs(options.stay);
            measure(&browsers[index], &pages, &folder, (stay, is_whole), note);
        }
    }
    for _ in 0..options.timelines {
        for brume in browsers.iter().filter(|browser| browser.is_brume()) {
            print_timeline(brume, &pages, &folder.join("timeline.txt"));
        }
    }
    // The folder is in the temporary files: Windows cleans what could not be removed.
    let _ = std::fs::remove_dir_all(&folder);
    report(&browsers, &figures);
}

fn measure(
    browser: &Browser,
    pages: &Pages,
    folder: &Path,
    (stay, is_whole): (Duration, bool),
    mut note: impl FnMut(&'static str, f64),
) {
    // The steps of every start are printed: one that is slow must be explained.
    let file = folder.join("start.txt");
    let _ = std::fs::remove_file(&file);
    let steps = if browser.is_brume() {
        format!(" --timeline \"{}\"", file.display())
    } else {
        String::new()
    };
    let address = pages.first();
    let session = browser.start_so(Some(&address), false, &steps);
    let time = slow::watch(&session, asked_at(&address), || pages.drawn());
    note(START, time);
    thread::sleep(stay);
    session.close();
    print_steps(&file, asked_at(&address));
    if !is_whole {
        return;
    }

    let session = browser.start(Some(&pages.first()), true);
    pages.drawn();
    thread::sleep(CALM);
    note(REST_OF_ONE, work_at_rest(&session));
    let (private, resident) = memory(&session);
    note(PRIVATE_OF_ONE, private);
    note(RESIDENT_OF_ONE, resident);
    for number in 1..TABS {
        session.click_the_link_of(number);
        note(LINK, pages.drawn());
        thread::sleep(Duration::from_millis(500));
    }
    thread::sleep(CALM);
    note(REST_OF_ALL, work_at_rest(&session));
    let (private, resident) = memory(&session);
    note(PRIVATE_OF_ALL, private);
    note(RESIDENT_OF_ALL, resident);
    if browser.is_brume() {
        for number in TABS + 1..TABS + 4 {
            session.type_in_new_tab(&pages.address_of(number), TYPING);
            note(TYPED, pages.drawn());
            thread::sleep(Duration::from_millis(500));
        }
    }
    session.close();
    if browser.is_brume() {
        note(RETURN, time_to_return(browser, pages));
    }
}

/// Closes the view of a page as the memory saver does, only sooner, then goes back to it.
fn time_to_return(browser: &Browser, pages: &Pages) -> f64 {
    let first = pages.first();
    let session = browser.start_with(" --sleep-after 1,2", &first);
    pages.drawn();
    // Not with the link: a page that opened another one can be needed by it.
    session.open_in_new_tab(&pages.address_of(2));
    pages.drawn();
    let deadline = Instant::now() + Duration::from_secs(30);
    while session.pages().iter().any(|page| page.contains("/page/1?")) {
        assert!(Instant::now() < deadline, "the page is never closed");
        thread::sleep(Duration::from_millis(200));
    }
    thread::sleep(Duration::from_secs(1));
    let asked = session.select_first_tab();
    // The page counts from its own address.
    let drawn = asked_at(&first) + pages.drawn();
    session.close();
    drawn - asked
}

/// Prints when each step of a start of Brume ends, in milliseconds since it was asked for.
fn print_timeline(brume: &Browser, pages: &Pages, file: &Path) {
    let _ = std::fs::remove_file(file);
    let address = pages.first();
    let since = asked_at(&address);
    let session = brume.start_with(&format!(" --timeline \"{}\"", file.display()), &address);
    let drawn = pages.drawn();
    thread::sleep(Duration::from_secs(2));
    session.close();
    println!("\nTimeline of a start of {}:", brume.name);
    print_steps(file, since);
    println!("{drawn:6.0} ms  the page says that it is drawn");
}

/// `since` is when the browser was asked to start.
fn print_steps(file: &Path, since: f64) {
    let steps = std::fs::read_to_string(file).unwrap_or_default();
    for step in steps.lines() {
        let mut parts = step.split('\t');
        let time: Option<f64> = parts.next().and_then(|time| time.parse().ok());
        println!(
            "{:6.0} ms  {}",
            time.unwrap_or_default() - since,
            parts.nth(1).unwrap_or_default()
        );
    }
}

fn asked_at(address: &str) -> f64 {
    let since = address.split("since=").nth(1);
    since.and_then(|since| since.parse().ok()).expect("a time")
}

/// Private and resident memory of the browser and of all its processes, in megabytes.
fn memory(session: &Session) -> (f64, f64) {
    let used = session.memory();
    (
        used.iter().map(|used| used.private).sum(),
        used.iter().map(|used| used.resident).sum(),
    )
}

/// Milliseconds of work of all the processes for each second, while nobody touches the browser.
fn work_at_rest(session: &Session) -> f64 {
    let before = session.work();
    let start = Instant::now();
    thread::sleep(REST);
    let after = session.work();
    let work: f64 = after
        .iter()
        .map(|(process, work)| work - before.get(process).unwrap_or(&0.0))
        .sum();
    work / start.elapsed().as_secs_f64()
}

fn report(browsers: &[Browser], figures: &[Figures]) {
    let names: Vec<_> = browsers.iter().map(|browser| &*browser.name).collect();
    println!("\n| Median (lowest to highest) | {} |", names.join(" | "));
    println!("| --- |{}", " --- |".repeat(names.len()));
    for (name, _) in &figures[0] {
        let cells = figures.iter().map(|figures| {
            let found = figures.iter().find(|(known, _)| known == name);
            found.map_or_else(String::new, |(_, list)| summary(list))
        });
        println!("| {name} | {} |", cells.collect::<Vec<_>>().join(" | "));
    }
}

fn summary(figures: &[f64]) -> String {
    let mut sorted = figures.to_vec();
    sorted.sort_by(f64::total_cmp);
    let middle = sorted.len() / 2;
    let median = (sorted[(sorted.len() - 1) / 2] + sorted[middle]) / 2.0;
    let (lowest, highest) = (sorted[0], sorted[sorted.len() - 1]);
    let digits = if median < 20.0 { 1 } else { 0 };
    format!("{median:.digits$} ({lowest:.digits$} to {highest:.digits$})")
}
