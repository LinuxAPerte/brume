//! The questions, nearly all of the pages: what they ask, and what the user answers. `bars/questions.rs` draws them.
//!
//! A page chooses when a question appears and sometimes its words. So the site is always the one that Brume knows, and
//! what the page wrote stays in a box of its own. `Id::Accept` is one of the buttons that `guard` watches.

use serde::{Deserialize, Deserializer};
use serde_json::Value;

use crate::{
    art::{Icon, icons},
    bars::short,
    geometry::{Rect, Units},
    scene::Id,
    texts::Texts,
};

/// Where the letters are in a field of this area.
pub fn inside(field: Rect, units: Units) -> Rect {
    let (side, edge) = (units.pixels(8.0), 2 * units.cell);
    Rect::new(
        field.left + side,
        field.top + edge,
        field.right - side,
        field.bottom - edge,
    )
}

/// What `question_state` of `src/app/state.rs` writes.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
pub enum Question {
    Permission {
        id: u32,
        origin: String,
        permission: String,
    },
    /// A link belongs to another application, such as `mailto:`.
    Outside {
        id: u32,
        origin: Option<String>,
        application: Option<String>,
        #[serde(deserialize_with = "bounded")]
        address: String,
        without_proxy: bool,
    },
    Dialog {
        id: u32,
        dialog: Dialog,
        origin: Option<String>,
        #[serde(deserialize_with = "bounded")]
        message: String,
        /// What is in the field of `prompt` at first.
        #[serde(default, deserialize_with = "bounded")]
        text: String,
        can_silence: bool,
    },
    /// The site wants a name and a password.
    SignIn {
        id: u32,
        origin: String,
        /// The network can read what is sent.
        is_exposed: bool,
        refused: bool,
    },
    /// Brume itself asks: files are being received.
    Leaving {
        count: u64,
        #[serde(default)]
        texts: u64,
        /// It may be an extension that wants to leave.
        #[serde(default)]
        is_unasked: bool,
    },
    /// The page of the interface asks it.
    #[serde(other)]
    Other,
}

/// Letters of a text that a page wrote. Its lines are cut again each time that something moves.
const LONGEST: usize = 5_000;

