//! The answers are the ones of the crate `psl`, which has the same list as a very large program.

use std::collections::BTreeSet;

use addr::parser::DomainName;
use url::Host;

use super::*;
use crate::storage::sqlite::attack::turns;

const LIST: &str = include_str!("list.txt");

/// `*.futurecms.at` makes `ex.futurecms.at` a public suffix. `psl` forgets it when the list also has a rule under
/// it, here `*.ex.futurecms.at`. The official rule separates more sites, and never fewer.
const FORGOTTEN: [&str; 25] = [
    "ap-north-1.r.cloud.int.apple",
    "ap-south-1.r.cloud.int.apple",
    "ap-south-2.r.cloud.int.apple",
    "eu-central-1.r.cloud.int.apple",
    "eu-north-1.r.cloud.int.apple",
    "ex.futurecms.at",
    "in.futurecms.at",
    "mtls.run.app",
    "oci.customer-oci.com",
    "ocp.customer-oci.com",
    "ocs.customer-oci.com",
    "privatelink.snowflake.app",
    "r.cloud.int.apple",
    "shared.atlassian-3p-us-gov-mod.com",
    "shared.atlassian-3p.com",
    "shared.atlassian-isolated-3p.com",
    "svc.firenet.ch",
    "teams.replit.dev",
    "us-central-1.r.cloud.int.apple",
    "us-central-2.r.cloud.int.apple",
    "us-east-1.r.cloud.int.apple",
    "us-east-2.r.cloud.int.apple",
    "us-west-1.r.cloud.int.apple",
    "us-west-2.r.cloud.int.apple",
    "us-west-3.r.cloud.int.apple",
];

fn rules() -> impl Iterator<Item = &'static str> {
    let lines = LIST.lines();
    lines.filter(|line| !line.is_empty() && !line.starts_with("//"))
}

/// The name of a rule, without its sign.
fn name_of(rule: &str) -> &str {
    rule.trim_start_matches(['!', '*', '.'])
}

/// Compares everything that is said of this name.
fn is_same(name: &str) -> bool {
    let ours = suffix(name).map(|it| (&name.as_bytes()[name.len() - it.length..], it.is_known));
    let theirs = psl::suffix(name.as_bytes()).map(|it| (it.as_bytes(), it.is_known()));
    let our_domain = domain(name).map(|(domain, _)| domain.as_bytes());
    let their_domain = psl::domain(name.as_bytes()).map(|domain| domain.as_bytes());

    let list = addr::psl::List;
    let (their_length, is_theirs_public) = match list.parse_domain_name(name) {
        Err(_) => (name.len(), !name.contains('.')),
        Ok(name) => (
            name.root().unwrap_or_else(|| name.suffix()).len(),
            name.root().is_none(),
        ),
    };
    ours == theirs
        && our_domain == their_domain
        && Resolver.get_host_domain(name) == (name.len() - their_length, name.len())
        && Resolver.is_public_suffix(name) == is_theirs_public
}

#[test]
fn every_rule_gives_the_same_as_psl() {
    let (mut tried, mut different) = (0, BTreeSet::new());
    for rule in rules() {
        let name = name_of(rule);
        // The names above the one of the rule, too.
        let ends = name.match_indices('.').map(|(at, _)| &name[at + 1..]);
        for end in ends.chain([name]) {
            for start in ["", "a.", "b.a.", "www.", ".", "é."] {
                for name in [format!("{start}{end}"), format!("{start}{end}.")] {
                    let upper = (start == "a.").then(|| name.to_uppercase());
                    for name in upper.into_iter().chain([name]) {
                        tried += 1;
                        if !is_same(&name) {
                            different.insert(name.trim_end_matches('.').to_owned());
                        }
                    }
                }
            }
        }
    }
    assert!(tried > 300_000, "{tried}");
    assert!(different.iter().eq(FORGOTTEN.iter()), "{different:?}");
}

/// The engines write the names in ASCII. `build.rs` does the same with the ones of the list.
#[test]
fn names_in_every_language_are_known_as_the_engines_write_them() {
    let mut tried = 0;
    for rule in rules().filter(|rule| !rule.is_ascii()) {
        for start in ["", "a.", "b.a.", "été.a."] {
            let name = format!("{start}{}", name_of(rule));
            let Ok(Host::Domain(ascii)) = Host::parse(&name) else {
                panic!("{name}");
            };
            assert!(ascii.contains("xn--") && is_same(&ascii), "{ascii}");
            let parts = |text: &str| {
                suffix(text).map(|it| {
                    let end = &text[text.len() - it.length..];
                    (end.split('.').count(), it.is_known)
                })
            };
            assert_eq!(parts(&ascii), parts(&name), "{name}");
            assert!(suffix(&ascii).unwrap().is_known, "{name}");
            tried += 1;
        }
    }
    assert!(tried > 1800, "{tried}");
}

#[test]
fn names_at_random_give_the_same_as_psl() {
    let turns = turns(100_000, 10_000_000);
    let mut parts: Vec<_> = rules().flat_map(|rule| rule.split('.')).collect();
    parts.sort();
    parts.dedup();
    let names: Vec<_> = rules().map(name_of).collect();
    let odd = [
        "", "1", "255", "0x7f", "nan", "inf", "1e5", "-a", "a-", "a_b", "[::1]", "É", "xn--p1ai",
        "ß", " ",
    ];
    let long = "x".repeat(70);
    let mut seed = 0x2545_f491_4f6c_dd1d_u64;
    let mut dice = |limit: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as usize % limit
    };
    let mut known = 0;
    for _ in 0..turns {
        let mut name: Vec<&str> = Vec::new();
        for _ in 0..dice(5) {
            name.push(match dice(12) {
                0 => odd[dice(odd.len())],
                1 if dice(20) == 0 => &long,
                _ => parts[dice(parts.len())],
            });
        }
        if dice(3) != 0 {
            name.push(names[dice(names.len())]);
        }
        let mut name = name.join(".");
        match dice(20) {
            0 => name.push('.'),
            1 => name = name.to_uppercase(),
            _ => {}
        }
        known += usize::from(suffix(&name).is_some_and(|it| it.is_known));
        let whole = name.trim_end_matches('.');
        assert!(is_same(&name) || FORGOTTEN.contains(&whole), "{name}");
    }
    assert!(known > turns / 2 && known < turns, "{known}");
}

#[test]
fn addresses_in_numbers_give_the_same_as_psl() {
    for name in [
        "127.0.0.1",
        "127.0.0.1.",
        "::1",
        "[::1]",
        "[2001:db8::1]",
        "1.1",
        "0x7f.1",
        "2130706433",
        "localhost",
        "router.lan",
        "",
        ".",
        "..",
        "a",
        "a.",
        "com",
        "com.",
        ".com",
        "a..com",
        "a.com:80",
    ] {
        assert!(is_same(name), "{name}");
    }
}
