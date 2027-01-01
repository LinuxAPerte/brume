//! What the address bar offers while the user types: the text itself, the open tabs, the bookmarks and the pages
//! imported from another browser. The palette finds in the same way. The same choice as `ui/suggest.js`.

use std::ops::Range;

use icu_normalizer::DecomposingNormalizerBorrowed;
use icu_properties::props::{GeneralCategory, GeneralCategoryGroup};
use serde_json::{Value, json};

use crate::{
    art::{Icon, icons},
    bars::short,
    state::{Bookmark, Closed, Kind, State, Tab},
    texts::Texts,
    typing::Typing,
};

/// What is in front of a line.
#[derive(Debug, Clone, Copy)]
pub enum Sign<'a> {
    Icon(&'static Icon),
    Tab(&'a Tab),
    Bookmark(&'a Bookmark),
    Closed(&'a Closed),
    /// The colour of a group of tabs.
    Group(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Run {
    /// Opens an address, or searches for a text.
    Open(String),
    SelectTab(u32),
    /// Unfolds a group of tabs, and shows one of them.
    OpenGroup(u32),
    /// Something that Brume does, in the words of the web interface.
    Command(Value),
}

pub struct Found<'a> {
    pub sign: Sign<'a>,
    pub title: String,
    pub detail: String,
    pub hint: String,
    pub run: Run,
}

/// Lower case and without accents.
fn plain(text: &str) -> String {
    let normalizer = DecomposingNormalizerBorrowed::new_nfd();
    let is_mark = |letter: &char| {
        let category = icu_properties::CodePointMapData::<GeneralCategory>::new().get(*letter);
        GeneralCategoryGroup::Mark.contains(category)
    };
    let letters = normalizer.normalize_iter(text.chars());
    let bare: String = letters.filter(|letter| !is_mark(letter)).collect();
    bare.to_lowercase()
}

/// The part of a title where the first word of `typed` is.
pub fn marked(title: &str, typed: &str) -> Range<usize> {
    let (known, typed) = (plain(title), plain(typed));
    // The accents must not have moved the letters.
    let is_same = known.chars().count() == title.chars().count();
    let word = typed.split_whitespace().next().filter(|_| is_same);
    let Some((word, start)) = word.and_then(|word| Some((word, known.find(word)?))) else {
        return 0..0;
    };
    let place = |letters: usize| {
        let mut places = title.char_indices().map(|(place, _)| place);
        places.nth(letters).unwrap_or(title.len())
    };
    let first = known[..start].chars().count();
    place(first)..place(first + word.chars().count())
}

/// Address without what most of them start with.
fn bare(address: &str) -> &str {
    let address = short(address);
    let address = address.strip_prefix("http://").unwrap_or(address);
    address.strip_prefix("www.").unwrap_or(address)
}

/// 0 when a word is missing. Beginnings of words count more.
fn score(words: &[String], title: &str, detail: &str) -> u32 {
    let (name, rest) = (plain(title), plain(detail));
    let rest_start = rest.strip_prefix("www.").unwrap_or(&rest);
    let mut total = 0;
    for word in words {
        total += if name.starts_with(word) {
            4
        } else if name.contains(&format!(" {word}")) || rest_start.starts_with(word) {
            3
        } else if name.contains(word) {
            2
        } else if rest.contains(word) {
            1
        } else {
            return 0;
        };
    }
    total
}

/// The best ones first. Those that are as good keep their order.
pub fn best<'a>(
    items: impl Iterator<Item = Found<'a>>,
    query: &str,
    limit: usize,
) -> Vec<Found<'a>> {
    let words: Vec<String> = plain(query).split_whitespace().map(str::to_owned).collect();
    let mut scored: Vec<_> = items
        .map(|item| (score(&words, &item.title, &item.detail), item))
        .filter(|(points, _)| *points > 0 || words.is_empty())
        .collect();
    scored.sort_by_key(|(points, _)| std::cmp::Reverse(*points));
    scored.truncate(limit);
    scored.into_iter().map(|(_, item)| item).collect()
}

fn title_or_address(title: &str, address: &str) -> String {
    if title.is_empty() {
        short(address).to_owned()
    } else {
        title.to_owned()
    }
}

pub fn tabs(state: &State, texts: Texts) -> impl Iterator<Item = Found<'_>> {
    let others = state.tabs.list.iter().filter(|tab| {
        // The one in use is already there, and an empty one is worth nothing.
        Some(tab.id) != state.tabs.active && tab.kind != Kind::NewTab
    });
    others.map(move |tab| {
        let is_settings = tab.kind == Kind::Settings;
        Found {
            sign: Sign::Tab(tab),
            title: if is_settings {
                texts.get("settings.title")
            } else {
                title_or_address(&tab.title, &tab.url)
            },
            detail: if is_settings {
                String::new()
            } else {
                bare(&tab.url).to_owned()
            },
            hint: texts.get("suggest.tab"),
            run: Run::SelectTab(tab.id),
        }
    })
}

/// Closed since Brume was opened. An address finds them, and the moment is what is shown.
pub fn closed_tabs(state: &State) -> impl Iterator<Item = Found<'_>> {
    state.tabs.closed_today.iter().map(|closed| Found {
        sign: Sign::Closed(closed),
        title: title_or_address(&closed.title, &closed.url),
        detail: bare(&closed.url).to_owned(),
        hint: String::new(),
        run: Run::Command(json!({ "cmd": "group", "action": "reopen", "id": closed.id })),
    })
}