fn bounded<'de, D: Deserializer<'de>>(source: D) -> Result<String, D::Error> {
    let mut text = String::deserialize(source)?;
    if let Some((end, _)) = text.char_indices().nth(LONGEST) {
        text.truncate(end);
        text.push('…');
    }
    Ok(text)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Dialog {
    Alert,
    Confirm,
    Prompt,
    /// The page has unsaved changes.
    Leave,
    /// The page to show again is the answer to a form: a payment would leave twice.
    Resend,
}

impl Question {
    /// Whether the bars ask it.
    pub const fn is_drawn(&self) -> bool {
        !matches!(self, Self::Other)
    }

    /// What is in its field at first, when it has one.
    pub fn text(&self) -> Option<&str> {
        match self {
            Self::Dialog {
                dialog: Dialog::Prompt,
                text,
                ..
            } => Some(text),
            Self::SignIn { .. } => Some(""),
            _ => None,
        }
    }

    /// What Enter answers at first: never something that gives.
    pub fn first(&self) -> Option<Id> {
        match self {
            Self::Dialog {
                dialog: Dialog::Alert | Dialog::Confirm,
                ..
            } => Some(Id::Agree),
            Self::Dialog {
                dialog: Dialog::Prompt,
                ..
            }
            | Self::SignIn { .. } => Some(Id::Written),
            Self::Dialog { .. } | Self::Outside { .. } | Self::Leaving { .. } => Some(Id::Refuse),
            Self::Permission { .. } | Self::Other => None,
        }
    }
}

/// The same for a part of the state that was not read.
pub fn draws_question(question: &Value) -> bool {
    Question::deserialize(question).is_ok_and(|question| question.is_drawn())
}

/// A field where the user writes.
pub struct Line {
    pub id: Id,
    pub name: String,
    /// The name is over the field: nothing else says what it is.
    pub has_label: bool,
}

pub struct Choice {
    pub id: Id,
    pub name: String,
    pub is_primary: bool,
}

/// What a question shows, from top to bottom.
#[derive(Default)]
pub struct Sheet {
    /// It hangs from the address, which names the same site.
    pub is_docked: bool,
    pub icon: Option<&'static Icon>,
    pub title: String,
    pub text: String,
    /// What the page wrote.
    pub written: String,
    pub warning: String,
    /// What was wrong with the last answer.
    pub fault: String,
    pub fields: Vec<Line>,
    pub check: Option<String>,
    pub choices: Vec<Choice>,
}

impl Sheet {
    /// What Tab goes through.
    pub fn stops(&self) -> Vec<Id> {
        let check = self.check.as_ref().map(|_| Id::Remember);
        let fields = self.fields.iter().map(|field| field.id);
        fields
            .chain(check)
            .chain(self.choices.iter().map(|choice| choice.id))
            .collect()
    }

    /// Everything, for the screen readers.
    pub fn said(&self) -> String {
        let all = [
            &self.title,
            &self.fault,
            &self.text,
            &self.written,
            &self.warning,
        ];
        let texts: Vec<&str> = all
            .into_iter()
            .map(String::as_str)
            .filter(|text| !text.is_empty())
            .collect();
        texts.join(" ")
    }
}

pub fn sheet(question: &Question, texts: Texts) -> Sheet {
    let choice = |id, name: &str, is_primary| Choice {
        id,
        name: texts.get(name),
        is_primary,
    };
    // The end of the name of a site says who it is: it is never cut.
    let of_site = |key: &str, origin: &str| texts.get(key).replace("{site}", short(origin));
    match question {
        Question::Permission {
            origin, permission, ..
        } => Sheet {
            is_docked: true,
            icon: Some(match permission.as_str() {
                "camera" => &icons::CAMERA,
                "microphone" => &icons::MICROPHONE,
                "location" => &icons::MAP_PIN,
                "notifications" => &icons::BELL,
                "clipboard" => &icons::COPY,
                _ => &icons::DOWNLOAD_SIMPLE,
            }),
            text: of_site(&format!("ask.{permission}"), origin),
            check: Some(texts.get("ask.remember")),
            choices: vec![
                choice(Id::Refuse, "ask.refuse", false),
                choice(Id::Accept, "ask.allow", false),
            ],
            ..Sheet::default()
        },
        Question::Outside {
            origin,
            application,
            address,
            without_proxy,
            ..
        } => Sheet {
            title: match application {
                Some(name) => texts.get("outside.title").replace("{application}", name),
                None => texts.get("outside.title-any"),
            },
            text: match origin {
                Some(origin) => of_site("outside.from", origin),
                None => texts.get("outside.from-page"),
            },
            written: address.clone(),
            warning: if *without_proxy {
                texts.get("outside.proxy")
            } else {
                String::new()
            },
            choices: vec![
                choice(Id::Refuse, "dialog.cancel", false),
                choice(Id::Accept, "outside.open", false),
            ],
            ..Sheet::default()
        },
        Question::Dialog {
            dialog: Dialog::Leave,
            ..
        } => Sheet {
            title: texts.get("dialog.leave-title"),
            text: texts.get("dialog.leave-text"),
            choices: vec![
                choice(Id::Agree, "dialog.leave", false),
                choice(Id::Refuse, "dialog.stay", true),
            ],
            ..Sheet::default()
        },
        Question::Dialog {
            dialog: Dialog::Resend,
            origin,
            ..
        } => Sheet {
            title: texts.get("dialog.resend-title"),
            text: of_site("dialog.resend-text", origin.as_deref().unwrap_or_default()),
            choices: vec![
                choice(Id::Refuse, "dialog.cancel", false),
                choice(Id::Accept, "dialog.resend", false),
            ],
            ..Sheet::default()
        },
        Question::Dialog {
            dialog,
            origin,
            message,
            can_silence,
            ..
        } => {
            let mut choices = vec![choice(Id::Agree, "dialog.accept", true)];
            if *dialog != Dialog::Alert {
                choices.insert(0, choice(Id::Refuse, "dialog.cancel", false));
            }
            let title = match origin {
                Some(origin) => of_site("dialog.from", origin),
                None => texts.get("dialog.from-page"),
            };
            let asked = if message.is_empty() { &title } else { message };
            let field = (*dialog == Dialog::Prompt).then(|| Line {
                id: Id::Written,
                name: asked.clone(),
                has_label: false,
            });
            Sheet {
                fields: field.into_iter().collect(),
                title,
                written: message.clone(),
                check: can_silence.then(|| texts.get("dialog.silence")),
                choices,
                ..Sheet::default()
            }
        }
        Question::SignIn {
            origin,
            is_exposed,
            refused,
            ..
        } => {
            let line = |id, name: &str| Line {
                id,
                name: texts.get(name),
                has_label: true,
            };
            let said = |is_said: bool, name: &str| {
                if is_said {
                    texts.get(name)
                } else {
                    String::new()
                }
            };
            Sheet {
                // The whole origin: a password for an address without HTTPS is not the same.
                title: texts.get("sign-in.title").replace("{site}", origin),
                fault: said(*refused, "sign-in.refused"),
                icon: is_exposed.then_some(&icons::LOCK_SIMPLE_OPEN),
                text: said(*is_exposed, "sign-in.insecure"),
                fields: vec![
                    line(Id::Written, "sign-in.user"),
                    line(Id::Password, "sign-in.password"),
                ],
                choices: vec![
                    choice(Id::Refuse, "cancel", false),
                    choice(Id::Agree, "sign-in.accept", true),
                ],
                ..Sheet::default()
            }
        }
        &Question::Leaving {
            count,
            texts: typed,
            is_unasked,
        } => Sheet {
            title: texts.get("leaving.title"),
            text: [
                ("leaving.unasked", u64::from(is_unasked)),
                ("leaving.text", count),
                ("leaving.typed", typed),
            ]
            .into_iter()
            .filter(|&(_, count)| count > 0)
            .map(|(key, count)| texts.count(key, count))
            .collect::<Vec<_>>()
            .join(" "),
            choices: vec![
                choice(Id::Agree, "leaving.leave", false),
                Choice {
                    id: Id::Refuse,
                    name: match count {
                        0 if typed == 0 => texts.get("leaving.remain"),
                        0 => texts.get("leaving.write"),
                        _ => texts.count("leaving.stay", count),
                    },
                    is_primary: true,
                },
            ],
            ..Sheet::default()
        },
        Question::Other => Sheet::default(),
    }
}
