//! Checks that the engine accepts a regular expression. It uses RE2, which has no lookaround and no
//! backreference, and allows about 2 KB per compiled expression. A syntax error makes the engine
//! reject the whole rule file, so only well-known constructs are accepted.

/// Size of the largest program that fits, measured with the engine.
const MAX_INSTRUCTIONS: usize = 113;
const MAX_REPETITIONS: usize = 1000;
const MAX_NESTING: usize = 20;

pub fn is_supported(source: &str, match_case: bool) -> bool {
    let mut scanner = Scanner {
        rest: source.as_bytes(),
        match_case,
        nesting: 0,
    };
    let anchored = source.starts_with('^');
    match scanner.alternatives() {
        Some(size) if scanner.rest.is_empty() => {
            // The engine searches for a literal prefix without compiling it.
            let saved = if anchored { literal_prefix(source) } else { 0 };
            let search_loop = usize::from(!anchored);
            size + search_loop <= MAX_INSTRUCTIONS + saved
        }
        _ => false,
    }
}

/// Number of instructions saved by `^` and the plain characters that follow it.
fn literal_prefix(source: &str) -> usize {
    let mut length = 1;
    let mut rest = &source.as_bytes()[1..];
    loop {
        let after = match rest {
            [b'\\', c, after @ ..] if c.is_ascii_punctuation() => after,
            [c, after @ ..] if !b"\\[](){}.*+?|^$".contains(c) => after,
            _ => return length,
        };
        if let Some(b'*' | b'+' | b'?' | b'{') = after.first() {
            return length;
        }
        length += 1;
        rest = after;
    }
}

/// Every method returns the size of the compiled expression, or `None` if it is not supported.
struct Scanner<'a> {
    rest: &'a [u8],
    match_case: bool,
    nesting: usize,
}

impl Scanner<'_> {
    fn next(&mut self) -> Option<u8> {
        let (first, rest) = self.rest.split_first()?;
        self.rest = rest;
        Some(*first)
    }

    fn eat(&mut self, token: &[u8]) -> bool {
        let rest = self.rest.strip_prefix(token);
        self.rest = rest.unwrap_or(self.rest);
        rest.is_some()
    }

    fn alternatives(&mut self) -> Option<usize> {
        let mut size = self.sequence()?;
        while self.eat(b"|") {
            size += 1 + self.sequence()?;
        }
        Some(size)
    }

    fn sequence(&mut self) -> Option<usize> {
        let mut size = 0;
        while !matches!(self.rest.first(), None | Some(b'|' | b')')) {
            let (atom, repeatable) = self.atom()?;
            size += if repeatable {
                self.repetition(atom)?
            } else {
                atom
            };
        }
        Some(size)
    }

    /// An atom and whether it can be repeated. A stray `*`, `+`, `?` or `{` is refused here.
    fn atom(&mut self) -> Option<(usize, bool)> {
        match self.next()? {
            b'(' => {
                self.nesting += 1;
                let plain = self.eat(b"?:") || self.rest.first() != Some(&b'?');
                if !plain || self.nesting > MAX_NESTING {
                    return None;
                }
                let size = self.alternatives()?;
                self.nesting -= 1;
                self.eat(b")").then_some((size, true))
            }
            b'[' => Some((self.class()?, true)),
            b'^' | b'$' => Some((1, false)),
            b'.' => Some((3, true)),
            b'\\' => match self.next()? {
                b'b' | b'B' => Some((1, false)),
                c => Some((size_of(&escaped(c)?), true)),
            },
            b'*' | b'+' | b'?' | b'{' => None,
            c => (c == b' ' || c.is_ascii_graphic()).then_some((1, true)),
        }
    }

    fn repetition(&mut self, atom: usize) -> Option<usize> {
        let size = match self.rest.first() {
            Some(b'*' | b'+' | b'?') => {
                self.next();
                atom + 1
            }
            Some(b'{') => {
                self.next();
                let end = self.rest.iter().position(|byte| *byte == b'}')?;
                let bounds = std::str::from_utf8(&self.rest[..end]).ok()?;
                self.rest = &self.rest[end + 1..];
                repeated(atom, bounds)?
            }
            _ => return Some(atom),
        };
        self.eat(b"?");
        // `a**` is an error for RE2, unlike in some other engines.
        (!matches!(self.rest.first(), Some(b'*' | b'+' | b'?' | b'{'))).then_some(size)
    }

    fn class(&mut self) -> Option<usize> {
        let negated = self.eat(b"^");
        let mut set = [false; 256];
        // `[]` means different things in different engines.
        if self.rest.first() == Some(&b']') {
            return None;
        }
        while !self.eat(b"]") {
            let first = match self.next()? {
                b'\\' => {
                    let bytes = escaped(self.next()?)?;
                    let single = bytes.iter().filter(|present| **present).count() == 1;
                    merge(&mut set, &bytes);
                    match bytes.iter().position(|present| *present) {
                        Some(byte) if single => byte,
                        _ if self.rest.first() == Some(&b'-')
                            && self.rest.get(1) != Some(&b']') =>
                        {
                            return None;
                        }
                        _ => continue,
                    }
                }
                b'[' if self.rest.first() == Some(&b':') => return None,
                c if c == b' ' || c.is_ascii_graphic() => usize::from(c),
                _ => return None,
            };
            set[first] = true;
            if self.rest.first() == Some(&b'-') && self.rest.get(1) != Some(&b']') {
                self.next();
                let last = match self.next()? {
                    b'\\' => self.next().filter(u8::is_ascii_punctuation)?,
                    c => c,
                };
                let last = usize::from(last);
                if last < first || last > 126 {
                    return None;
                }
                set[first..=last].fill(true);
            }
        }
        if !self.match_case {
            for lower in b'a'..=b'z' {
                let (lower, upper) = (usize::from(lower), usize::from(lower.to_ascii_uppercase()));
                let present = set[lower] || set[upper];
                (set[lower], set[upper]) = (present, present);
            }
        }
        if negated {
            set.iter_mut().for_each(|present| *present = !*present);
        }
        Some(size_of(&set))
    }
}

