//! What the hidden page sends.

use serde::Deserialize;

use super::Article;
use crate::{privacy::sealed::Typed, updates::Fetched};

#[derive(Debug, Deserialize)]
#[serde(tag = "event", rename_all = "kebab-case")]
pub enum Message {
    Ready,
    Configured,
    Tabs {
        ids: Vec<i64>,
    },
    List {
        name: String,
        text: String,
    },
    Updated {
        failed: usize,
    },
    Blocked {
        requests: Vec<Blocked>,
    },
    Elements {
        tab: i64,
        frame: i64,
        address: String,
        /// A number that this document chose.
        document: u32,
        classes: Vec<String>,
        ids: Vec<String>,
        /// The document has just started.
        #[serde(rename = "isNew")]
        is_new: bool,
    },
    /// Whether the page that has just loaded has an article.
    Readable {
        tab: i64,
        #[serde(rename = "isReadable")]
        is_readable: bool,
    },
    /// Answer to `read`.
    Article {
        tab: i64,
        turn: u32,
        article: Option<Article>,
    },
    /// Answer to `are_you_there`.
    Alive,
    /// Answer to `draw`, in the same order.
    Pictures {
        tab: i64,
        turn: u32,
        pictures: Vec<Option<String>>,
    },
    /// Answer to `look_at`.
    Seen(Seen),
    /// The page cannot be asked anything.
    Unseen {
        tab: i64,
        turn: u32,
    },
    /// What waits in the fields of a frame.
    Typed {
        tab: i64,
        #[serde(flatten)]
        frame: TypedFrame,
    },
    /// The user did something in a frame, or wrote something in it.
    Worked {
        tab: i64,
        frame: i64,
        #[serde(rename = "isWritten")]
        is_written: bool,
    },
    Link(Link),
    /// A button on the side of the mouse.
    Side {
        tab: i64,
        #[serde(rename = "isBack")]
        is_back: bool,
    },
    /// The user sent what they typed, at this time in milliseconds.
    Sent {
        tab: i64,
        frame: i64,
        at: i64,
        /// With a password.
        #[serde(rename = "isSignIn")]
        is_sign_in: bool,
    },
    /// Answer to `read_fields`, with the frames that are still there.
    Fields {
        id: u32,
        tab: i64,
        frames: Vec<TypedFrame>,
    },
    /// Answer to a request of `updates`.
    Fetched(Fetched),
    /// Answer to `ask`. The status is 0 when there is none.
    Answer {
        id: u32,
        status: u16,
        text: String,
    },
    Error {
        op: String,
        text: String,
    },
}

/// The user opened a link in a tab.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Link {
    pub tab: i64,
    pub address: String,
    pub text: String,
    /// Site of the frame that holds it, empty when it is not known. Not given when it is the page itself.
    pub from: Option<String>,
    #[serde(default)]
    pub is_in_front: bool,
}

/// What would be lost if a page was stopped now.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Seen {
    pub tab: i64,
    /// Given with the question.
    pub turn: u32,
    /// A sound, a video or a call goes on, or the user has filled a field.
    pub is_busy: bool,
    /// A text of the user is still in a field.
    pub is_typed: bool,
    /// The page has a drawing made by its scripts, or a film that could not go on.
    pub draws: bool,
    /// Milliseconds since the user last touched the page.
    pub quiet: f64,
    /// The page holds something that would not come back with it.
    pub is_unique: bool,
    /// The page still has a link with the one that opened it.
    pub has_opener: bool,
    /// Place of the user in the page.
    pub x: f64,
    pub y: f64,
    /// What the site keeps for this tab only, as JSON, unless it is too long.
    pub storage: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct Blocked {
    pub tab: i64,
    pub rule: usize,
    pub address: String,
    /// The page itself was blocked, not one of its parts.
    pub page: bool,
}

#[derive(Debug, Deserialize)]
pub struct TypedFrame {
    pub frame: i64,
    /// Host of the page in the frame.
    pub site: String,
    pub typed: Vec<Typed>,
    /// The user went into one of its fields.
    #[serde(default)]
    pub used: bool,
}
