//! The columns of a table, read in the text that made it.

use std::io;

use super::{Value, damaged};

/// SQLite itself refuses more, unless it was built for it.
const MAX_COLUMNS: usize = 2000;
/// Bytes of the text that makes a table. The same limit as the one of SQLite.
pub const MAX_TEXT: usize = 1_000_000;
/// Bytes of a text that stands for a missing value. It is given again for every line: a small file could fill
/// the memory.
const MAX_DEFAULT: usize = 100;

pub struct Column {
    pub name: String,
    /// The number of the line, which is not stored with the other values.
    pub is_line_number: bool,
    /// For the lines written before the column was added.
    pub default: Value,
}

#[derive(Debug, PartialEq)]
enum Word {
    /// Without quotes.
    Bare(String),
    Name(String),
    Text(String),
    Sign(char),
}

impl Word {
    fn is(&self, expected: &str) -> bool {
        matches!(self, Self::Bare(word) if word.eq_ignore_ascii_case(expected))
    }
}

/// Splits the text of a request. Never fails: what makes no sense becomes signs.
fn words(sql: &str) -> Vec<Word> {
    let mut words = Vec::new();
    let mut rest = sql.chars().peekable();
    while let Some(sign) = rest.next() {
        match sign {
            _ if sign.is_ascii_whitespace() => {}
            '-' if rest.peek() == Some(&'-') => {
                rest.by_ref().find(|sign| *sign == '\n');
            }
            '/' if rest.peek() == Some(&'*') => {
                rest.next();
                let mut last = ' ';
                for sign in rest.by_ref() {
                    if last == '*' && sign == '/' {
                        break;
                    }
                    last = sign;
                }
            }
            '\'' | '"' | '`' | '[' => {
                let end = if sign == '[' { ']' } else { sign };
                let mut text = String::new();
                while let Some(next) = rest.next() {
                    // Two quotes are one in the text.
                    if next == end && (end == ']' || rest.next_if_eq(&end).is_none()) {
                        break;
                    }
                    text.push(next);
                }
                words.push(match sign {
                    '\'' => Word::Text(text),
                    _ => Word::Name(text),
                });
            }
            _ if is_part_of_word(sign) => {
                let mut word = String::from(sign);
                while let Some(next) = rest.next_if(|next| is_part_of_word(*next)) {
                    word.push(next);
                }
                words.push(Word::Bare(word));
            }
            _ => words.push(Word::Sign(sign)),
        }
    }
    words
}

fn is_part_of_word(sign: char) -> bool {
    sign.is_ascii_alphanumeric() || matches!(sign, '_' | '$' | '.') || !sign.is_ascii()
}

