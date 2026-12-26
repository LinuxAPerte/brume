//! Texts of the interface, from `ui/texts`.

include!(concat!(env!("OUT_DIR"), "/texts.rs"));

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Texts {
    pub is_french: bool,
    pub is_linux: bool,
}

impl Texts {
    /// Text for a key. An unknown key is a programming error, and shows itself.
    pub fn get(self, key: &str) -> String {
        self.pick(key, None)
    }

    /// The singular or the plural, with the number in place of `{count}`.
    pub fn count(self, key: &str, count: u64) -> String {
        self.pick(key, Some(count))
    }

    fn pick(self, key: &str, count: Option<u64>) -> String {
        let (texts, of_linux) = if self.is_french {
            (FRENCH, FRENCH_LINUX)
        } else {
            (ENGLISH, ENGLISH_LINUX)
        };
        let find = |table: &'static [(&str, &str, &str)]| {
            let place = table.binary_search_by_key(&key, |&(key, ..)| key).ok()?;
            Some((table[place].1, table[place].2))
        };
        let found = self.is_linux.then(|| find(of_linux)).flatten();
        let Some((one, many)) = found.or_else(|| find(texts)) else {
            debug_assert!(false, "no text {key}");
            return key.to_owned();
        };
        let is_one = match count {
            Some(count) if self.is_french => count < 2,
            Some(count) => count == 1,
            None => true,
        };
        let text = if is_one { one } else { many };
        let text = if self.is_french {
            tied(text)
        } else {
            text.to_owned()
        };
        match count {
            Some(count) => self.with_number(&text, "{count}", count),
            None => text,
        }
    }

    /// The name of a group of tabs, which can have none.
    pub fn group(self, name: &str) -> String {
        if name.is_empty() {
            self.get("group.unnamed")
        } else {
            name.to_owned()
        }
    }

    /// Puts a number in place of `hole`. It stays on the line of what it counts.
    pub fn with_number(self, text: &str, hole: &str, value: u64) -> String {
        let number = self.number(value);
        text.replace(&format!("{hole} "), &format!("{number}\u{a0}"))
            .replace(hole, &number)
    }

    /// Digits by groups of three.
    pub fn number(self, value: u64) -> String {
        let digits = value.to_string();
        let mut text = String::new();
        for (place, digit) in digits.chars().enumerate() {
            if place > 0 && (digits.len() - place).is_multiple_of(3) {
                text.push(if self.is_french { '\u{202f}' } else { ',' });
            }
            text.push(digit);
        }
        text
    }

    pub fn percent(self, value: u64) -> String {
        let space = if self.is_french { "\u{a0}" } else { "" };
        format!("{}{space}%", self.number(value))
    }
}

/// A mark never starts a line alone.
fn tied(text: &str) -> String {
    let mut tied = String::with_capacity(text.len() + 4);
    let mut letters = text.chars().peekable();
    while let Some(letter) = letters.next() {
        let is_tied = letter == ' '
            && (tied.ends_with('«') || matches!(letters.peek(), Some(':' | ';' | '?' | '!' | '»')));
        tied.push(if is_tied { '\u{a0}' } else { letter });
    }
    tied
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRANCE: Texts = Texts {
        is_french: true,
        is_linux: false,
    };

    #[test]
    fn every_language_has_the_same_texts() {
        let keys = |table: &[(&'static str, &str, &str)]| -> Vec<&str> {
            table.iter().map(|&(key, ..)| key).collect()
        };
        assert!(ENGLISH.len() > 300);
        assert_eq!(keys(ENGLISH), keys(FRENCH));
        assert_eq!(keys(ENGLISH_LINUX), keys(FRENCH_LINUX));
        assert!(ENGLISH.is_sorted_by_key(|&(key, ..)| key));
    }

    #[test]
    fn numbers_choose_the_plural() {
        assert_eq!(
            FRANCE.count("blocker.count", 1),
            "1\u{a0}élément bloqué sur cette page."
        );
        assert_eq!(
            Texts::default().count("blocker.count", 1200),
            "1,200\u{a0}items blocked on this page."
        );
        assert_eq!(FRANCE.percent(110), "110\u{a0}%");
    }

    #[test]
    fn marks_stay_with_the_word_before() {
        assert_eq!(tied("Quoi ? « Oui »"), "Quoi\u{a0}? «\u{a0}Oui\u{a0}»");
    }
}
