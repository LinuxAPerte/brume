//! What is done in each round, and the figures.

use std::{
    env, fs,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

use crate::{
    processes::{self, Memory},
    screen::Desk,
    site::{AGAIN, FIRST, Site},
};

const CALM: Duration = Duration::from_secs(10);
const TABS: u8 = 10;
/// Seconds before a hidden tab is closed, in the measure of its return only.
const SLEEP: &str = "3,3,3";

struct Measure {
    program: PathBuf,
    home: PathBuf,
    site: Site,
    rest: Duration,
    /// Given to the browser each time.
    with: Vec<String>,
}

/// The value that follows an option of this program.
fn option(name: &str) -> Option<String> {
    env::args().skip_while(|argument| argument != name).nth(1)
}

pub fn run() {
    let program =
        option("--program").map_or_else(|| env!("CARGO_BIN_EXE_brume").into(), PathBuf::from);
    let number = |name, normal| option(name).map_or(normal, |text| text.parse().unwrap());
    let rounds = number("--rounds", 5);
    let only = option("--only");
    // The first part of `rest`, alone.
    let is_wanted = |name: &str| only.as_deref().map_or(name != "page", |only| only == name);
    let size = fs::metadata(&program).unwrap().len();
    println!("program {} : {size} bytes", program.display());

    let home = env::temp_dir().join(format!("brume-measure-{}", std::process::id()));
    let lists = home.join("data/blocker/lists");
    fs::create_dir_all(&lists).unwrap();
    // The browser downloads its lists when it has none.
    fs::write(
        lists.join("test"),
        "[Adblock Plus 2.0]\n/never-requested/\n",
    )
    .unwrap();
    fs::write(home.join("data/settings.json"), "{}").unwrap();
    let measure = Measure {
        program,
        home,
        site: Site::start(),
        rest: Duration::from_secs(number("--seconds", 60)),
        with: option("--with").into_iter().collect(),
    };
    // The first start of all prepares the filters: it is not the one of every day.
    let desk = measure.open(&[], &measure.site.empty());
    thread::sleep(CALM);
    desk.close();
    for (name, round) in [
        (
            "times",
            Measure::times as fn(&Measure) -> Vec<(&'static str, Option<f64>)>,
        ),
        ("page", Measure::page),
        ("rest", Measure::rest),
    ] {
        if is_wanted(name) {
            report(name, (0..rounds).map(|_| round(&measure)).collect());
        }
    }
    let _ = fs::remove_dir_all(&measure.home);
}

/// Prints every round, then the middle one. A figure that never came is written as such.
fn report(name: &str, rounds: Vec<Vec<(&'static str, Option<f64>)>>) {
    println!(
        "\n{name}, load of the machine at the end: {}",
        machine_load()
    );
    for (index, (label, _)) in rounds[0].iter().enumerate() {
        let all: Vec<_> = rounds.iter().map(|round| round[index].1).collect();
        let mut known: Vec<f64> = all.iter().copied().flatten().collect();
        known.sort_by(f64::total_cmp);
        let write =
            |value: &Option<f64>| value.map_or("never".into(), |value| format!("{value:.1}"));
        let raw: Vec<String> = all.iter().map(write).collect();
        let middle = known.get(known.len() / 2).copied();
        println!("{label:<34} {:>8}   [{}]", write(&middle), raw.join(" "));
    }
}

fn machine_load() -> String {
    let text = fs::read_to_string("/proc/loadavg").unwrap_or_default();
    text.split_whitespace()
        .take(3)
        .collect::<Vec<_>>()
        .join(" ")
}

fn milliseconds(time: Option<Duration>) -> Option<f64> {
    time.map(|time| time.as_secs_f64() * 1000.0)
}

impl Measure {
    fn open(&self, options: &[&str], address: &str) -> Desk {
        let with = self.with.iter().map(String::as_str);
        let options: Vec<_> = with.chain(options.iter().copied()).collect();
        Desk::open(Path::new(&self.program), &self.home, &options, address)
    }

    fn times(&self) -> Vec<(&'static str, Option<f64>)> {
        self.site.expect(true);
        let desk = self.open(&["--sleep-after", SLEEP], &self.site.page(0));
        let film = desk.film(desk.started, Duration::from_secs(5));
        let (bars, page, whole) = (film.has_bars(), film.shows(FIRST), film.is_complete());
        drop(film);

        let pressed = desk.key("ctrl+t");
        let film = desk.film(pressed, Duration::from_secs(3));
        let tab = film.is_complete().filter(|_| {
            film.shows(FIRST)
                .is_none_or(|time| time < Duration::from_secs(2))
        });
        drop(film);
        // The first tab is closed meanwhile. Its page has another color when the site is asked for it again.
        let known = self.site.visits();
        thread::sleep(CALM);
        let is_early = self.site.visits() > known;
        let pressed = desk.key("ctrl+1");
        let film = desk.film(pressed, Duration::from_secs(5));
        let (picture, back) = (film.shows(FIRST), film.shows(AGAIN));
        let is_closed = desk.close();
        println!(
            "times: bars {bars:.0?}, start {page:.0?}, whole window {whole:.0?}, new tab {tab:.0?}, picture {picture:.0?}, page back {back:.0?}{}{}",
            if is_early {
                ", opened before the key"
            } else {
                ""
            },
            if is_closed {
                ""
            } else {
                ", did not close by itself"
            },
        );
        vec![
            ("start to bars drawn, ms", milliseconds(bars)),
            ("start to page drawn, ms", milliseconds(page)),
            ("start to whole window, ms", milliseconds(whole)),
            ("new tab drawn, ms", milliseconds(tab)),
            ("closed tab, picture, ms", milliseconds(picture)),
            ("closed tab, page back, ms", milliseconds(back)),
        ]
    }

    fn page(&self) -> Vec<(&'static str, Option<f64>)> {
        let desk = self.open(&[], &self.site.empty());
        thread::sleep(CALM);
        let (memory, load) = self.look(&desk, "empty page");
        if !desk.close() {
            println!("page: did not close by itself");
        }
        vec![
            ("empty page, private MB", Some(memory.private)),
            ("empty page, PSS MB", Some(memory.proportional)),
            ("empty page, processor %", Some(load)),
        ]
    }

    fn rest(&self) -> Vec<(&'static str, Option<f64>)> {
        let mut desk = self.open(&[], &self.site.empty());
        thread::sleep(CALM);
        let empty = self.look(&desk, "empty page");
        desk.key("ctrl+t");
        thread::sleep(CALM);
        let tab = self.look(&desk, "new tab");
        for number in 0..TABS - 1 {
            desk.open_tab(&self.site.page(number));
            thread::sleep(Duration::from_millis(1500));
        }
        thread::sleep(CALM);
        let ten = self.look(&desk, "ten tabs");
        let start = Instant::now();
        // The balanced mode closes the last tab that was left after two minutes.
        while start.elapsed() < Duration::from_secs(150).saturating_sub(self.rest) {
            thread::sleep(Duration::from_secs(1));
        }
        let asleep = processes::memory(desk.brume.id());
        println!("rest: ten tabs asleep {}", describe(asleep));
        if !desk.close() {
            println!("rest: did not close by itself");
        }
        vec![
            ("empty page, private MB", Some(empty.0.private)),
            ("empty page, PSS MB", Some(empty.0.proportional)),
            ("empty page, processor %", Some(empty.1)),
            ("new tab, private MB", Some(tab.0.private)),
            ("new tab, PSS MB", Some(tab.0.proportional)),
            ("new tab, processor %", Some(tab.1)),
            ("ten tabs, private MB", Some(ten.0.private)),
            ("ten tabs, PSS MB", Some(ten.0.proportional)),
            ("ten tabs, processor %", Some(ten.1)),
            ("ten tabs asleep, private MB", Some(asleep.private)),
            ("ten tabs asleep, PSS MB", Some(asleep.proportional)),
        ]
    }

    /// Memory now, then processor during the time of rest.
    fn look(&self, desk: &Desk, name: &str) -> (Memory, f64) {
        let memory = processes::memory(desk.brume.id());
        let load = processes::load(desk.brume.id(), self.rest);
        println!("rest: {name}, {}, processor {load:.1} %", describe(memory));
        (memory, load)
    }
}

fn describe(memory: Memory) -> String {
    let Memory {
        private,
        proportional,
        processes,
    } = memory;
    format!("{private:.0} MB private, {proportional:.0} MB PSS, {processes} processes")
}
