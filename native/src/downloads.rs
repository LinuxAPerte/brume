//! The files received during this session: what the panel says of each one, and what its buttons ask. `ui/downloads.js`
//! says the same in the web interface. `bars/downloads.rs` draws it, and `list` gives it the keyboard.

use serde_json::{Value, json};

use crate::{
    art::{Icon, icons},
    state::Download,
    texts::Texts,
};

/// What a button of a line does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Action {
    Open,
    Reveal,
    Pause,
    Resume,
    Retry,
    Cancel,
    Forget,
    /// What is known of a program, under its line. See `file`.
    Details,
    CopyHash,
    /// Asks VirusTotal.
    Look,
    Report,
    AskToShare,
    LeaveSharing,
    Share,
    /// The question of the sandbox.
    Sandbox,
    Network,
    LeaveSandbox,
    OpenSandbox,
    Keep,
    Delete,
}

impl Action {
    fn text(self) -> &'static str {
        match self {
            Self::Open => "download.open",
            Self::Reveal => "download.reveal",
            Self::Pause => "download.pause",
            Self::Resume => "download.resume",
            Self::Retry => "download.retry",
            Self::Cancel => "download.cancel",
            Self::Forget => "download.forget",
            Self::Details => "file.details",
            Self::CopyHash => "file.copy-sha256",
            Self::Look => "analysis.look",
            Self::Report => "analysis.report",
            Self::AskToShare => "analysis.send",
            Self::LeaveSharing => "cancel",
            Self::Share => "analysis.share",
            Self::Sandbox => "sandbox.choose",
            Self::Network => "sandbox.network",
            Self::LeaveSandbox => "sandbox.cancel",
            Self::OpenSandbox => "sandbox.open",
            Self::Keep => "download.keep",
            Self::Delete => "download.delete",
        }
    }

    /// Of the small buttons of a line.
    pub fn icon(self) -> &'static Icon {
        match self {
            Self::Open | Self::Reveal => &icons::FOLDER,
            Self::Pause => &icons::PAUSE,
            Self::Resume => &icons::PLAY,
            Self::Retry => &icons::ARROW_CLOCKWISE,
            Self::CopyHash => &icons::COPY,
            Self::Details => &icons::FILE_MAGNIFYING_GLASS,
            _ => &icons::X,
        }
    }

    pub fn name(self, texts: Texts) -> String {
        texts.get(self.text())
    }

    /// What Brume is asked to do with the file by the buttons of its line.
    pub fn command(self, id: u32) -> Option<Value> {
        let action = match self {
            Self::Open => "open",
            Self::Reveal => "reveal",
            Self::Pause => "pause",
            Self::Resume => "resume",
            Self::Retry => "retry",
            Self::Cancel => "cancel",
            Self::Forget => "forget",
            _ => return None,
        };
        Some(json!({ "cmd": "download", "id": id, "action": action }))
    }
}

/// A line of the list.
#[derive(Debug)]
pub struct Row {
    pub icon: &'static Icon,
    pub detail: String,
    /// The user has to do something, or lost the file.
    pub needs_care: bool,
    /// Nobody knows whether the file is whole.
    pub is_unsure: bool,
    /// What a click on the name does.
    pub main: Option<Action>,
    pub controls: Vec<Action>,
    /// What is received, from 0 to 1. The inner value is `None` when nobody knows how much is left.
    pub progress: Option<Option<f64>>,
}

/// The files that were lost on their way.
pub fn failures(downloads: &[Download]) -> impl Iterator<Item = u32> {
    let is_lost = |item: &&Download| matches!(item.state.as_str(), "failed" | "disk-error");
    downloads.iter().filter(is_lost).map(|item| item.id)
}

/// Whether the list can be emptied: leaving a file that is not finished would lose it.
pub fn can_forget_all(downloads: &[Download]) -> bool {
    let is_unfinished = |state: &str| matches!(state, "running" | "paused" | "dangerous" | "held");
    downloads.iter().any(|item| !is_unfinished(&item.state))
}

pub fn row(item: &Download, texts: Texts) -> Row {
    let is_done = item.state == "done";
    let is_unsure = is_done && !item.is_end_known;
    let needs_care = matches!(
        item.state.as_str(),
        "dangerous" | "held" | "failed" | "disk-error"
    );
    let is_active = matches!(item.state.as_str(), "running" | "paused");
    Row {
        icon: if needs_care || is_unsure {
            &icons::WARNING
        } else if is_done && !item.can_harm {
            &icons::CHECK
        } else if item.state == "deleted" {
            &icons::TRASH
        } else {
            // A tick next to a program would look like an approval.
            &icons::FILE
        },
        detail: detail(item, texts),
        needs_care,
        is_unsure,
        main: is_done.then_some(if item.can_harm {
            Action::Reveal
        } else {
            Action::Open
        }),
        controls: controls(item, texts.is_linux),
        progress: is_active.then(|| {
            let total = item.total.filter(|&total| total > 0.0);
            total.map(|total| (item.received / total).clamp(0.0, 1.0))
        }),
    }
}

fn detail(item: &Download, texts: Texts) -> String {
    let received = size(item.received, texts);
    let host = item.host.as_deref().unwrap_or_default();
    let amount = match item.total.filter(|&total| total > 0.0) {
        Some(total) => texts
            .get("download.amount")
            .replace("{received}", &received)
            .replace("{total}", &size(total, texts)),
        None => received.clone(),
    };
    match item.state.as_str() {
        "running" => format!("{amount} · {}", host),
        "paused" => format!("{} · {amount}", texts.get("download.paused")),
        "done" if item.is_end_known => format!("{received} · {}", host),
        "done" => texts
            .get("download.unsure")
            .replace("{received}", &received),
        "dangerous" if item.is_moving => texts.get("download.keeping"),
        // It may be gone, and not set aside.
        "dangerous"
            if item
                .inspection
                .as_ref()
                .is_some_and(|it| it.state == "failed") =>
        {
            texts.get("download.unreadable")
        }
        state => texts.get(&format!("download.{state}")),
    }
}

