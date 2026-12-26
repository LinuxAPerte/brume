//! Preprocessor directives of uBlock Origin (`!#if`, `!#else`, `!#endif`).

/// Directives that are true here. Everything else (`env_firefox`, `env_mobile`, `ext_ubol`,
/// `cap_*`, `adguard*`, unknown names) is false.
const TRUE_NAMES: [&str; 2] = ["env_chromium", "true"];

struct Block {
    parent_active: bool,
    active: bool,
}

/// Trimmed lines of a list, without the comments and the parts meant for other blockers.
/// `!#include` is ignored: sub-lists are downloaded separately.
pub fn active_lines(list: &str) -> Vec<&str> {
    let mut blocks: Vec<Block> = Vec::new();
    let mut lines = Vec::new();
    for line in list.lines().map(str::trim) {
        let active = blocks.last().is_none_or(|block| block.active);
        if let Some(directive) = line.strip_prefix("!#") {
            if let Some(condition) = directive.strip_prefix("if ") {
                blocks.push(Block {
                    parent_active: active,
                    active: active && is_true(condition),
                });
            } else if directive.starts_with("else") {
                if let Some(block) = blocks.last_mut() {
                    block.active = block.parent_active && !block.active;
                }
            } else if directive.starts_with("endif") {
                blocks.pop();
            }
        } else if active && !line.is_empty() && !line.starts_with(['!', '[']) {
            lines.push(line);
        }
    }
    lines
}

/// A malformed condition is false.
fn is_true(condition: &str) -> bool {
    /// Also bounds the nesting of parentheses.
    const MAX_LENGTH: usize = 500;

    let mut parser = Condition { rest: condition };
    condition.len() <= MAX_LENGTH
        && parser.any() == Some(true)
        && parser.rest.trim_start().is_empty()
}

struct Condition<'a> {
    rest: &'a str,
}

impl Condition<'_> {
    fn eat(&mut self, token: &str) -> bool {
        let rest = self.rest.trim_start().strip_prefix(token);
        self.rest = rest.unwrap_or(self.rest);
        rest.is_some()
    }

    fn any(&mut self) -> Option<bool> {
        let mut value = self.all()?;
        while self.eat("||") {
            value |= self.all()?;
        }
        Some(value)
    }

    fn all(&mut self) -> Option<bool> {
        let mut value = self.operand()?;
        while self.eat("&&") {
            value &= self.operand()?;
        }
        Some(value)
    }

    fn operand(&mut self) -> Option<bool> {
        if self.eat("!") {
            return self.operand().map(|value| !value);
        }
        if self.eat("(") {
            let value = self.any()?;
            return self.eat(")").then_some(value);
        }
        let rest = self.rest.trim_start();
        let end = rest
            .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .unwrap_or(rest.len());
        let (name, rest) = rest.split_at(end);
        self.rest = rest;
        (!name.is_empty()).then(|| TRUE_NAMES.contains(&name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_filters_only() {
        let list = "[Adblock Plus 2.0]\n! Title: x\n\n  ||a.example^  \n!#include other.txt\n##.ad";
        assert_eq!(active_lines(list), ["||a.example^", "##.ad"]);
    }

    #[test]
    fn follows_nested_conditions() {
        let list = "!#if env_chromium\na\n!#if env_firefox\nb\n!#else\nc\n!#endif\n!#else\nd\n\
                    !#if env_chromium\ne\n!#else\nf\n!#endif\n!#endif\ng\n!#endif\nh";
        assert_eq!(active_lines(list), ["a", "c", "g", "h"]);
    }

    #[test]
    fn evaluates_expressions() {
        for condition in [
            "env_chromium",
            "!env_firefox",
            "env_chromium && !env_mobile",
            "ext_ubol || env_chromium",
            "!(env_firefox || env_mobile) && !cap_html_filtering",
            "!!true",
        ] {
            assert!(is_true(condition), "{condition}");
        }
        for condition in [
            "",
            "ext_ubol",
            "cap_user_stylesheet",
            "adguard",
            "env_firefox || env_mobile && env_chromium",
            "(env_chromium",
            "!(env_firefox",
            "((env_chromium",
            "!",
            "env_chromium &&",
            "env_chromium env_chromium",
        ] {
            assert!(!is_true(condition), "{condition}");
        }
    }
}
