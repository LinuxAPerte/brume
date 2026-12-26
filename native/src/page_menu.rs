//! The menu of a right click in a page. The engine gives its own commands, by their names.

use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    art::{Icon, icons},
    menu::{Item, Line},
    texts::Texts,
};

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Target {
    pub x: f64,
    pub y: f64,
    pub link: Option<String>,
    pub image: Option<String>,
    /// The engine of Linux only tells that there is one: it is then empty.
    pub selection: Option<String>,
    pub editable: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Known {
    pub name: String,
    pub command: i32,
    pub enabled: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PageMenu {
    pub target: Target,
    pub opens_link: bool,
    pub opens_image: bool,
    pub items: Vec<Known>,
    /// Opened on the page, and not on a field of the interface.
    pub in_page: bool,
}

type Group = &'static [(&'static str, &'static Icon)];

const LINK: Group = &[("saveLinkAs", &icons::DOWNLOAD_SIMPLE)];
const IMAGE: Group = &[
    ("copyImage", &icons::COPY),
    ("copyImageLocation", &icons::LINK),
    ("saveImageAs", &icons::DOWNLOAD_SIMPLE),
];
const MEDIA: Group = &[
    ("saveMediaAs", &icons::DOWNLOAD_SIMPLE),
    ("copyLinkToMedia", &icons::LINK),
    ("pictureInPicture", &icons::PICTURE_IN_PICTURE),
];
const EDIT: Group = &[
    ("undo", &icons::ARROW_U_UP_LEFT),
    ("redo", &icons::ARROW_U_UP_RIGHT),
    ("cut", &icons::SCISSORS),
    ("copy", &icons::COPY),
    ("paste", &icons::CLIPBOARD),
    ("selectAll", &icons::SELECTION_ALL),
];
const TEXT: Group = &[("copy", &icons::COPY)];
const PAGE: Group = &[
    ("back", &icons::ARROW_LEFT),
    ("forward", &icons::ARROW_RIGHT),
    ("reload", &icons::ARROW_CLOCKWISE),
    ("saveAs", &icons::DOWNLOAD_SIMPLE),
    ("print", &icons::PRINTER),
];

/// Characters of the selection that the menu shows.
const SHOWN: usize = 24;

pub fn lines(menu: &PageMenu, texts: Texts) -> Vec<Line> {
    let target = &menu.target;
    let selection = target.selection.as_deref().unwrap_or_default();
    let item = |label: String, icon, command: Value| {
        Line::Item(Item {
            label,
            icon,
            keys: String::new(),
            is_disabled: false,
            command,
        })
    };
    let engine = |group: Group| {
        let find = |name: &str| menu.items.iter().find(|known| known.name == name);
        let known = group
            .iter()
            .filter_map(move |&(name, icon)| Some((find(name)?, icon)));
        known.map(|(known, icon)| {
            Line::Item(Item {
                label: texts.get(&format!("command.{}", known.name)),
                icon,
                keys: String::new(),
                is_disabled: !known.enabled,
                command: json!({ "cmd": "menu", "command": known.command }),
            })
        })
    };
    let open = |image: bool, background: bool| json!({ "cmd": "open-from-menu", "image": image, "background": background });

    let mut lines = Vec::new();
    if target.link.is_some() {
        if menu.opens_link {
            let label = texts.get("menu.open-link");
            lines.push(item(label, &icons::PLUS, open(false, false)));
            let label = texts.get("menu.open-link-behind");
            lines.push(item(label, &icons::PAGE_BEHIND, open(false, true)));
            if texts.is_linux {
                let command = json!({ "cmd": "bubble-from-menu" });
                lines.push(item(texts.get("action.bubble"), &icons::BUBBLE, command));
            }
        }
        let command = json!({ "cmd": "copy-from-menu" });
        lines.push(item(texts.get("menu.copy-link"), &icons::LINK, command));
        lines.extend(engine(LINK));
        lines.push(Line::Rule);
    }
    if target.image.is_some() {
        if menu.opens_image {
            let label = texts.get("menu.open-image");
            lines.push(item(label, &icons::IMAGE, open(true, false)));
        }
        lines.extend(engine(IMAGE));
        lines.push(Line::Rule);
    }
    lines.extend(engine(MEDIA));
    lines.push(Line::Rule);
    if target.editable {
        lines.extend(engine(EDIT));
    } else if target.selection.is_some() {
        lines.extend(engine(TEXT));
    }
    let words = selection.trim();
    if !words.is_empty() {
        let label = texts
            .get("menu.search")
            .replace("{text}", &shortened(words));
        let command = json!({ "cmd": "search", "text": words });
        lines.push(item(label, &icons::MAGNIFYING_GLASS, command));
        lines.push(Line::Rule);
    }
    if target.link.is_none()
        && target.image.is_none()
        && target.selection.is_none()
        && !target.editable
    {
        lines.extend(engine(PAGE));
    }
    clean(lines)
}

/// The words of a page are on one line, whatever they are.
fn shortened(words: &str) -> String {
    let plain = |letter: char| if letter.is_control() { ' ' } else { letter };
    if words.chars().count() <= SHOWN {
        return words.chars().map(plain).collect();
    }
    let start: String = words.chars().take(SHOWN).map(plain).collect();
    format!("{}…", start.trim_end())
}

/// Leaves the rules that are between two lines.
fn clean(lines: Vec<Line>) -> Vec<Line> {
    let mut kept: Vec<Line> = Vec::new();
    for line in lines {
        let is_after_rule = kept.last().is_none_or(|last| matches!(last, Line::Rule));
        if !(is_after_rule && matches!(line, Line::Rule)) {
            kept.push(line);
        }
    }
    if matches!(kept.last(), Some(Line::Rule)) {
        kept.pop();
    }
    kept
}