fn controls(item: &Download, is_linux: bool) -> Vec<Action> {
    let again = || {
        if item.can_resume {
            Some(Action::Resume)
        } else {
            item.can_retry.then_some(Action::Retry)
        }
    };
    let (first, second, last) = match item.state.as_str() {
        // The engine of Linux cannot stop a download for a while.
        "running" => ((!is_linux).then_some(Action::Pause), None, Action::Cancel),
        "paused" => (Some(Action::Resume), None, Action::Cancel),
        // Under its line, `file` asks what to do with it.
        "dangerous" => return Vec::new(),
        "held" => (
            item.can_retry.then_some(Action::Retry),
            None,
            Action::Cancel,
        ),
        "done" => (
            item.can_harm.then_some(Action::Details),
            Some(Action::Reveal),
            Action::Forget,
        ),
        _ => (again(), None, Action::Forget),
    };
    first.into_iter().chain(second).chain([last]).collect()
}

/// A number of bytes, with one digit after the point under ten.
pub fn size(bytes: f64, texts: Texts) -> String {
    let units = if texts.is_french {
        ["o", "Ko", "Mo", "Go", "To"]
    } else {
        ["B", "KB", "MB", "GB", "TB"]
    };
    let (mut rank, mut value) = (0, bytes);
    while value >= 1000.0 && rank < units.len() - 1 {
        value /= 1024.0;
        rank += 1;
    }
    let has_part = rank > 0 && value < 10.0;
    let rounded = if has_part {
        (value * 10.0).round() / 10.0
    } else {
        value.round()
    };
    let mut shown = texts.number(rounded as u64);
    let part = ((rounded.fract()) * 10.0).round() as u64;
    if part > 0 {
        shown.push(if texts.is_french { ',' } else { '.' });
        shown.push_str(&part.to_string());
    }
    format!("{shown}\u{a0}{}", units[rank])
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRANCE: Texts = Texts {
        is_french: true,
        is_linux: false,
    };

    fn item(state: &str) -> Download {
        Download {
            state: state.to_owned(),
            host: Some("sea.test".to_owned()),
            received: 1_572_864.0,
            total: Some(12_582_912.0),
            is_end_known: true,
            ..Download::default()
        }
    }

    #[test]
    fn sizes_are_those_of_the_web_interface() {
        for (bytes, french, english) in [
            (0.0, "0\u{a0}o", "0\u{a0}B"),
            (999.0, "999\u{a0}o", "999\u{a0}B"),
            (1000.0, "1\u{a0}Ko", "1\u{a0}KB"),
            (1_572_864.0, "1,5\u{a0}Mo", "1.5\u{a0}MB"),
            (12_582_912.0, "12\u{a0}Mo", "12\u{a0}MB"),
            (5.0e15, "4\u{202f}547\u{a0}To", "4,547\u{a0}TB"),
        ] {
            assert_eq!(size(bytes, FRANCE), french);
            assert_eq!(size(bytes, Texts::default()), english);
        }
    }

    #[test]
    fn a_running_file_says_how_much_is_left_and_can_wait() {
        let running = row(&item("running"), FRANCE);
        assert_eq!(running.detail, "1,5\u{a0}Mo sur 12\u{a0}Mo · sea.test");
        assert_eq!(running.controls, [Action::Pause, Action::Cancel]);
        assert_eq!(running.progress, Some(Some(0.125)));
        let linux = Texts {
            is_linux: true,
            ..FRANCE
        };
        assert_eq!(row(&item("running"), linux).controls, [Action::Cancel]);
        let unknown = Download {
            total: None,
            ..item("running")
        };
        assert_eq!(row(&unknown, FRANCE).progress, Some(None));
    }

    /// A click on the name of a program must not start it, and no tick says that it is safe.
    #[test]
    fn a_program_is_shown_and_never_opened() {
        let text = row(&item("done"), FRANCE);
        assert_eq!(text.main, Some(Action::Open));
        assert_eq!(text.icon, &icons::CHECK);
        let program = Download {
            can_harm: true,
            ..item("done")
        };
        let program = row(&program, FRANCE);
        assert_eq!(program.main, Some(Action::Reveal));
        assert_eq!(program.icon, &icons::FILE);
        assert_eq!(
            program.controls,
            [Action::Details, Action::Reveal, Action::Forget]
        );
    }

    #[test]
    fn a_file_cut_short_never_looks_received() {
        let short = Download {
            is_end_known: false,
            ..item("done")
        };
        let short = row(&short, FRANCE);
        assert!(short.is_unsure && short.detail.contains("impossible de vérifier"));
        assert_eq!(short.icon, &icons::WARNING);
        let failed = row(&item("failed"), FRANCE);
        assert!(failed.needs_care && failed.main.is_none());
    }

    /// What to do with such a file is asked under its line, with all that is known of it.
    #[test]
    fn a_dangerous_file_is_never_kept_from_its_line() {
        let dangerous = item("dangerous");
        let waiting = row(&dangerous, FRANCE);
        assert!(waiting.main.is_none() && waiting.controls.is_empty());
        let gone = Download {
            inspection: Some(crate::state::Inspection {
                state: "failed".to_owned(),
                ..crate::state::Inspection::default()
            }),
            ..dangerous.clone()
        };
        assert_ne!(row(&gone, FRANCE).detail, waiting.detail);
        assert!(!can_forget_all(&[dangerous, item("held"), item("running")]));
        assert!(can_forget_all(&[item("running"), item("failed")]));
    }
}
