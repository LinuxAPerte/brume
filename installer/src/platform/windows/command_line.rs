//! Command lines that Windows keeps in a shortcut or in the registry, and starts later.

use std::path::Path;

/// A program and its options, each one between quotes.
pub fn command(program: &Path, options: &[String]) -> String {
    let program = format!("\"{}\"", program.display());
    if options.is_empty() {
        return program;
    }
    format!("{program} {}", self::options(options))
}

/// None of the options contains a quote: they are paths and fixed words.
pub fn options(options: &[String]) -> String {
    let quoted: Vec<_> = (options.iter())
        .map(|option| {
            // A single backslash before the last quote would hide it.
            let end = option.len() - option.trim_end_matches('\\').len();
            format!("\"{option}{}\"", "\\".repeat(end))
        })
        .collect();
    quoted.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_is_quoted() {
        let program = Path::new(r"C:\Jean été\uninstall.exe");
        assert_eq!(command(program, &[]), r#""C:\Jean été\uninstall.exe""#);
        assert_eq!(
            command(program, &["--places".into(), r"D:\".into()]),
            r#""C:\Jean été\uninstall.exe" "--places" "D:\\""#
        );
    }
}
