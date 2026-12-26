//! Tests of `build/interface.rs`, which puts the interface in one document.

use std::{fs, path::PathBuf, process};

use base64::{Engine, engine::general_purpose::STANDARD};
use sha2::{Digest, Sha256};

use super::{Icons, assembly::assemble, content};

const PAGE: &str = r#"<html>
  <head>
    <link rel="stylesheet" href="css/a.css">
    <script type="module" src="main.js"></script>
  </head>
  <body></body>
</html>
"#;

/// Assembles these files with a page that asks for `css/a.css` and `main.js`.
fn assembled(name: &str, files: &[(&str, &str)]) -> Result<String, String> {
    let root: PathBuf =
        std::env::temp_dir().join(format!("brume-interface-{}-{name}", process::id()));
    fs::create_dir_all(root.join("css")).unwrap();
    fs::write(root.join("index.html"), PAGE).unwrap();
    fs::write(root.join("css/a.css"), "a { src: url(\"../b.png\"); }").unwrap();
    for (path, text) in files {
        fs::write(root.join(path), text).unwrap();
    }
    let interface = assemble(&root);
    fs::remove_dir_all(&root).unwrap();
    interface.map(|interface| interface.page)
}

#[test]
fn the_page_needs_no_other_script_and_no_other_style_sheet() {
    let page = content("/index.html", &Icons::new(PathBuf::new()));
    let page = String::from_utf8(page.unwrap().body).unwrap();
    assert_eq!(page.matches("<script").count(), 1);
    assert_eq!(page.matches("<style").count(), 1);
    assert_eq!(page.matches("<link").count(), 0);
    assert!(!page.contains('\r'));
    assert!(!page.contains("url(\"../"));
}

/// The engine computes the same SHA-256 from what is between the two marks, and compares it with the policy.
#[test]
fn the_policy_accepts_the_script_and_the_style_sheet_of_the_page() {
    let interface = assemble(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("ui")).unwrap();
    let accepted = |start: &str, end: &str| {
        let text = interface.page.split_once(start).unwrap().1;
        let text = text.split_once(end).unwrap().0;
        format!("sha256-{}", STANDARD.encode(Sha256::digest(text)))
    };
    assert_eq!(accepted("<script>", "</script>"), interface.script);
    assert_eq!(accepted("<style>", "</style>"), interface.style);
    assert_eq!(env!("BRUME_SCRIPT"), interface.script);
    assert_eq!(env!("BRUME_STYLE"), interface.style);
}

#[test]
fn a_script_that_would_not_mean_the_same_stops_the_build() {
    let refused = |name, files: &[(&str, &str)], reason: &str| {
        let error = assembled(name, files).unwrap_err();
        assert!(error.contains(reason), "{name}: {error}");
    };
    let main = |text| ("main.js", text);
    refused(
        "missing",
        &[main("import { a } from \"./b.js\";")],
        "b.js: ",
    );
    refused(
        "unknown",
        &[
            main("import { a } from \"./b.js\";"),
            ("b.js", "const a = 1;"),
        ],
        "b.js has no `a`",
    );
    // The other scripts would keep its first value.
    refused("changing", &[main("export let a = 1;")], "main.js:1");
    refused("default", &[main("\nexport default 1;")], "main.js:2");
    refused(
        "later",
        &[main("const a = import(\"./b.js\");")],
        "main.js:1",
    );
    refused(
        "long",
        &[main("import {\n  a,\n} from \"./b.js\";")],
        "main.js:1",
    );
    refused("end", &[main("const a = \"</SCRIPT>\";")], "</script");
    // `main.js` runs after `b.js`, which asks for something that is not there yet.
    let b = "import { a } from \"./main.js\";";
    let cycle = |main| [("main.js", main), ("b.js", b)];
    let value = "import \"./b.js\";\nexport const a = 1;";
    refused("bare", &cycle(value), "main.js:1");
    let value = "import * as b from \"./b.js\";\nexport const a = 1;";
    refused("early", &cycle(value), "does not exist yet");
    let function = "import * as b from \"./b.js\";\nexport function a() {}";
    assembled("cycle", &cycle(function)).unwrap();
}

#[test]
fn the_addresses_of_a_style_sheet_start_from_the_page() {
    let page = assembled("addresses", &[("main.js", "")]).unwrap();
    assert!(page.contains("url(\"b.png\")"));
}

#[test]
fn each_icon_of_the_simple_style_is_drawn_in_cells_too() {
    let page = content("/index.html", &Icons::new(PathBuf::new())).unwrap();
    let page = String::from_utf8(page.body).unwrap();
    let mut names = page
        .split("<symbol id=\"icon-")
        .skip(1)
        .filter_map(|rest| rest.split('"').next());
    assert!(names.clone().count() > 100);
    let missing = names.find(|name| !page.contains(&format!("<symbol id=\"cell-{name}\"")));
    assert_eq!(missing, None);
}
