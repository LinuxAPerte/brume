//! Options given after `--`.

use std::{env, path::PathBuf};

pub struct Options {
    pub rounds: usize,
    /// Rounds made at the same time.
    pub at_once: usize,
    /// Names of the browsers to measure, or all of them.
    only: Option<String>,
    /// `video`, `youtube`, `tabs`, `background` or `return`, or all of them.
    case: Option<String>,
    /// Moments when ten tabs are measured, in minutes after the last one was opened.
    pub minutes: Vec<u64>,
    /// Build of Brume to measure, instead of the one of this folder.
    pub brume: Option<PathBuf>,
    /// Accepts the cookies of the sites that ask, in the case `tabs`.
    pub consent: bool,
    /// Older build of Brume to measure too.
    pub before: Option<PathBuf>,
    /// Times given to `--sleep-after` of Brume, and not of the older build. Not the ordinary ones.
    pub sleep_after: Option<String>,
    /// Seconds during which a page is hidden before the user comes back to it.
    pub hidden: u64,
    /// File that receives the memory of each process.
    pub output: PathBuf,
}

impl Options {
    pub fn read() -> Self {
        let value = |name: &str| {
            let mut arguments = env::args().skip_while(|argument| argument != name);
            arguments.nth(1)
        };
        let number = |name: &str, usual| {
            value(name).map_or(usual, |number| number.parse().expect("a number"))
        };
        let program =
            |name: &str| value(name).map(|path| std::path::absolute(path).expect("a path"));
        Self {
            rounds: number("--rounds", 3) as usize,
            at_once: number("--at-once", 1).max(1) as usize,
            only: value("--only"),
            case: value("--case"),
            minutes: value("--minutes")
                .unwrap_or_else(|| "1,7".to_owned())
                .split(',')
                .map(|minutes| minutes.parse().expect("minutes"))
                .collect(),
            brume: program("--brume"),
            consent: env::args().any(|argument| argument == "--consent"),
            before: program("--before"),
            sleep_after: value("--sleep-after"),
            hidden: number("--hidden", 150),
            output: value("--output")
                .map_or_else(|| env!("CARGO_TARGET_TMPDIR").into(), PathBuf::from),
        }
    }

    pub fn wants(&self, browser: &str) -> bool {
        let listed = |only: &String| only.split(',').any(|name| name == browser);
        self.only.as_ref().is_none_or(listed)
    }

    pub fn wants_case(&self, case: &str) -> bool {
        self.case.as_ref().is_none_or(|only| only == case)
    }
}
