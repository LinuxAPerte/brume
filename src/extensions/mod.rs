//! The extensions of the stores, read and checked before the engine sees them. Nothing here speaks to the network, to the
//! engine or to the interface. `docs/extensions.md` tells what was learnt before.

pub mod adapt;
mod archive;
mod crx;
pub mod links;
mod names;
pub mod package;
pub mod rights;
#[cfg(test)]
mod samples;
#[cfg(test)]
#[path = "../../tests/extensions/signed.rs"]
mod signed;
mod texts;

/// Tells whether a version comes after another one. Neither does when one of them cannot be read.
pub fn is_newer(version: &str, than: &str) -> bool {
    matches!((numbers(version), numbers(than)), (Some(new), Some(old)) if new > old)
}

/// The one to four numbers of a version. Those left out are zeros: the store of Edge writes `1.2.0.0` for `1.2`.
fn numbers(version: &str) -> Option<[u32; 4]> {
    let mut numbers = [0; 4];
    for (index, part) in version.split('.').enumerate() {
        // It is also the name of a folder.
        if part.len() > 10 || !part.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        *numbers.get_mut(index)? = part.parse().ok()?;
    }
    Some(numbers)
}

#[cfg(test)]
mod tests {
    use super::is_newer;

    #[test]
    fn versions_are_compared_number_by_number() {
        for (new, old) in [("1.10", "1.9"), ("2", "1.9.9.9"), ("1.0.0.1", "1")] {
            assert!(is_newer(new, old), "{new} {old}");
            assert!(!is_newer(old, new), "{old} {new}");
        }
        for (one, other) in [
            ("2026.1228.1533.0", "2026.1228.1533"),
            ("1.2.3.4.5", "1"),
            ("1..2", "0"),
            ("+2", "1"),
            ("", "0"),
            ("9999999999", "1"),
            ("00000000002", "1"),
        ] {
            assert!(!is_newer(one, other), "{one} {other}");
            assert!(!is_newer(other, one), "{other} {one}");
        }
    }
}
