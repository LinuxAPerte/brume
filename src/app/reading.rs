//! Easy reading: Brume draws the article of a page itself, as texts and pictures. The page stays behind, as it was.

use std::collections::HashSet;

use base64::{Engine, prelude::BASE64_STANDARD};
use serde_json::{Value, json};

use super::{App, shortcuts::Action, tab::Tab};
use crate::{privacy::blocker::Article, storage::settings::ReaderSize};

#[derive(Default)]
pub struct Reader {
    /// The page that has just loaded has an article.
    pub is_possible: bool,
    /// The answers about a former page are not for this one.
    turn: u32,
    shown: Option<(u32, Article)>,
    /// Of the pictures that are on their way, in the article.
    places: Vec<usize>,
}

impl Reader {
    /// The page is another one.
    pub fn leave(&mut self) {
        self.is_possible = false;
        self.shown = None;
        self.turn += 1;
    }

    pub fn is_shown(&self) -> bool {
        self.shown.is_some()
    }

    fn number(&self) -> Option<u32> {
        self.shown.as_ref().map(|(number, _)| *number)
    }
}

impl App {
    pub(super) fn toggle_reading(&mut self) {
        let Some(tab) = self.tabs.active_mut() else {
            return;
        };
        if tab.reader.shown.take().is_some() {
            // The pictures that are on their way are for nobody.
            tab.reader.turn += 1;
            self.show_active_page();
            return self.focus_view();
        }
        let is_possible = tab.reader.is_possible && tab.shows_page();
        if let Some(number) = tab.extension_id.filter(|_| is_possible) {
            tab.reader.turn += 1;
            self.blocker.read(number, tab.reader.turn);
        }
    }

    pub(super) fn page_is_readable(&mut self, number: i64, is_readable: bool) {
        if let Some(tab) = self.numbered_tab(number) {
            tab.reader.is_possible = is_readable;
        }
    }

    pub(super) fn show_article(&mut self, number: i64, turn: u32, article: Option<Article>) {
        let revision = self.icons.next_number();
        let queue = self.queue.clone();
        let is_simple_view = |tab: &&mut Tab| tab.reader.turn == turn && tab.shows_page();
        let Some(tab) = self.numbered_tab(number).filter(is_simple_view) else {
            return;
        };
        match article.and_then(Article::check) {
            Some(article) => {
                let (places, addresses) = article.pictures();
                tab.reader.places = places;
                tab.reader.shown = Some((revision, article));
                if let Some(view) = &tab.view {
                    view.pictures(addresses, move |pictures| {
                        queue.then(move |app| match pictures.is_empty() {
                            true => app.show_article_pictures(number, turn, Vec::new()),
                            false => app.blocker.draw(number, turn, &pictures),
                        });
                    });
                }
                self.show_active_page();
                self.focus_view();
            }
            None => {
                tab.reader.is_possible = false;
                self.toast("reading-failed");
            }
        }
    }

    pub(super) fn show_article_pictures(
        &mut self,
        number: i64,
        turn: u32,
        pictures: Vec<Option<String>>,
    ) {
        let revision = self.icons.next_number();
        let Some(tab) = self.numbered_tab(number) else {
            return;
        };
        let Some((shown, article)) = &mut tab.reader.shown else {
            return;
        };
        if tab.reader.turn != turn {
            return;
        }
        let decode = |text: String| BASE64_STANDARD.decode(text).ok();
        let came: Vec<_> = (tab.reader.places.iter().zip(pictures))
            .filter_map(|(&place, picture)| Some((place, picture.and_then(decode)?)))
            .collect();
        let places: Vec<_> = came.iter().map(|(place, _)| *place).collect();
        article.show_pictures(&places);
        *shown = revision;
        for (place, picture) in came {
            self.icons.set_article_picture(revision, place, picture);
        }
    }

    fn numbered_tab(&mut self, number: i64) -> Option<&mut Tab> {
        (self.tabs.iter_mut()).find(|tab| tab.extension_id == Some(number))
    }

    /// The pictures of the articles that nobody reads any more.
    pub(super) fn forget_articles(&self) {
        let shown: HashSet<_> = (self.tabs.iter())
            .filter_map(|tab| tab.reader.number())
            .collect();
        self.icons.keep_articles(&shown);
    }

    /// While the user reads, the keys of the zoom change the letters of the article.
    pub(super) fn sized_reading(&mut self, action: Action) -> bool {
        if !self.tabs.active().is_some_and(|tab| tab.reader.is_shown()) {
            return false;
        }
        self.settings.reader_size = match (action, self.settings.reader_size) {
            (Action::ZoomIn, ReaderSize::Small) | (Action::ZoomOut, ReaderSize::Large) => {
                ReaderSize::Normal
            }
            (Action::ZoomIn, _) => ReaderSize::Large,
            (Action::ZoomOut, _) => ReaderSize::Small,
            _ => ReaderSize::Normal,
        };
        self.save_settings();
        true
    }

    pub(super) fn reading_revision(&self) -> u64 {
        let number = self.tabs.active().and_then(|tab| tab.reader.number());
        number.unwrap_or_default().into()
    }

    pub(super) fn reading_state(&self) -> Value {
        let shown = self.tabs.active().and_then(|tab| tab.reader.shown.as_ref());
        shown.map_or(
            Value::Null,
            |(number, article)| json!({ "number": number, "article": article }),
        )
    }
}
