//! What an extension says of itself, in the language of Brume when it has it. A stranger wrote these texts: they are cut,
//! and have no character that hides something.

use serde_json::{Map, Value};

use super::{
    archive::Archive,
    package::{LONGEST_TEXT, object},
};
use crate::privacy::file_names::without_tricks;

const LONGEST_NAME: usize = 80;
const LONGEST_DESCRIPTION: usize = 300;
/// Before a text is put inside another one, which can happen many times.
const LONGEST_PART: usize = 500;

type Object = Map<String, Value>;

pub struct Texts<'a> {
    manifest: &'a Object,
    /// Those of `_locales`, the best language first.
    messages: Vec<Object>,
}

impl<'a> Texts<'a> {
    /// `language` is like `fr` or `pt-BR`. An empty one gives the language that the author chose.
    pub fn new(archive: &Archive, manifest: &'a Object, language: &str) -> Self {
        let language = language.replace('-', "_");
        let short = language.split('_').next();
        let default = manifest.get("default_locale").and_then(Value::as_str);
        let mut languages: Vec<&str> = [Some(&*language), short, default]
            .into_iter()
            .flatten()
            .collect();
        languages.dedup();
        let messages = languages.iter().filter_map(|language| {
            let file = format!("_locales/{language}/messages.json");
            object(&archive.read(&file, LONGEST_TEXT)?)
        });
        Self {
            manifest,
            messages: messages.collect(),
        }
    }

    pub fn name(&self) -> String {
        self.resolved(self.manifest.get("name"), LONGEST_NAME)
    }

    pub fn description(&self) -> String {
        self.resolved(self.manifest.get("description"), LONGEST_DESCRIPTION)
    }

    /// Text, or an object that only has an address of mail.
    pub fn author(&self) -> String {
        let author = self.manifest.get("author");
        let mail = author.and_then(|author| author.get("email"));
        self.resolved(mail.or(author), LONGEST_NAME)
    }

    fn resolved(&self, text: Option<&Value>, longest: usize) -> String {
        let text = text.and_then(Value::as_str).unwrap_or_default();
        let text = fill(first(text, LONGEST_PART), "__MSG_", "__", |key| {
            Some(self.message(key).unwrap_or_default())
        });
        clean(&text, longest)
    }

    fn message(&self, key: &str) -> Option<String> {
        let mut found = self
            .messages
            .iter()
            .filter_map(|messages| get(messages, key));
        let message = found.next()?;
        let text = first(message.get("message")?.as_str()?, LONGEST_PART);
        let parts = message.get("placeholders").and_then(Value::as_object);
        Some(fill(text, "$", "$", |key| {
            let part = get(parts?, key)?.get("content")?.as_str()?;
            Some(first(part, LONGEST_PART).to_owned())
        }))
    }
}

/// The names of the messages have no case.
fn get<'a>(object: &'a Object, key: &str) -> Option<&'a Value> {
    let mut entries = object.iter();
    entries.find_map(|(name, value)| name.eq_ignore_ascii_case(key).then_some(value))
}

/// Replaces the keys between these marks, when `with` knows them.
fn fill(text: &str, start: &str, end: &str, with: impl Fn(&str) -> Option<String>) -> String {
    let mut filled = String::new();
    let mut left = text;
    while let Some((before, after)) = left.split_once(start) {
        filled.push_str(before);
        let found = after.split_once(end);
        match found.and_then(|(key, rest)| Some((with(key)?, rest))) {
            Some((value, rest)) => {
                filled.push_str(&value);
                left = rest;
            }
            None => {
                filled.push_str(start);
                left = after;
            }
        }
    }
    filled + left
}

fn first(text: &str, longest: usize) -> &str {
    let end = text.char_indices().nth(longest);
    end.map_or(text, |(end, _)| &text[..end])
}

/// A text that can be shown.
pub fn clean(text: &str, longest: usize) -> String {
    let mut clean = without_tricks(text);
    // It takes the last dot out, which matters for a file and not for a sentence.
    if !clean.is_empty() && text.trim_end().ends_with('.') {
        clean.push('.');
    }
    let cut = first(&clean, longest);
    if cut.len() == clean.len() {
        return clean;
    }
    format!("{}…", first(cut, longest - 1).trim_end())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::extensions::samples::zip;

    fn texts(manifest: Value, languages: &[(&str, Value)], language: &str) -> [String; 3] {
        let files: Vec<_> = languages
            .iter()
            .map(|(name, texts)| (format!("_locales/{name}/messages.json"), texts.to_string()))
            .collect();
        let files: Vec<_> = files
            .iter()
            .map(|(name, texts)| (name.as_str(), texts.as_bytes()))
            .collect();
        let archive = Archive::open(zip(&files), 0).unwrap_or_else(|_| panic!("a good archive"));
        let texts = Texts::new(&archive, manifest.as_object().unwrap(), language);
        [texts.name(), texts.author(), texts.description()]
    }

    #[test]
    fn the_language_of_brume_comes_first_then_the_one_of_the_author() {
        let manifest = json!({
            "name": "__MSG_extName__", "description": "A __msg_no__ __MSG_About__.", "author": {"email": "a@b.example"},
            "default_locale": "en",
        });
        let languages = [
            (
                "en",
                json!({"EXTNAME": {"message": "Dark"}, "about": {"message": "for $SITE$, 5$",
                "placeholders": {"site": {"content": "all pages"}}}}),
            ),
            ("fr", json!({"extname": {"message": "Sombre"}})),
            ("pt_BR", json!({"extname": {"message": "Escuro"}})),
        ];
        let description = "A __msg_no__ for all pages, 5$.";
        for (language, name) in [
            ("fr", "Sombre"),
            ("fr-CA", "Sombre"),
            ("pt-BR", "Escuro"),
            ("pt", "Dark"),
            ("", "Dark"),
        ] {
            let found = texts(manifest.clone(), &languages, language);
            assert_eq!(found, [name, "a@b.example", description], "{language}");
        }
    }

    #[test]
    fn a_missing_text_is_empty() {
        let manifest = json!({"name": "__MSG_none__", "description": 3, "default_locale": "../en"});
        assert_eq!(texts(manifest, &[("en", json!([]))], "fr"), ["", "", ""]);
        assert_eq!(texts(json!({}), &[], "../../a"), ["", "", ""]);
    }

    #[test]
    fn a_text_is_short_and_hides_nothing() {
        let manifest = json!({
            "name": "Good\u{202e}\u{0}\n  name\u{200f}", "author": "é".repeat(500), "description": "__MSG_a__".repeat(500),
            "default_locale": "en",
        });
        let long = json!({"a": {"message": "$b$".repeat(5_000), "placeholders": {"b": {"content": "b".repeat(5_000)}}}});
        let [name, author, description] = texts(manifest, &[("en", long)], "en");
        assert_eq!(name, "Good name");
        assert_eq!(author, format!("{}…", "é".repeat(LONGEST_NAME - 1)));
        assert_eq!(
            description,
            format!("{}…", "b".repeat(LONGEST_DESCRIPTION - 1))
        );
    }
}