/// Splits what is inside of the first parentheses at its commas. Returns it with what follows.
fn definitions(words: &[Word]) -> io::Result<(Vec<&[Word]>, &[Word])> {
    let open = words
        .iter()
        .position(|word| *word == Word::Sign('('))
        .ok_or_else(|| damaged("table without columns"))?;
    let (mut parts, mut start, mut depth) = (Vec::new(), open + 1, 0);
    for (at, word) in words.iter().enumerate().skip(open + 1) {
        match word {
            Word::Sign('(') => depth += 1,
            Word::Sign(')') if depth > 0 => depth -= 1,
            Word::Sign(')') => {
                parts.push(&words[start..at]);
                return Ok((parts, &words[at + 1..]));
            }
            Word::Sign(',') if depth == 0 => {
                parts.push(&words[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    Err(damaged("table without end"))
}

/// Tells whether these words follow each other somewhere.
fn has(words: &[Word], expected: &[&str]) -> bool {
    words
        .windows(expected.len())
        .any(|part| part.iter().zip(expected).all(|(word, name)| word.is(name)))
}

fn default(definition: &[Word]) -> Value {
    let at = definition.iter().position(|word| word.is("DEFAULT"));
    let is_text = |word: &Word| {
        let kind = match word {
            Word::Bare(kind) | Word::Name(kind) => kind.to_ascii_uppercase(),
            _ => return false,
        };
        ["CHAR", "CLOB", "TEXT"]
            .iter()
            .any(|name| kind.contains(name))
    };
    let after = at.map_or(&[][..], |at| &definition[at + 1..]);
    let (sign, after) = match after {
        [Word::Sign('-'), rest @ ..] => (-1, rest),
        [Word::Sign('+'), rest @ ..] => (1, rest),
        rest => (1, rest),
    };
    match after {
        [Word::Text(text), ..] => Value::Text(text.clone().into_bytes()),
        [Word::Bare(word), ..] => match word.parse::<i64>() {
            Ok(number) if definition.get(1).is_some_and(is_text) => {
                Value::Text((sign * number).to_string().into_bytes())
            }
            Ok(number) => Value::Integer(sign * number),
            Err(_) => Value::Null,
        },
        _ => Value::Null,
    }
}

pub fn columns(sql: &str) -> io::Result<Vec<Column>> {
    if sql.len() > MAX_TEXT {
        return Err(damaged("text of the table too long"));
    }
    let words = words(sql);
    let (definitions, options) = definitions(&words)?;
    // The lines of these tables are in an index.
    if has(options, &["WITHOUT", "ROWID"]) {
        return Err(damaged("table without line numbers"));
    }
    let mut columns: Vec<Column> = Vec::new();
    // Name of the column that a rule on the whole table makes the key.
    let mut key = None;
    let mut integers = Vec::new();
    for definition in definitions {
        let name = match definition {
            [] => return Err(damaged("column without a name")),
            [Word::Bare(word), ..]
                if ["CONSTRAINT", "PRIMARY", "UNIQUE", "CHECK", "FOREIGN"]
                    .iter()
                    .any(|rule| word.eq_ignore_ascii_case(rule)) =>
            {
                if has(definition, &["PRIMARY", "KEY"])
                    && let Ok((parts, _)) = self::definitions(definition)
                    && let [[Word::Bare(name) | Word::Name(name), ..]] = parts[..]
                {
                    key = Some(name.clone());
                }
                continue;
            }
            [Word::Bare(name) | Word::Name(name) | Word::Text(name), ..] => name.clone(),
            [Word::Sign(_), ..] => return Err(damaged("column without a name")),
        };
        // Some of these columns are not stored: the next ones would be read in the wrong place.
        if has(definition, &["AS"]) {
            return Err(damaged("computed column"));
        }
        let is_integer = definition.get(1).is_some_and(|kind| {
            kind.is("INTEGER")
                || matches!(kind, Word::Name(name) if name.eq_ignore_ascii_case("INTEGER"))
        }) && !matches!(
            definition.get(2),
            Some(Word::Bare(word)) if !["CONSTRAINT", "PRIMARY", "NOT", "NULL", "UNIQUE", "CHECK", "DEFAULT", "COLLATE", "REFERENCES"]
                .iter()
                .any(|rule| word.eq_ignore_ascii_case(rule))
        ) && definition.get(2) != Some(&Word::Sign('('));
        if is_integer {
            integers.push(columns.len());
        }
        let is_key =
            has(definition, &["PRIMARY", "KEY"]) && !has(definition, &["PRIMARY", "KEY", "DESC"]);
        let default = default(definition);
        if columns.len() == MAX_COLUMNS {
            return Err(damaged("too many columns"));
        }
        if matches!(&default, Value::Text(text) if text.len() > MAX_DEFAULT) {
            return Err(damaged("default value too long"));
        }
        columns.push(Column {
            is_line_number: is_integer && is_key,
            default,
            name,
        });
    }
    if let Some(key) = key {
        for at in integers {
            columns[at].is_line_number |= columns[at].name.eq_ignore_ascii_case(&key);
        }
    }
    Ok(columns)
}
