//! Resource types, as sets of bits.

/// Names used by the engine. The position of a name is its bit.
const NAMES: [&str; 15] = [
    "main_frame",
    "sub_frame",
    "stylesheet",
    "script",
    "image",
    "font",
    "object",
    "xmlhttprequest",
    "ping",
    "csp_report",
    "media",
    "websocket",
    "webtransport",
    "webbundle",
    "other",
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Types(u16);

impl Types {
    pub const NONE: Types = Types(0);
    pub const MAIN_FRAME: Types = Types(1);
    pub const SUB_FRAME: Types = Types(1 << 1);
    pub const XHR: Types = Types(1 << 7);
    /// Every type known by the engine.
    pub const ALL: Types = Types((1 << NAMES.len()) - 1);
    /// Kinds that no rule can target: new tabs and inline content.
    pub const UNTRANSLATABLE: Types = Types(1 << 15);

    /// The type named by a filter option.
    pub fn from_option(name: &str) -> Option<Types> {
        let name = match name {
            "document" | "doc" => "main_frame",
            "subdocument" | "frame" => "sub_frame",
            "css" => "stylesheet",
            "xhr" => "xmlhttprequest",
            "beacon" => "ping",
            "object-subrequest" => "object",
            "all" => return Some(Self::ALL.with(Self::UNTRANSLATABLE)),
            "popup" | "popunder" | "inline-script" | "inline-font" | "webrtc" => {
                return Some(Self::UNTRANSLATABLE);
            }
            "script" | "image" | "stylesheet" | "xmlhttprequest" | "font" | "media" | "object"
            | "websocket" | "ping" | "other" => name,
            _ => return None,
        };
        let bit = NAMES.iter().position(|known| *known == name)?;
        Some(Types(1 << bit))
    }

    pub fn with(self, other: Types) -> Types {
        Types(self.0 | other.0)
    }

    pub fn without(self, other: Types) -> Types {
        Types(self.0 & !other.0)
    }

    pub fn contains(self, other: Types) -> bool {
        self.0 & other.0 == other.0
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn names(self) -> Vec<&'static str> {
        NAMES
            .iter()
            .enumerate()
            .filter(|(bit, _)| self.0 & (1 << bit) != 0)
            .map(|(_, name)| *name)
            .collect()
    }
}
