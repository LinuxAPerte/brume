//! Passwords exported by another browser as a CSV file. The file is not trusted: anyone can have made it.

use std::{fs::File, io, io::Read, path::Path};

use crate::{
    platform::secret::Secret,
    storage::vault::{NewLogin, Password, origin_for},
};

/// Far more than the passwords of anyone.
const MAX_SIZE: u64 = 8 << 20;
const MAX_FIELD: usize = 4096;

#[derive(Debug, PartialEq)]
pub enum CsvError {
    Unreadable,
    TooBig,
    /// Not a text in UTF-8, or without the columns of a password.
    NotPasswords,
}

/// Content of a file, ready for the vault.
#[derive(Default)]
pub struct Passwords {
    pub logins: Vec<NewLogin>,
    /// Lines of the file that were left out, the first one being 1: no password, no encrypted site, or
    /// something that no browser writes.
    pub refused: Vec<usize>,
}

pub fn read(path: &Path) -> Result<Passwords, CsvError> {
    let file = File::open(path).map_err(|_| CsvError::Unreadable)?;
    let size = file.metadata().map_err(|_| CsvError::Unreadable)?.len();
    if size > MAX_SIZE {
        return Err(CsvError::TooBig);
    }
    // One more byte, because the file can grow meanwhile. A buffer that grows would leave copies behind.
    let mut bytes = Vec::with_capacity(size as usize + 1);
    let read = file.take(size).read_to_end(&mut bytes);
    let bytes = Secret::new(bytes);
    read.map_err(|_: io::Error| CsvError::Unreadable)?;
    let text = std::str::from_utf8(bytes.bytes()).map_err(|_| CsvError::NotPasswords)?;
    parse(text)
}

fn parse(text: &str) -> Result<Passwords, CsvError> {
    let mut records = Records::new(text.strip_prefix('\u{feff}').unwrap_or(text));
    let (_, names) = records.next().ok_or(CsvError::NotPasswords)?;
    let column = |wanted: &str| {
        names
            .iter()
            .position(|name| name.text().trim().eq_ignore_ascii_case(wanted))
            .ok_or(CsvError::NotPasswords)
    };
    let (url, username, password) = (column("url")?, column("username")?, column("password")?);

    let mut passwords = Passwords::default();
    for (line, fields) in records {
        // An empty line at the end is not worth a word.
        if matches!(&fields[..], [only] if only.text().trim().is_empty()) {
            continue;
        }
        match login(fields, names.len(), [url, username, password]) {
            Some(login) => passwords.logins.push(login),
            None => passwords.refused.push(line),
        }
    }
    Ok(passwords)
}

fn login(fields: Vec<Password>, count: usize, columns: [usize; 3]) -> Option<NewLogin> {
    let is_strange = |field: &Password| {
        field.text().len() > MAX_FIELD || field.text().chars().any(char::is_control)
    };
    // A line with a missing quote would shift the columns.
    if fields.len() != count || columns.iter().any(|&column| is_strange(&fields[column])) {
        return None;
    }
    let origin = origin_for(fields[columns[0]].text())?;
    let username = fields[columns[1]].text().to_owned();
    let password = fields.into_iter().nth(columns[2])?;
    (!password.text().is_empty()).then_some(NewLogin {
        origin,
        username,
        password,
    })
}

/// Lines of a CSV file, with the number of the line where each one starts.
struct Records<'a> {
    rest: std::iter::Peekable<std::str::Chars<'a>>,
    line: usize,
}

impl<'a> Records<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            rest: text.chars().peekable(),
            line: 1,
        }
    }

    /// Reads a field, and tells whether another one follows on the same line.
    fn field(&mut self) -> (Password, bool) {
        let mut field = String::new();
        let is_quoted = self.rest.next_if_eq(&'"').is_some();
        let mut is_inside = is_quoted;
        while let Some(character) = self.rest.next() {
            match character {
                '"' if is_inside => {
                    // Two quotes stand for one.
                    if self.rest.next_if_eq(&'"').is_some() {
                        field.push('"');
                    } else {
                        is_inside = false;
                    }
                }
                ',' if !is_inside => return (Password::new(field), true),
                '\r' if !is_inside && self.rest.peek() == Some(&'\n') => {}
                '\n' => {
                    self.line += 1;
                    if !is_inside {
                        return (Password::new(field), false);
                    }
                    field.push(character);
                }
                _ => field.push(character),
            }
        }
        (Password::new(field), false)
    }
}

