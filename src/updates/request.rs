//! What is asked of the engine, and what it answers.

use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;

use super::{Trouble, receiving::Receiving, release::Release};

/// One request for the engine.
#[derive(Debug, PartialEq, serde::Serialize, Deserialize)]
pub struct Fetch {
    pub id: u32,
    pub address: String,
    /// Longest answer, in bytes.
    pub limit: u64,
}

/// What the engine answers to a [`Fetch`].
#[derive(Debug, Deserialize)]
pub struct Fetched {
    pub id: u32,
    #[serde(flatten)]
    pub news: News,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum News {
    /// The site sends the request to this other address, where it has not gone.
    Moved(String),
    /// The next bytes, in base64.
    Piece(String),
    /// The status of the answer, or 0 when it did not come whole.
    Ended(u16),
}

/// What an answer is for.
pub enum Wanted {
    List,
    Manifest(Release),
    Signature(Release, String),
    Setup(Receiving),
}

/// The one that waits for its answer.
pub struct Request {
    pub id: u32,
    pub wanted: Wanted,
    /// How many other addresses may still be given.
    pub moves: u32,
    pub limit: u64,
    /// What came, unless it is an installer.
    pub text: Vec<u8>,
}

impl Request {
    pub fn receive(&mut self, piece: &str) -> Result<(), Trouble> {
        let piece = STANDARD.decode(piece).map_err(|_| Trouble::Unexpected)?;
        if let Wanted::Setup(setup) = &mut self.wanted {
            return setup.receive(&piece);
        }
        if (self.text.len() + piece.len()) as u64 > self.limit {
            return Err(Trouble::Unexpected);
        }
        self.text.extend(piece);
        Ok(())
    }
}
