//! Texts that come from elsewhere, before they are put with those of Brume.

/// Without the signs that turn a text around: the words of a page would change the ones of Brume that follow them.
pub fn straight(text: &str) -> String {
    let turns = |letter: char| matches!(letter, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    text.replace(turns, "")
}

/// What the field keeps of a text that has several lines. `None` when it has one.
///
/// A mail cuts a long address in lines: the end must not be lost, nor must a blank come in its place, as in the fields
/// of the pages. The words of any other text stay apart.
pub fn one_line(text: &str) -> Option<String> {
    if !text.contains(['\r', '\n']) {
        return None;
    }
    let lines = text.split(['\r', '\n']).map(str::trim);
    let lines: Vec<&str> = lines.filter(|line| !line.is_empty()).collect();
    let is_cut = lines.split_first().is_some_and(|(first, others)| {
        let has_blank = lines.iter().any(|line| line.contains(char::is_whitespace));
        !has_blank && is_address(first) && !others.iter().any(|line| is_address(line))
    });
    Some(lines.join(if is_cut { "" } else { " " }))
}

/// Whether an address starts here.
fn is_address(line: &str) -> bool {
    let has_host = |(host, _): (&str, &str)| host.contains('.');
    line.contains("://") || line.starts_with("www.") || line.split_once('/').is_some_and(has_host)
}

#[cfg(test)]
mod tests {
    use super::{one_line, straight};

    #[test]
    fn the_words_of_a_page_turn_nothing_around() {
        assert_eq!(straight("cat\u{202e} \u{2066}tac\u{2069}"), "cat tac");
        // The joiners of Persian and of the emoji stay.
        assert_eq!(straight("می\u{200c}خواهم"), "می\u{200c}خواهم");
    }

    #[test]
    fn an_address_cut_by_a_mail_is_whole_again() {
        for (text, kept) in [
            (
                "https://example.org/pre\r\nmier",
                "https://example.org/premier",
            ),
            (
                "https://example.org/a?b=\n  c&d=\n  e\n",
                "https://example.org/a?b=c&d=e",
            ),
            ("https://exam\nple.org", "https://example.org"),
            ("www.example.org/pre\nmier", "www.example.org/premier"),
            ("example.org/pre\rmier", "example.org/premier"),
            ("\nhttps://example.org/\n", "https://example.org/"),
        ] {
            assert_eq!(one_line(text).as_deref(), Some(kept), "{text:?}");
        }
    }

    #[test]
    fn other_lines_stay_apart() {
        for (text, kept) in [
            ("green\ntea", "green tea"),
            ("green tea\r\n\r\nhot", "green tea hot"),
            (
                "https://example.org/\nhttps://example.com/",
                "https://example.org/ https://example.com/",
            ),
            (
                "https://example.org/ is\nthe page",
                "https://example.org/ is the page",
            ),
            ("\r\n", ""),
        ] {
            assert_eq!(one_line(text).as_deref(), Some(kept), "{text:?}");
        }
    }

    #[test]
    fn one_line_is_left_to_the_system() {
        for text in ["", "https://example.org/", " green\ttea "] {
            assert_eq!(one_line(text), None);
        }
    }
}