/// Size of a set of characters: one instruction per range, and one to choose between two ranges.
/// When both cases of every letter are present, the lowercase ranges are enough.
fn size_of(set: &[bool; 256]) -> usize {
    let folds =
        (b'a'..=b'z').all(|c| set[usize::from(c)] == set[usize::from(c.to_ascii_uppercase())]);
    let is_uppercase = |start: usize| {
        let length = set[start..].iter().take_while(|present| **present).count();
        start >= usize::from(b'A') && start + length <= usize::from(b'Z') + 1
    };
    let ranges = (0..256)
        .filter(|&byte| set[byte] && (byte == 0 || !set[byte - 1]))
        .filter(|&start| !folds || !is_uppercase(start))
        .count();
    (2 * ranges).saturating_sub(1).max(1)
}

fn merge(set: &mut [bool; 256], other: &[bool; 256]) {
    for (present, other) in set.iter_mut().zip(other) {
        *present |= other;
    }
}

/// Characters matched by `\c`, for the escapes that mean the same in JavaScript and RE2.
fn escaped(c: u8) -> Option<[bool; 256]> {
    let matches: fn(u8) -> bool = match c {
        b'd' | b'D' => |byte| byte.is_ascii_digit(),
        b'w' | b'W' => |byte| byte.is_ascii_alphanumeric() || byte == b'_',
        b's' | b'S' => |byte| matches!(byte, b'\t' | b'\n' | b'\x0c' | b'\r' | b' '),
        c if c.is_ascii_punctuation() => |_| false,
        _ => return None,
    };
    let mut set = [false; 256];
    for byte in 0..=255 {
        set[usize::from(byte)] = matches(byte) != c.is_ascii_uppercase();
    }
    if c.is_ascii_punctuation() {
        set[usize::from(c)] = true;
    }
    Some(set)
}

/// Size of `atom{bounds}`.
fn repeated(atom: usize, bounds: &str) -> Option<usize> {
    let number = |text: &str| -> Option<usize> {
        let digits = text.bytes().all(|byte| byte.is_ascii_digit());
        let value = text.parse().ok()?;
        (digits && value <= MAX_REPETITIONS).then_some(value)
    };
    match bounds.split_once(',') {
        None => Some(atom * number(bounds)?),
        Some((min, "")) => Some(atom * number(min)?.max(1) + 1),
        Some((min, max)) => {
            let (min, max) = (number(min)?, number(max)?);
            let optional = max.checked_sub(min)?;
            Some(atom * min + (atom + 1) * optional)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_common_expressions() {
        for source in [
            r"^https?:\/\/[a-z]{8,15}\.example\/",
            r"\/(ads|pub)[-_]?\d+\.js$",
            r"^https:\/\/(?:www\.)?[^/]+\/\w+\?id=",
            r"[\w-]{3,}\bfoo",
            r"[^\s\/]+?",
            "a|b",
            r"a[*+.]\{",
        ] {
            assert!(is_supported(source, false), "{source}");
        }
    }

    #[test]
    fn refuses_what_the_engine_refuses() {
        for source in [
            r"(?=a)b",
            r"(?!a)b",
            r"(?<name>a)",
            r"(a)\1",
            r"\u0041",
            r"\p{L}",
            r"\k",
            "a**",
            "a++",
            "a{2}{3}",
            "a{1001}",
            "a{3,2}",
            "a{,3}",
            "(a",
            "a)",
            "[a",
            "[b-a]",
            "[[:alpha:]]",
            "[]a]",
            "*a",
            "a|*",
            "é",
            "a\\",
        ] {
            assert!(!is_supported(source, false), "{source}");
        }
        assert!(!is_supported(&"(".repeat(10_000), false));
    }

    /// Limits measured with `isRegexSupported`.
    #[test]
    fn estimates_the_compiled_size() {
        let largest = |atom: &str| {
            let fits = |count: &usize| is_supported(&format!("^{atom}{{{count}}}"), false);
            (1..200).take_while(fits).count()
        };
        assert_eq!(largest("[a-z]"), 113);
        assert_eq!(largest("[0-9a-z]"), 37);
        assert_eq!(largest("[^/]"), 37);
        assert_eq!(largest(r"\w"), 22);
        assert_eq!(largest("."), 37);
        assert!(is_supported(&"a".repeat(112), false));
        assert!(!is_supported(&"a".repeat(113), false));
        assert!(is_supported(&format!("^{}", "a".repeat(300)), false));
        assert!(is_supported("^[a-z]{1,57}", false) && !is_supported("^[a-z]{1,58}", false));
    }
}
