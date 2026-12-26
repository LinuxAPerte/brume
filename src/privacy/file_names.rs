//! Names proposed by the sites for their files.

/// The name without what makes it look like another one: characters that nobody sees, those that
/// change the direction of the text, and long spaces that push the extension out of sight.
pub fn without_tricks(name: &str) -> String {
    let visible: String = name
        .chars()
        .filter(|&character| !is_hidden(character))
        .collect();
    // The empty cell of braille is a space that does not say so.
    let mut words = visible
        .split(|character: char| character.is_whitespace() || character == '\u{2800}')
        .filter(|word| !word.is_empty());
    let mut clean = words.next().unwrap_or_default().to_owned();
    for word in words {
        clean.push(' ');
        clean.push_str(word);
    }
    // Windows drops them: `a.exe.` would become a program without being recognised as one.
    clean.truncate(clean.trim_end_matches(['.', ' ']).len());
    clean
}

/// Room for a name on the disk, in bytes on Linux and in units of UTF-16 on Windows. Both have 255: the rest is for
/// what the engine and Brume add to it, such as `.wkdownload` or ` (1)`.
const ROOM: usize = 200;
/// An end longer than that is not the one of a known type.
const LONGEST_EXTENSION: usize = 20;

/// The name without the end of its first part when it is too long for the disk. Its extension stays.
pub fn shortened(name: &str) -> String {
    let size = |character: char| match cfg!(windows) {
        true => character.len_utf16(),
        false => character.len_utf8(),
    };
    let size_of = |text: &str| text.chars().map(size).sum::<usize>();
    if size_of(name) <= ROOM {
        return name.to_owned();
    }
    let extension = name
        .rfind('.')
        .map(|at| &name[at..])
        .filter(|extension| size_of(extension) <= LONGEST_EXTENSION)
        .unwrap_or_default();
    let mut left = ROOM - size_of(extension);
    let stem: String = name[..name.len() - extension.len()]
        .chars()
        .take_while(|&character| {
            let fits = size(character) <= left;
            left = left.saturating_sub(size(character));
            fits
        })
        .collect();
    format!("{}{extension}", stem.trim_end_matches(['.', ' ']))
}

fn is_hidden(character: char) -> bool {
    match character {
        // They become ordinary spaces.
        '\t' | '\n' | '\r' => false,
        // Soft hyphen, directions, joiners that no file name needs, notes and marks without a drawing,
        // and the mark of byte order. The joiners of Persian and of the emoji stay.
        '\u{ad}'
        | '\u{34f}'
        | '\u{61c}'
        | '\u{115f}'
        | '\u{1160}'
        | '\u{17b4}'
        | '\u{17b5}'
        | '\u{180b}'..='\u{180f}'
        | '\u{200b}'
        | '\u{200e}'
        | '\u{200f}'
        | '\u{202a}'..='\u{202e}'
        | '\u{2060}'..='\u{206f}'
        | '\u{3164}'
        | '\u{feff}'
        | '\u{ffa0}'
        | '\u{fff9}'..='\u{fffb}'
        | '\u{1d159}'
        | '\u{e0000}'..='\u{e007f}' => true,
        _ => character.is_control(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_real_extension_is_always_seen() {
        for (tricky, clean) in [
            ("facture\u{202e}fdp.exe", "facturefdp.exe"),
            ("\u{2066}photo\u{2069}.jpg.scr", "photo.jpg.scr"),
            (
                "facture.pdf                         .exe",
                "facture.pdf .exe",
            ),
            ("facture.pdf\u{2003}\u{a0}\u{3000}.exe", "facture.pdf .exe"),
            (
                "facture.pdf\u{2800}\u{2800}\u{2800}\u{2800}.exe",
                "facture.pdf .exe",
            ),
            ("a\u{34f}b\u{180b}\u{fffa}\u{1d159}.exe", "ab.exe"),
            ("a\u{200b}b\u{feff}\u{0}\u{7}.cmd", "ab.cmd"),
            ("a\r\nb.ps1", "a b.ps1"),
            ("setup.exe. . .", "setup.exe"),
            (" \u{3164} ", ""),
        ] {
            assert_eq!(without_tricks(tricky), clean);
        }
    }

    #[test]
    fn a_long_name_keeps_its_extension_and_fits_on_the_disk() {
        for (name, extension) in [
            (format!("{}.pdf", "a".repeat(300)), ".pdf"),
            (format!("{}.pdf.exe", "写".repeat(300)), ".exe"),
            (
                format!("{} . . {}.zip", "é".repeat(98), "é".repeat(98)),
                ".zip",
            ),
            ("👩".repeat(300), "👩"),
            (format!("a.{}", "b".repeat(300)), "b"),
        ] {
            let short = shortened(&name);
            assert!(short.ends_with(extension), "{short}");
            assert!(short.len() <= ROOM || cfg!(windows), "{short}");
            assert!(short.encode_utf16().count() <= ROOM, "{short}");
            assert!(short.encode_utf16().count() * 4 >= ROOM - 40, "{short}");
        }
        for name in ["a.pdf".to_owned(), "a".repeat(ROOM), String::new()] {
            assert_eq!(shortened(&name), name);
        }
    }

    #[test]
    fn honest_names_do_not_change() {
        for name in [
            "Résumé d’été & co (1) 'v2'.exe",
            "تقرير.pdf",
            "⠃⠗⠥⠍⠑.txt",
            "❤\u{fe0f}.png",
            "می\u{200c}خواهم.msi",
            "👩\u{200d}💻 写真.zip",
            "%PATH% ^ ; $(calc) `x`.bat",
        ] {
            assert_eq!(without_tricks(name), name);
        }
    }
}
