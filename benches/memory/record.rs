//! Keeps every figure, with the memory of each process, and makes the table.

use std::{
    collections::HashMap, fmt::Write as _, fs, path::PathBuf, process::Command, sync::Mutex,
    thread, time::Duration,
};

use super::browsers::{Session, session::Used};

/// Readings of each figure, one second apart: the median is kept.
const READINGS: usize = 5;

pub struct Record {
    title: &'static str,
    figures: Mutex<Vec<Figure>>,
    details: PathBuf,
}

struct Figure {
    browser: String,
    case: String,
    private: f64,
    resident: f64,
    /// Web pages alive in the engine.
    pages: usize,
}

impl Record {
    pub fn new(folder: &std::path::Path, title: &'static str) -> Self {
        fs::create_dir_all(folder).expect("the folder of the results can be created");
        Self {
            title,
            figures: Mutex::default(),
            details: folder.join(format!("{title}-{}.tsv", std::process::id())),
        }
    }

    /// `state` is written next to the figure.
    pub fn add(&self, browser: &str, case: &str, session: &Session, state: &str) {
        let pages = session.pages().len();
        let mut readings: Vec<Vec<Used>> = Vec::new();
        for _ in 0..READINGS {
            readings.push(session.memory());
            thread::sleep(Duration::from_secs(1));
        }
        let private = |used: &Vec<Used>| used.iter().map(|used| used.private).sum::<f64>();
        readings.sort_by(|one, other| private(one).total_cmp(&private(other)));
        let used = readings.swap_remove(READINGS / 2);
        let figure = Figure {
            browser: browser.to_owned(),
            case: case.to_owned(),
            private: private(&used),
            resident: used.iter().map(|used| used.resident).sum(),
            pages,
        };
        let (roles, free) = processes();
        println!(
            "{browser}, {case}: {:.0} MB private, {:.0} MB resident, {pages} pages alive; \
             {free} MB free; {state}",
            figure.private, figure.resident
        );
        let mut figures = self.figures.lock().unwrap();
        figures.push(figure);
        let round = figures
            .iter()
            .filter(|figure| figure.browser == browser && figure.case == case)
            .count();
        let mut lines = fs::read_to_string(&self.details).unwrap_or_default();
        for used in used {
            let role = roles.get(&used.process).map_or("ended", String::as_str);
            let (private, resident) = (used.private, used.resident);
            let line =
                format!("{browser}\t{case}\t{round}\t{role}\t{private:.1}\t{resident:.1}\t{pages}");
            writeln!(lines, "{line}").expect("a text can grow");
        }
        fs::write(&self.details, lines).expect("the results can be written");
    }

    /// Prints the median of each case, with the lowest and the highest figures.
    pub fn report(&self, browsers: &[&str]) {
        let figures = self.figures.lock().unwrap();
        let mut cases: Vec<&str> = Vec::new();
        for figure in figures.iter() {
            if !cases.contains(&figure.case.as_str()) {
                cases.push(&figure.case);
            }
        }
        if cases.is_empty() {
            return;
        }
        println!("\n{}, details: {}", self.title, self.details.display());
        for (title, value) in [
            (
                "Private memory",
                (|figure| figure.private) as fn(&Figure) -> f64,
            ),
            ("Resident memory", |figure| figure.resident),
        ] {
            println!("\n| {title}, MB | {} |", browsers.join(" | "));
            println!("| --- |{}", " --- |".repeat(browsers.len()));
            for case in &cases {
                let cells = browsers.iter().map(|browser| {
                    let of_this =
                        |figure: &&Figure| figure.browser == *browser && figure.case == *case;
                    let figures: Vec<_> = figures.iter().filter(of_this).collect();
                    let mut pages: Vec<_> = figures.iter().map(|figure| figure.pages).collect();
                    pages.sort_unstable();
                    let pages = match (pages.first(), pages.last()) {
                        (Some(lowest), Some(highest)) if lowest < highest => {
                            format!(", {lowest} to {highest} pages alive")
                        }
                        (Some(pages), _) => format!(", {pages} alive"),
                        _ => String::new(),
                    };
                    summary(figures.into_iter().map(value).collect()) + &pages
                });
                println!("| {case} | {} |", cells.collect::<Vec<_>>().join(" | "));
            }
        }
    }
}

/// The median, with the lowest and the highest figures.
pub fn summary(mut figures: Vec<f64>) -> String {
    figures.sort_by(f64::total_cmp);
    let Some((lowest, highest)) = figures.first().zip(figures.last()) else {
        return "-".to_owned();
    };
    let median = figures[figures.len() / 2];
    format!("{median:.0} ({lowest:.0} to {highest:.0})")
}

/// What each process of the machine is for, read in its command line, and the free memory in megabytes:
/// a browser gives some back when the machine lacks it, and the figures would not count.
fn processes() -> (HashMap<u32, String>, usize) {
    let script = "(Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory; \
        Get-CimInstance Win32_Process | % { \"$($_.ProcessId)`t$($_.CommandLine)\" }";
    let output = Command::new("powershell")
        .args(["-NoProfile", "-Command", script])
        .output()
        .expect("PowerShell starts");
    let lines = String::from_utf8_lossy(&output.stdout);
    let known = lines.lines().filter_map(|line| {
        let (process, command) = line.split_once('\t')?;
        Some((process.parse().ok()?, role(command)))
    });
    let free = lines
        .lines()
        .next()
        .and_then(|line| line.trim().parse::<usize>().ok());
    (known.collect(), free.unwrap_or(0) / 1000)
}

fn role(command: &str) -> String {
    let after = |name: &str| {
        let value = command.split_once(name)?.1;
        Some(
            value
                .split([' ', '"'])
                .next()
                .unwrap_or_default()
                .to_owned(),
        )
    };
    let name = after("--utility-sub-type=").or_else(|| after("--type="));
    // The processes of Firefox end with their role.
    let last = || command.rsplit(' ').next().unwrap_or_default().to_owned();
    match name {
        Some(name) if command.contains("--extension-process") => format!("{name} (extension)"),
        Some(name) => name,
        None if command.contains("-contentproc") => last(),
        None if command.contains("brume.exe") => "brume.exe".to_owned(),
        None => "main".to_owned(),
    }
}
