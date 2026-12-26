//! What VirusTotal answers about a file. The requests themselves leave from the engine, like those of the
//! pages, so that the proxy of the Mullvad mode applies to them.

use serde::Deserialize;

use crate::platform::clock;

pub const FILES: &str = "https://www.virustotal.com/api/v3/files";
/// Above this size, another way of sending the file is needed.
pub const MAX_SIZE: u64 = 32_000_000;

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
#[serde(
    tag = "state",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
pub enum Analysis {
    /// The number of the request is only for us.
    Asking {
        #[serde(skip)]
        request: u32,
    },
    Sending {
        #[serde(skip)]
        request: u32,
    },
    Sent,
    /// VirusTotal knows the file, but no antivirus has answered yet.
    Unfinished,
    Report {
        /// Antiviruses that find the file malicious or suspicious.
        flagged: u32,
        /// Those that gave an answer.
        engines: u32,
        /// In seconds since 1970.
        date: Option<i64>,
        /// The same on the clock of the user.
        local_date: Option<i64>,
    },
    Unknown {
        can_send: bool,
    },
    Failed {
        reason: Reason,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Reason {
    Offline,
    Key,
    /// VirusTotal counts the requests too, and those of other programs with the same key.
    Quota,
    Minute,
    Day,
    /// The file is no longer the one that was described.
    Changed,
    Unexpected,
}

impl From<Reason> for Analysis {
    fn from(reason: Reason) -> Self {
        Self::Failed { reason }
    }
}

/// Status of a request that got no answer.
const NO_ANSWER: u16 = 0;

fn refusal(status: u16) -> Reason {
    match status {
        NO_ANSWER => Reason::Offline,
        401 | 403 => Reason::Key,
        429 => Reason::Quota,
        _ => Reason::Unexpected,
    }
}

/// Reads the answer to the search of a file.
pub fn read_report(status: u16, text: &str, can_send: bool) -> Analysis {
    #[derive(Deserialize)]
    struct Answer {
        data: Data,
    }
    #[derive(Deserialize)]
    struct Data {
        attributes: Attributes,
    }
    #[derive(Deserialize)]
    struct Attributes {
        last_analysis_stats: Option<Counts>,
        last_analysis_date: Option<i64>,
    }
    /// The other counters are those of the antiviruses that did not answer.
    #[derive(Deserialize)]
    struct Counts {
        malicious: u32,
        suspicious: u32,
        undetected: u32,
        harmless: u32,
    }

    match status {
        200 => {}
        404 => return Analysis::Unknown { can_send },
        _ => return refusal(status).into(),
    }
    let Ok(Answer { data }) = serde_json::from_str(text) else {
        return Reason::Unexpected.into();
    };
    let Some(counts) = data.attributes.last_analysis_stats else {
        return Analysis::Unfinished;
    };
    let flagged = counts.malicious.saturating_add(counts.suspicious);
    let quiet = counts.undetected.saturating_add(counts.harmless);
    match flagged.saturating_add(quiet) {
        0 => Analysis::Unfinished,
        engines => Analysis::Report {
            flagged,
            engines,
            date: data.attributes.last_analysis_date,
            local_date: (data.attributes.last_analysis_date).map(clock::on_the_wall),
        },
    }
}

/// Reads the answer to a file that was sent.
pub fn read_receipt(status: u16) -> Analysis {
    match status {
        200 => Analysis::Sent,
        _ => refusal(status).into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(stats: &str) -> Analysis {
        let text = format!(
            r#"{{"data":{{"id":"x","attributes":{{"last_analysis_date":1700000000{stats}}}}}}}"#
        );
        read_report(200, &text, true)
    }

    #[test]
    fn counts_the_antiviruses_that_answered() {
        let stats = r#","last_analysis_stats":{"malicious":60,"suspicious":2,"undetected":7,
            "harmless":1,"timeout":3,"confirmed-timeout":1,"failure":2,"type-unsupported":5}"#;
        let expected = Analysis::Report {
            flagged: 62,
            engines: 70,
            date: Some(1_700_000_000),
            local_date: Some(clock::on_the_wall(1_700_000_000)),
        };
        assert_eq!(report(stats), expected);
    }

    #[test]
    fn no_answer_of_an_antivirus_is_not_an_absence_of_detection() {
        let silent = r#","last_analysis_stats":{"malicious":0,"suspicious":0,"undetected":0,
            "harmless":0,"timeout":70}"#;
        assert_eq!(report(silent), Analysis::Unfinished);
        assert_eq!(report(""), Analysis::Unfinished);
    }

    #[test]
    fn an_answer_that_is_not_understood_says_nothing_of_the_file() {
        let unexpected = Reason::Unexpected.into();
        for text in ["", "{}", "<html>", r#"{"data":{"attributes":[]}}"#] {
            assert_eq!(read_report(200, text, true), unexpected, "{text}");
        }
        assert_eq!(
            report(r#","last_analysis_stats":{"malicious":-1}"#),
            unexpected
        );
        assert_eq!(read_report(500, "", true), unexpected);
    }

    #[test]
    fn each_refusal_has_its_reason() {
        for (status, reason) in [
            (0, Reason::Offline),
            (401, Reason::Key),
            (429, Reason::Quota),
        ] {
            assert_eq!(read_report(status, "", true), reason.into());
            assert_eq!(read_receipt(status), reason.into());
        }
        let unknown = Analysis::Unknown { can_send: false };
        assert_eq!(read_report(404, "", false), unknown);
        assert_eq!(read_receipt(200), Analysis::Sent);
    }
}
