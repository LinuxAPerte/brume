//! Reads the texts of `ui/texts`: objects of strings, or of pairs with the singular and the plural.

use std::{collections::BTreeMap, error::Error, fmt::Write, fs, path::Path};

type Texts = BTreeMap<String, (String, String)>;

pub fn write(folder: &Path) -> Result<String, Box<dyn Error>> {
    let read = |file: &str| fs::read_to_string(folder.join(file));
    let linux = read("linux.js")?;
    let mut code = String::new();
    for (name, files) in [
        (
            "ENGLISH",
            [
                ("en.js", "EN"),
                ("en-data.js", "EN_DATA"),
                ("simple.js", "EN_SIMPLE"),
                ("simple-settings.js", "EN_SETTINGS"),
                ("capture.js", "EN_CAPTURE"),
            ],
        ),
        (
            "FRENCH",
            [
                ("fr.js", "FR"),
                ("fr-data.js", "FR_DATA"),
                ("simple.js", "FR_SIMPLE"),
                ("simple-settings.js", "FR_SETTINGS"),
                ("capture.js", "FR_CAPTURE"),
            ],
        ),
    ] {
        let mut texts = Texts::new();
        for (file, object) in files {
            texts.append(&mut object_of(&read(file)?, object)?);
        }
        let short = files[0].1;
        let of_linux = object_of(&linux, &format!("{short}_LINUX"))?;
        table(&mut code, name, &texts)?;
        table(&mut code, &format!("{name}_LINUX"), &of_linux)?;
    }
    Ok(code)
}

fn table(code: &mut String, name: &str, texts: &Texts) -> Result<(), Box<dyn Error>> {
    writeln!(code, "static {name}: &[(&str, &str, &str)] = &[")?;
    for (key, (one, many)) in texts {
        writeln!(code, "    ({key:?}, {one:?}, {many:?}),")?;
    }
    writeln!(code, "];")?;
    Ok(())
}

#[derive(Debug, PartialEq)]
enum Token {
    Text(String),
    Sign(char),
}

fn object_of(source: &str, name: &str) -> Result<Texts, Box<dyn Error>> {
    let start = format!("export const {name} = {{");
    let at = source
        .find(&start)
        .ok_or_else(|| format!("no object {name}"))?;
    let mut tokens = tokens(&source[at + start.len()..])?.into_iter();
    let mut texts = Texts::new();
    loop {
        let key = match tokens.next() {
            Some(Token::Text(key)) => key,
            Some(Token::Sign('}')) => return Ok(texts),
            other => return Err(format!("{name}: a key, not {other:?}").into()),
        };
        if tokens.next() != Some(Token::Sign(':')) {
            return Err(format!("{name}: no text for {key}").into());
        }
        let value = match tokens.next() {
            Some(Token::Text(text)) => (text.clone(), text),
            Some(Token::Sign('[')) => {
                let mut pair = Vec::new();
                loop {
                    match tokens.next() {
                        Some(Token::Text(text)) => pair.push(text),
                        Some(Token::Sign(',')) => {}
                        Some(Token::Sign(']')) => break,
                        other => return Err(format!("{name}: {key} holds {other:?}").into()),
                    }
                }
                let [one, many] = <[String; 2]>::try_from(pair)
                    .map_err(|_| format!("{name}: {key} is not a pair"))?;
                (one, many)
            }
            other => return Err(format!("{name}: {key} is {other:?}").into()),
        };
        texts.insert(key, value);
        match tokens.next() {
            Some(Token::Sign(',')) => {}
            Some(Token::Sign('}')) => return Ok(texts),
            other => return Err(format!("{name}: a comma, not {other:?}").into()),
        }
    }
}

/// Everything up to the end of the object, without the comments.
fn tokens(source: &str) -> Result<Vec<Token>, Box<dyn Error>> {
    let mut found = Vec::new();
    let mut letters = source.chars().peekable();
    while let Some(letter) = letters.next() {
        match letter {
            '"' => {
                let mut text = String::new();
                loop {
                    match letters.next().ok_or("a text without an end")? {
                        '"' => break,
                        '\\' => match letters.next().ok_or("a text without an end")? {
                            'n' => text.push('\n'),
                            'u' => {
                                let code: String = letters.by_ref().take(4).collect();
                                let code = u32::from_str_radix(&code, 16)?;
                                text.push(char::from_u32(code).ok_or("a strange letter")?);
                            }
                            other => text.push(other),
                        },
                        other => text.push(other),
                    }
                }
                found.push(Token::Text(text));
            }
            '/' if letters.peek() == Some(&'/') => {
                letters.by_ref().find(|&letter| letter == '\n');
            }
            ':' | ',' | '[' | ']' => found.push(Token::Sign(letter)),
            '}' => {
                found.push(Token::Sign('}'));
                return Ok(found);
            }
            letter if letter.is_ascii_alphabetic() => {
                let mut name = String::from(letter);
                while let Some(next) = letters.next_if(|next| next.is_ascii_alphanumeric()) {
                    name.push(next);
                }
                found.push(Token::Text(name));
            }
            letter if letter.is_whitespace() => {}
            other => return Err(format!("an unexpected {other:?}").into()),
        }
    }
    Err("an object without an end".into())
}
