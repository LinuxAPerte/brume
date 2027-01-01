use std::process::Command;

use serde_json::json;

use super::*;
use crate::extensions::{package::from_file, samples::zip};

fn adapted(background: Value, files: &[(&str, &[u8])]) -> Package {
    let manifest =
        json!({"manifest_version": 3, "name": "Test", "version": "1", "background": background});
    let manifest = manifest.to_string();
    let files = [&[("manifest.json", manifest.as_bytes())], files].concat();
    let mut package = from_file(zip(&files)).ok().unwrap();
    adapt(&mut package).unwrap();
    package
}

fn text(package: &Package, name: &str) -> String {
    String::from_utf8(package.text(name).unwrap()).unwrap()
}

#[test]
fn the_shim_comes_before_every_script_of_a_page() {
    const S: &str = "<script src=\"a.js\"></script>";
    let tag = str::from_utf8(TAG).unwrap();
    for (before, after) in [
        (
            "<!DOCTYPE html><html lang=\"fr\"><head>",
            format!("<meta charset=\"utf-8\">{S}"),
        ),
        (
            "\u{feff}\n<!-- <head> <script> -->\n<!doctype html>\n<HTML\nlang=fr >\n<HEAD>",
            S.into(),
        ),
        (
            "<!DOCTYPE html><html data-a=\"a>b\" data-b='\">'>",
            format!("<body>{S}"),
        ),
        ("<!DOCTYPE html>", format!("<header>{S}</header>")),
        (
            "<?xml version=\"1.0\"?><html xmlns=\"http://www.w3.org/1999/xhtml\"><head>",
            S.into(),
        ),
        ("", S.to_uppercase()),
        ("", format!("<!-- never closed {S}")),
        (
            "<html>",
            format!("<head never closed {S}\"").replace('>', ""),
        ),
    ] {
        let page = format!("{before}{after}");
        let package = adapted(json!({}), &[("a/B.HTML", page.as_bytes())]);
        assert_eq!(text(&package, "a/B.HTML"), format!("{before}{tag}{after}"));
    }
}

#[test]
fn what_is_not_a_page_with_a_script_does_not_change() {
    let files: [(&str, &[u8]); 4] = [
        ("piece.html", b"<li>{{name}}</li>"),
        ("empty.html", b""),
        ("a.js", b"'<html><script>'"),
        ("html", b"<script>"),
    ];
    let package = adapted(json!({}), &files);
    for (name, content) in files {
        assert_eq!(package.text(name).unwrap(), content, "{name}");
    }
    assert_eq!(package.text(SHIM).unwrap(), TEXT.as_bytes());
}

#[test]
fn the_background_code_starts_after_the_shim() {
    for (background, start, code) in [
        (
            json!({"service_worker": "background.js"}),
            "brume-start.js",
            "importScripts(\"/brume-first.js\", \"/brume-shim.js\", \"background.js\");\n",
        ),
        (
            json!({"service_worker": "./js/b/a \"b\"#1.js", "type": "classic"}),
            "js/b/brume-start.js",
            "importScripts(\"/brume-first.js\", \"/brume-shim.js\", \"a%20%22b%22%231.js\");\n",
        ),
        (
            json!({"service_worker": "/js/background.js", "type": "module"}),
            "js/brume-start.js",
            "import \"/brume-first.js\";\nimport \"/brume-shim.js\";\nimport \"./background.js\";\n",
        ),
    ] {
        let package = adapted(background.clone(), &[]);
        let mut expected = background;
        expected["service_worker"] = start.into();
        assert_eq!(package.manifest()["background"], expected);
        assert_eq!(text(&package, start), code);
    }
    let package = adapted(json!({}), &[]);
    assert!(package.files().all(|name| !name.contains(START)));
}

#[test]
fn an_extension_is_new_until_brume_says_the_contrary() {
    let package = adapted(json!({"service_worker": "a.js"}), &[]);
    assert_eq!(text(&package, FIRST), "globalThis.brumeIsNew = true;\n");
    let folder = std::env::temp_dir().join(format!("brume-adapt-{}", std::process::id()));
    assert!(no_longer_new(&folder, None).is_err());
    package.write(&folder).unwrap();
    for (former, expected) in [
        (Some("1.0"), "globalThis.brumeFormer = \"1.0\";\n"),
        (
            Some("\"\\\n"),
            "globalThis.brumeFormer = \"\\\"\\\\\\n\";\n",
        ),
        (None, ""),
    ] {
        no_longer_new(&folder, former).unwrap();
        assert_eq!(fs::read_to_string(folder.join(FIRST)).unwrap(), expected);
    }
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_page_that_cannot_be_changed_refuses_the_extension() {
    let page = vec![b' '; crate::extensions::package::LONGEST_TEXT + 1];
    let mut package = from_file(zip(&[("manifest.json", b"{}"), ("a.html", &page)]))
        .ok()
        .unwrap();
    assert_eq!(adapt(&mut package), Err(Refusal::TooBig));
    let mut package = from_file(zip(&[("manifest.json", b"{}"), ("Brume-Shim.js", b"")]))
        .ok()
        .unwrap();
    assert_eq!(adapt(&mut package), Err(Refusal::Unsafe));
}

#[test]
#[ignore = "needs Node: cargo test --bin brume shim -- --include-ignored"]
fn the_shim_gives_the_tab_of_the_user() {
    let folder = env!("CARGO_MANIFEST_DIR");
    let status = Command::new("node")
        .arg(format!("{folder}/tests/extensions/shim.mjs"))
        .arg(format!("{folder}/src/extensions/shim/tabs.js"))
        .status()
        .expect("this test needs Node");
    assert!(status.success());
}
