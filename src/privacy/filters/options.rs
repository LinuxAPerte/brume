//! Splits a network filter into its pattern and its options.

/// The pattern of a filter without `@@`, and its options as `(negated, name, value)`.
pub struct Parts<'a> {
    pub pattern: &'a str,
    pub options: Vec<(bool, &'a str, Option<&'a str>)>,
}

/// `$` also appears in patterns and in option values, so the options start at the last `$` that is
/// followed by something looking like an option.
pub fn split(filter: &str) -> Parts<'_> {
    let start = filter
        .rmatch_indices('$')
        .map(|(position, _)| position)
        .find(|position| starts_with_option(&filter[position + 1..]));
    let Some(start) = start else {
        return Parts {
            pattern: filter,
            options: Vec::new(),
        };
    };
    let options = filter[start + 1..].split(',').map(|option| {
        let (name, value) = match option.split_once('=') {
            Some((name, value)) => (name, Some(value)),
            None => (option, None),
        };
        match name.strip_prefix('~') {
            Some(name) => (true, name, value),
            None => (false, name, value),
        }
    });
    Parts {
        pattern: &filter[..start],
        options: options.collect(),
    }
}

fn starts_with_option(text: &str) -> bool {
    let text = text.strip_prefix('~').unwrap_or(text);
    let end = text
        .find(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_')
        .unwrap_or(text.len());
    end > 0 && (end == text.len() || text[end..].starts_with([',', '=']))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_options() {
        for (filter, pattern, options) in [
            ("||a.example^", "||a.example^", 0),
            ("||a.example^$script,~image", "||a.example^", 2),
            ("/ad$/", "/ad$/", 0),
            ("/ad$/$script", "/ad$/", 1),
            ("/pay$^$3p", "/pay$^", 1),
            ("$removeparam=x", "", 1),
            ("/a/$replace=/b/$1/", "/a/", 1),
        ] {
            let parts = split(filter);
            assert_eq!(parts.pattern, pattern, "{filter}");
            assert_eq!(parts.options.len(), options, "{filter}");
        }
    }

    #[test]
    fn reads_values_and_negations() {
        let options = split("x$~3p,domain=a.example|b.example").options;
        assert_eq!(
            options,
            [
                (true, "3p", None),
                (false, "domain", Some("a.example|b.example"))
            ]
        );
    }
}