pub fn tab_groups(state: &State, texts: Texts) -> impl Iterator<Item = Found<'_>> {
    state.tabs.groups.iter().map(move |group| Found {
        sign: Sign::Group(group.colour),
        title: texts.group(&group.name),
        detail: texts.count(
            "group.count",
            state.tabs.in_group(Some(group.id)).count() as u64,
        ),
        hint: String::new(),
        run: Run::OpenGroup(group.id),
    })
}

pub fn bookmarks(state: &State, texts: Texts) -> impl Iterator<Item = Found<'_>> {
    state.bookmarks.iter().map(move |bookmark| Found {
        sign: Sign::Bookmark(bookmark),
        title: bookmark.title.clone(),
        detail: bare(&bookmark.url).to_owned(),
        hint: texts.get("suggest.bookmark"),
        run: Run::Open(bookmark.url.clone()),
    })
}

/// Those that are neither open nor in the bookmarks.
fn history<'a>(
    state: &'a State,
    typing: &'a Typing,
    texts: Texts,
) -> impl Iterator<Item = Found<'a>> {
    let is_known = |url: &str| {
        let mut tabs = state.tabs.list.iter();
        tabs.any(|tab| tab.url == url) || state.bookmarks.iter().any(|known| known.url == url)
    };
    let pages = typing
        .history
        .iter()
        .filter(move |page| !is_known(&page.url));
    pages.map(move |page| Found {
        sign: Sign::Icon(&icons::CLOCK),
        title: title_or_address(&page.title, &page.url),
        detail: bare(&page.url).to_owned(),
        hint: texts.get("suggest.history"),
        run: Run::Open(page.url.clone()),
    })
}

/// What the text itself means. A text that holds a password is refused.
pub fn itself(typing: &Typing, text: &str, engine: &str, texts: Texts) -> Found<'static> {
    let (icon, key) = if typing.is_refused {
        (&icons::WARNING, "suggest.refused")
    } else if typing.address.is_some() {
        (&icons::GLOBE, "suggest.open")
    } else if matches!(engine, "" | "DuckDuckGo") {
        (&icons::MAGNIFYING_GLASS, "suggest.search")
    } else {
        (&icons::MAGNIFYING_GLASS, "suggest.search-with")
    };
    let address = typing.address.as_deref().map(short);
    Found {
        sign: Sign::Icon(icon),
        title: address.unwrap_or(text).to_owned(),
        detail: texts.get(key).replace("{engine}", engine),
        hint: String::new(),
        run: Run::Open(text.to_owned()),
    }
}

