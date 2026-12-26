//! The values of a line.

use std::io;

use super::damaged;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Integer(i64),
    Real(f64),
    /// Not always valid text: a site chooses the bytes of its cookies.
    Text(Vec<u8>),
    Blob(Vec<u8>),
}

impl Value {
    pub fn integer(&self) -> Option<i64> {
        match self {
            Self::Integer(value) => Some(*value),
            _ => None,
        }
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            Self::Text(bytes) => std::str::from_utf8(bytes).ok(),
            _ => None,
        }
    }
}

impl From<&str> for Value {
    fn from(text: &str) -> Self {
        Self::Text(text.into())
    }
}

/// Reads a number of variable length at `at`, and moves `at` after it.
pub fn varint(bytes: &[u8], at: &mut usize) -> io::Result<u64> {
    let mut value = 0;
    for turn in 0..9 {
        let byte = *bytes.get(*at).ok_or_else(|| damaged("cut number"))?;
        *at += 1;
        if turn == 8 {
            return Ok(value << 8 | u64::from(byte));
        }
        value = value << 7 | u64::from(byte & 0x7f);
        if byte < 0x80 {
            break;
        }
    }
    Ok(value)
}

pub fn size(bytes: &[u8], at: &mut usize) -> io::Result<usize> {
    usize::try_from(varint(bytes, at)?).map_err(|_| damaged("too large"))
}

/// Reads the first values of a line, `most` at the most. A line written before a column was added has fewer.
pub fn decode(content: &[u8], most: usize) -> io::Result<Vec<Value>> {
    let mut at = 0;
    let header = size(content, &mut at)?;
    if header < at || header > content.len() {
        return Err(damaged("line with a wrong header"));
    }
    let mut data = &content[header..];
    let mut values = Vec::new();
    while at < header && values.len() < most {
        let kind = varint(&content[..header], &mut at)?;
        let length = match kind {
            0 | 8 | 9 => 0,
            1..=4 => kind as usize,
            5 => 6,
            6 | 7 => 8,
            10 | 11 => return Err(damaged("unknown kind of value")),
            _ => usize::try_from((kind - 12) / 2).map_err(|_| damaged("too large"))?,
        };
        let (bytes, rest) = data
            .split_at_checked(length)
            .ok_or_else(|| damaged("cut value"))?;
        data = rest;
        values.push(match kind {
            0 => Value::Null,
            1..=6 => {
                // The first byte carries the sign.
                let first = i64::from(bytes[0] as i8);
                let rest = bytes[1..].iter();
                Value::Integer(rest.fold(first, |all, byte| all << 8 | i64::from(*byte)))
            }
            7 => Value::Real(f64::from_be_bytes(bytes.try_into().unwrap_or_default())),
            8 => Value::Integer(0),
            9 => Value::Integer(1),
            _ if kind % 2 == 0 => Value::Blob(bytes.to_vec()),
            _ => Value::Text(bytes.to_vec()),
        });
    }
    Ok(values)
}

pub fn write_varint(value: u64, out: &mut Vec<u8>) {
    if value >> 56 != 0 {
        // Nine bytes: the last one is whole.
        for turn in (0..8).rev() {
            out.push((value >> (8 + 7 * turn)) as u8 | 0x80);
        }
        return out.push(value as u8);
    }
    let digits = (1..8).rev().filter(|turn| value >> (7 * turn) != 0);
    for turn in digits {
        out.push((value >> (7 * turn)) as u8 | 0x80);
    }
    out.push(value as u8 & 0x7f);
}

pub fn encode(values: &[Value]) -> Vec<u8> {
    let (mut kinds, mut data) = (Vec::new(), Vec::new());
    for value in values {
        let kind = match value {
            Value::Null => 0,
            Value::Integer(0) => 8,
            Value::Integer(1) => 9,
            Value::Integer(value) => {
                let fits = |bytes: u32| {
                    let spare = 64 - 8 * bytes;
                    value << spare >> spare == *value
                };
                let (kind, length) = [(1, 1), (2, 2), (3, 3), (4, 4), (5, 6)]
                    .into_iter()
                    .find(|(_, length)| fits(*length))
                    .unwrap_or((6, 8));
                data.extend(&value.to_be_bytes()[8 - length as usize..]);
                kind
            }
            Value::Real(value) => {
                data.extend(value.to_be_bytes());
                7
            }
            Value::Blob(bytes) | Value::Text(bytes) => {
                data.extend(bytes);
                let is_text = matches!(value, Value::Text(_));
                12 + 2 * bytes.len() as u64 + u64::from(is_text)
            }
        };
        write_varint(kind, &mut kinds);
    }
    // The size of the header counts itself.
    let mut own = 1;
    let header = loop {
        let mut size = Vec::new();
        write_varint((kinds.len() + own) as u64, &mut size);
        if size.len() == own {
            break size;
        }
        own = size.len();
    };
    [header, kinds, data].concat()
}
