use std::{fs, process};

use super::*;

fn css(lines: &str, url: &str) -> String {
    let classes = ["banner".to_owned(), "header".to_owned()];
    let ids = ["top_ad".to_owned()];
    let cosmetics = Cosmetics::new(&[lines.to_owned()]);
    cosmetics.css_for(&mut cosmetics.page(url), &classes, &ids)
}

/// The hidden selectors, in alphabetical order.
fn hidden(lines: &str, url: &str) -> Vec<String> {
    css(lines, url)
        .lines()
        .filter_map(|rule| rule.strip_suffix("{display:none!important}"))
        .map(str::to_owned)
        .collect()
}

const LIST: &str = "##.banner\n##.absent\n###top_ad\n##[data-ad]\n##.header > .promo\n\
                    a.example##.own\nshop.*##.offer\nb.example#@#.banner\n~a.example##.other";

/// The library keeps the suffixes for the whole program, and the other tests give them: only another program is
/// like a start of Brume that finds what the lists became.
#[test]
fn what_was_kept_is_enough_for_a_start() {
    const KEPT: &str = "BRUME_TEST_KEPT_COSMETICS";
    if let Some(file) = std::env::var_os(KEPT) {
        let kept = Cosmetics::from_bytes(&fs::read(file).unwrap()).unwrap();
        let css = kept.css_for(&mut kept.page("https://www.a.example/x"), &[], &[]);
        return assert!(css.contains(".own"), "{css}");
    }
    let file = std::env::temp_dir().join(format!("brume-cosmetics-{}", process::id()));
    fs::write(&file, Cosmetics::new(&[LIST.to_owned()]).to_bytes()).unwrap();
    let name = concat!(module_path!(), "::what_was_kept_is_enough_for_a_start");
    let start = process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name.split_once("::").unwrap().1])
        .env(KEPT, &file)
        .output()
        .unwrap();
    fs::remove_file(file).unwrap();
    let said = String::from_utf8_lossy(&start.stdout);
    assert!(said.contains("ok. 1 passed"), "{said}");
}

#[test]
fn selects_the_filters_of_a_page() {
    assert_eq!(
        hidden(LIST, "https://www.a.example/x"),
        [
            "#top_ad",
            ".banner",
            ".header > .promo",
            ".own",
            "[data-ad]"
        ]
    );
    assert_eq!(
        hidden(LIST, "https://b.example/"),
        ["#top_ad", ".header > .promo", "[data-ad]"]
    );
    assert!(hidden(LIST, "https://shop.co.uk/").contains(&".offer".to_owned()));
    assert_eq!(css(LIST, "about:blank"), "");
    assert_eq!(css("", "https://a.example/"), "");
}

#[test]
fn follows_exceptions_for_whole_pages() {
    let page = "https://a.example/";
    for (exception, expected) in [
        ("@@||a.example^$generichide", vec![".own"]),
        ("@@||a.example^$ghide,script", vec![".own"]),
        ("@@||a.example^$elemhide", vec![]),
        ("@@||a.example^$ehide", vec![]),
        ("@@||a.example^$document", vec![]),
        ("@@||a.example^$specifichide,ghide", vec![]),
        (
            "@@||a.example^$shide",
            vec!["#top_ad", ".banner", ".header > .promo", "[data-ad]"],
        ),
    ] {
        assert_eq!(
            hidden(&format!("{LIST}\n{exception}"), page),
            expected,
            "{exception}"
        );
    }
    for ignored in [
        "@@||b.example^$elemhide",
        "@@||a.example^$ehide,badfilter\n@@||a.example^$ehide",
        "@@||a.example^$script",
        "@@||a.example^$document,removeparam",
        "@@||a.example^$doc,csp=worker-src 'none'",
        "@@||a.example^$document,badfilter\n@@||a.example^$document",
        "!#if env_firefox\n@@||a.example^$ehide\n!#endif",
    ] {
        assert_eq!(
            hidden(&format!("{LIST}\n{ignored}"), page).len(),
            5,
            "{ignored}"
        );
    }
}

#[test]
fn a_page_that_grows_only_receives_what_is_new() {
    let lines = "##.banner\n##.header\n##[data-ad]\n#@#.gone\n##.gone\na.example##.own\n\
        a.example#@#.kept\n##.kept\na.example##.banner:style(top: 0 !important)";
    let cosmetics = Cosmetics::new(&[lines.to_owned()]);
    let mut page = cosmetics.page("https://a.example/");
    let mut add = |class: &str| cosmetics.css_for(&mut page, &[class.to_owned()], &[]);
    let style = ".banner{top: 0 !important}\n";
    assert_eq!(
        add("unknown"),
        format!(".own{{{HIDE}}}\n[data-ad]{{{HIDE}}}\n{style}")
    );
    for nothing in ["unknown", "kept", "gone"] {
        assert_eq!(add(nothing), "", "{nothing}");
    }
    // The style of the site stays the last one: at equal weight, it wins.
    assert_eq!(add("banner"), format!(".banner{{{HIDE}}}\n{style}"));
    assert_eq!(add("header"), format!(".header{{{HIDE}}}\n{style}"));
}

#[test]
fn two_addresses_of_a_site_say_the_same_unless_an_exception_names_one() {
    let lines = format!("{LIST}\n@@||a.example/quiet^$elemhide\n@@||a.example/own^$ghide");
    let cosmetics = Cosmetics::new(&[lines]);
    let first = cosmetics.page("https://a.example/");
    assert!(first.is_same(&cosmetics.page("https://a.example/other?page=2")));
    for other in [
        "https://a.example/quiet",
        "https://a.example/own",
        "https://b.example/",
    ] {
        assert!(!first.is_same(&cosmetics.page(other)), "{other}");
    }
}

#[test]
fn cancels_a_selector_everywhere() {
    let lines = "##.banner\na.example##.banner\n##.header\n#@#.banner";
    assert_eq!(hidden(lines, "https://a.example/"), [".header"]);
}

#[test]
fn applies_styles() {
    assert_eq!(
        css(
            "a.example##body:style(overflow: auto !important)",
            "https://a.example/"
        ),
        "body{overflow: auto !important}\n"
    );
}

#[test]
fn drops_what_could_break_the_style_sheet() {
    for selector in [
        ".a{}",
        ".a } .b",
        ".a</style>",
        ".a /*",
        ".a:not(.b",
        ".a)",
        ".a[b=\"c]",
        ".a[b='c",
        ".a\\",
        "@import 'x'",
        "+js(x)",
        "^script",
        "> .a",
        ".a:has-text(b)",
        ".a:has(.b:upward(1))",
        ".a:remove()",
        "body:style(background: url(//b.example))",
        "body:style(background: u\\72l(//b.example))",
        "body:style(color: red; } .a { color: red)",
    ] {
        let lines = format!("a.example##{selector}\n##{selector}\n##.header");
        assert_eq!(
            css(&lines, "https://a.example/"),
            ".header{display:none!important}\n",
            "{selector}"
        );
    }
    for selector in [
        ".a:not(.b):has(> .c)",
        "a[href=\"x)\"]",
        ".a\\:b",
        "div:nth-child(2n + 1)",
    ] {
        let lines = format!("a.example##{selector}");
        assert_eq!(hidden(&lines, "https://a.example/"), [selector]);
    }
}

#[test]
fn can_change_threads() {
    fn is_shareable<T: Send + Sync>() {}
    is_shareable::<Cosmetics>();
}
