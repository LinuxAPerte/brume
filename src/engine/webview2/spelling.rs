//! Words that Windows proposes for one that the engine underlines in red. The engine only says how many there are. Its own
//! dictionaries are those of Windows too: nothing leaves this computer.

use windows::{
    Win32::{
        Globalization::{
            GetUserPreferredUILanguages, ISpellCheckerFactory, MUI_LANGUAGE_NAME,
            SpellCheckerFactory,
        },
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree},
    },
    core::{PCWSTR, PWSTR, Result},
};

use crate::platform::text::wide;

const MAX_WORDS: usize = 4;
/// Room for the names of the languages, each one ended by a zero.
const MAX_NAMES: usize = 512;

/// The best word of each language of the user, then the second ones.
pub(super) fn corrections(word: &str) -> Vec<String> {
    let of_each: Vec<_> = languages()
        .iter()
        .filter_map(|language| proposed(word, language).ok())
        .collect();
    let mut words = Vec::new();
    for rank in 0..MAX_WORDS {
        for proposed in of_each.iter().filter_map(|proposed| proposed.get(rank)) {
            // The word itself comes back when this language knows it.
            if proposed != word && !words.contains(proposed) {
                words.push(proposed.clone());
            }
        }
    }
    words.truncate(MAX_WORDS);
    words
}

/// The languages of Windows, and those of Brume: the engine looks at the words in one of them. A language without a dictionary
/// gives nothing.
fn languages() -> Vec<String> {
    let mut names = [0; MAX_NAMES];
    let (mut count, mut size) = (0, MAX_NAMES as u32);
    // SAFETY: the pointers are valid during the call, and the size is the one of the room.
    let is_read = unsafe {
        GetUserPreferredUILanguages(
            MUI_LANGUAGE_NAME,
            &mut count,
            Some(PWSTR(names.as_mut_ptr())),
            &mut size,
        )
    };
    let names = if is_read.is_ok() { &names[..] } else { &[] };
    let mut names: Vec<_> = names
        .split(|&letter| letter == 0)
        .filter(|name| !name.is_empty())
        .map(String::from_utf16_lossy)
        .collect();
    for own in ["fr-FR", "en-US"] {
        if !names.iter().any(|name| name == own) {
            names.push(own.into());
        }
    }
    names
}

fn proposed(word: &str, language: &str) -> Result<Vec<String>> {
    let (word, language) = (wide(word), wide(language));
    // SAFETY: the texts are zero-terminated, and each text received is given back once it is copied.
    unsafe {
        let factory: ISpellCheckerFactory =
            CoCreateInstance(&SpellCheckerFactory, None, CLSCTX_INPROC_SERVER)?;
        let checker = factory.CreateSpellChecker(PCWSTR(language.as_ptr()))?;
        let proposed = checker.Suggest(PCWSTR(word.as_ptr()))?;
        let mut words = Vec::new();
        let mut next = [PWSTR::null()];
        while proposed.Next(&mut next, None).is_ok() && !next[0].is_null() {
            words.push(next[0].to_string().unwrap_or_default());
            CoTaskMemFree(Some(next[0].0.cast()));
            next = [PWSTR::null()];
        }
        Ok(words)
    }
}