impl Iterator for Records<'_> {
    type Item = (usize, Vec<Password>);

    fn next(&mut self) -> Option<Self::Item> {
        self.rest.peek()?;
        let line = self.line;
        let mut fields = Vec::new();
        loop {
            let (field, is_followed) = self.field();
            fields.push(field);
            if !is_followed {
                return Some((line, fields));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Origins, names and passwords, then the lines left out.
    fn read(text: &str) -> (Vec<[String; 3]>, Vec<usize>) {
        let passwords = parse(text).unwrap();
        let logins = passwords.logins.iter().map(|login| {
            let password = login.password.text().to_owned();
            [login.origin.clone(), login.username.clone(), password]
        });
        (logins.collect(), passwords.refused)
    }

    #[test]
    fn reads_the_files_of_the_browsers() {
        let chromium = "\u{feff}name,url,username,password,note\r\n\
            a.example,https://a.example/login,ann,\"p,a\"\"ss\",\r\n\
            b,http://b.example/,,x y,\"two\r\nlines\"\r\n";
        let expected = [
            ["https://a.example", "ann", "p,a\"ss"],
            ["https://b.example", "", "x y"],
        ];
        assert_eq!(read(chromium).0, expected);
        let firefox = "\"url\",\"username\",\"password\",\"httpRealm\",\"formActionOrigin\",\"guid\",\
            \"timeCreated\",\"timeLastUsed\",\"timePasswordChanged\"\n\
            \"https://a.example\",\"ann\",\"p,a\"\"ss\",,\"https://a.example\",\"{1}\",\"1\",\"2\",\"3\"\n\
            \"http://b.example\",\"\",\"x y\",\"realm\",,\"{2}\",\"1\",\"2\",\"3\"";
        assert_eq!(read(firefox).0, expected);
        assert!(read(chromium).1.is_empty() && read(firefox).1.is_empty());
    }

    #[test]
    fn leaves_out_the_hostile_lines_and_keeps_the_others() {
        let text = format!(
            "url,username,password\n\
             javascript:alert(1),ann,x\n\
             https://a.example,ann\n\
             https://a.example,ann,x,extra\n\
             https://a.example,ann,\n\
             \"https://a.example\nHost: evil\",ann,x\n\
             https://a.example,\"a\u{0}b\",x\n\
             https://a.example,ann,{}\n\
             file:///C:/Windows,ann,x\n\
             https://a.example@evil.example/,=cmd|' /C calc'!A0,\"<img src=x onerror=alert(1)>\"\n\
             https://ok.example,ann,\u{1f511}\n\
             \"https://never.example,ann,closed\nhttps://lost.example,ann,x\n",
            "x".repeat(MAX_FIELD + 1)
        );
        let (logins, refused) = read(&text);
        assert_eq!(
            logins,
            [
                [
                    "https://evil.example",
                    "=cmd|' /C calc'!A0",
                    "<img src=x onerror=alert(1)>"
                ],
                ["https://ok.example", "ann", "\u{1f511}"],
            ]
        );
        assert_eq!(refused, [2, 3, 4, 5, 6, 8, 9, 10, 13]);
    }

    #[test]
    fn refuses_what_is_not_a_list_of_passwords() {
        for text in [
            "",
            "\n",
            "a,b,c\n1,2,3",
            "url;username;password\n",
            "url,username\n",
        ] {
            assert_eq!(parse(text).err(), Some(CsvError::NotPasswords), "{text:?}");
        }
        let folder = std::env::temp_dir().join(format!("brume-csv-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("a.csv");
        assert_eq!(super::read(&file).err(), Some(CsvError::Unreadable));
        std::fs::write(&file, b"url,username,password\n\xff\xfe,a,b\n").unwrap();
        assert_eq!(super::read(&file).err(), Some(CsvError::NotPasswords));
        let huge = File::create(&file).unwrap();
        huge.set_len(MAX_SIZE + 1).unwrap();
        assert_eq!(super::read(&file).err(), Some(CsvError::TooBig));
        drop(huge);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn random_texts_never_panic() {
        let alphabet = [
            "\"",
            ",",
            "\n",
            "\r",
            "a",
            "é",
            "https://a.example",
            "\u{0}",
        ];
        let mut seed = 12345_u32;
        for _ in 0..20_000 {
            let mut text = "url,username,password\n".to_owned();
            for _ in 0..12 {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                text.push_str(alphabet[(seed >> 24) as usize % alphabet.len()]);
            }
            let _ = parse(&text);
        }
    }
}