/// Everything that is offered, in order. Nothing for an empty text.
pub fn results<'a>(state: &'a State, typing: &'a Typing, texts: Texts) -> Vec<Found<'a>> {
    let Some(text) = typing
        .text
        .as_deref()
        .filter(|text| !text.trim().is_empty())
    else {
        return Vec::new();
    };
    let mut all = vec![itself(typing, text, &state.settings.search_name, texts)];
    all.extend(best(tabs(state, texts), text, 3));
    all.extend(best(bookmarks(state, texts), text, 5));
    all.extend(best(history(state, typing, texts), text, 4));
    all
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const TEXTS: Texts = Texts {
        is_french: false,
        is_linux: false,
    };

    fn state() -> State {
        let mut state = State::default();
        let tabs = json!({ "active": 1, "list": [
            { "id": 1, "kind": "page", "title": "Météo de Paris", "url": "https://a.test/" },
            { "id": 2, "kind": "page", "title": "Carte météo", "url": "https://www.b.test/x" },
            { "id": 3, "kind": "new-tab" },
            { "id": 4, "kind": "page", "title": "Rien", "url": "http://meteo.test/" },
        ] });
        let bookmarks = json!([
            { "id": 1, "title": "Le temps", "url": "https://meteo.example/", "folder": "" },
            { "id": 2, "title": "Météo marine", "url": "https://c.test/", "folder": "" },
        ]);
        state.set("tabs", tabs).unwrap();
        state.set("bookmarks", bookmarks).unwrap();
        state
    }

    fn titles(text: &str) -> Vec<String> {
        let typing = Typing {
            text: Some(text.into()),
            ..Typing::default()
        };
        let state = state();
        let found = results(&state, &typing, TEXTS);
        found.into_iter().map(|found| found.title).collect()
    }

    #[test]
    fn beginnings_of_words_come_first_whatever_the_accents() {
        assert_eq!(
            titles("METEO"),
            ["METEO", "Carte météo", "Rien", "Météo marine", "Le temps"]
        );
        assert_eq!(titles("mar mété"), ["mar mété", "Météo marine"]);
        assert_eq!(titles("  "), Vec::<String>::new());
        assert_eq!(titles("nowhere"), ["nowhere"]);
    }

    #[test]
    fn the_typed_word_is_found_in_a_title() {
        let marked = |title: &'static str, typed| &title[marked(title, typed)];
        assert_eq!(marked("Carte météo", "METE de"), "météo".split_at(6).0);
        assert_eq!(marked("Carte météo", "carte"), "Carte");
        assert_eq!(marked("Carte météo", "mer"), "");
        assert_eq!(marked("Carte météo", " "), "");
    }

    #[test]
    fn a_text_says_what_it_does() {
        let typing = |address: Option<&str>, is_refused| Typing {
            text: Some("b.test".into()),
            address: address.map(str::to_owned),
            is_refused,
            ..Typing::default()
        };
        for (typing, title, detail) in [
            (typing(None, false), "b.test", "suggest.search"),
            (
                typing(Some("https://b.test/"), false),
                "b.test",
                "suggest.open",
            ),
            (typing(None, true), "b.test", "suggest.refused"),
        ] {
            let state = State::default();
            let found = &results(&state, &typing, TEXTS)[0];
            assert_eq!(found.title, title);
            assert_eq!(found.detail, TEXTS.get(detail));
            assert_eq!(found.run, Run::Open("b.test".into()));
        }
    }

    #[test]
    fn the_history_does_not_repeat_what_is_open_or_kept() {
        let typing = Typing {
            text: Some("test".into()),
            history: serde_json::from_value(json!([
                { "title": "Carte", "url": "https://www.b.test/x" },
                { "title": "Marine", "url": "https://c.test/" },
                { "title": "", "url": "https://d.test/" },
            ]))
            .unwrap(),
            ..Typing::default()
        };
        let state = state();
        let found = results(&state, &typing, TEXTS);
        let last = found.last().unwrap();
        assert_eq!(last.title, "d.test");
        assert_eq!(
            found.iter().filter(|found| found.title == "Carte").count(),
            0
        );
    }
}
