//! What the card shows besides the rights, and what is kept for the next version.

use base64::{Engine, prelude::BASE64_STANDARD};
use serde_json::{Value, json};

use super::{details, merged};
use crate::extensions::{
    adapt::PRESS,
    package::{Origin, from_file},
    rights::{Details, LARGEST_ICON, Right, Rights, read},
    samples::zip,
};

#[test]
fn the_largest_icon_that_is_a_png_is_taken() {
    let png = |side: u32| {
        let mut file = Vec::new();
        let mut encoder = png::Encoder::new(&mut file, side, side);
        encoder.set_color(png::ColorType::Grayscale);
        let mut writer = encoder.write_header().unwrap();
        writer
            .write_image_data(&vec![0; (side * side) as usize])
            .unwrap();
        drop(writer);
        file
    };
    let (small, large, huge) = (png(16), png(128), png(LARGEST_ICON + 1));
    let icon = |more: Value| -> Option<Vec<u8>> {
        let manifest = merged(more).to_string();
        let file = zip(&[
            ("manifest.json", manifest.as_bytes()),
            ("i/16.png", &small),
            ("i/128.png", &large),
            ("i/huge.png", &huge),
            ("i/a.svg", b"<svg/>"),
        ]);
        let icon = read(&from_file(file).ok().unwrap(), "fr").unwrap().icon?;
        Some(BASE64_STANDARD.decode(icon).unwrap())
    };
    let icons = json!({"16": "i/16.png", "128": "/i/128.png", "256": "i/a.svg", "512": "i/none.png", "2000": "i/huge.png", "x": 1});
    assert_eq!(icon(json!({"icons": icons})).as_ref(), Some(&large));
    assert_eq!(
        icon(json!({"icons": {"9": "./i/16.png"}})).as_ref(),
        Some(&small)
    );
    assert_eq!(
        icon(json!({"action": {"default_icon": {"16": "i/16.png"}}})).as_ref(),
        Some(&small)
    );
    assert_eq!(
        icon(json!({"icons": {"48": "../i/16.png"}, "action": {"default_icon": "i/16.png"}})),
        None
    );
    assert_eq!(icon(json!({})), None);
}

#[test]
fn the_pages_of_the_extension_are_only_told_when_they_exist() {
    let pages = |more: Value| {
        let manifest = merged(more).to_string();
        let file = zip(&[
            ("manifest.json", manifest.as_bytes()),
            ("p/popup.html", b"1"),
            ("options.html", b"2"),
        ]);
        let details = read(&from_file(file).ok().unwrap(), "fr").unwrap();
        [details.popup, details.options].map(Option::unwrap_or_default)
    };
    for (more, expected) in [
        (json!({}), ["", ""]),
        (
            json!({"action": {"default_popup": "p/popup.html"}, "options_page": "options.html"}),
            ["p/popup.html", "options.html"],
        ),
        (
            json!({"action": {"default_popup": "/p/popup.html?a=/b#c"}, "options_ui": {"page": "./options.html#top"}}),
            ["p/popup.html?a=/b#c", "options.html#top"],
        ),
        (
            json!({"options_ui": {"page": "none.html"}, "options_page": "options.html"}),
            ["", "options.html"],
        ),
        (
            json!({"action": {"default_popup": "P/popup.html"}, "options_page": "https://a.example/options.html"}),
            [PRESS, ""],
        ),
        (
            json!({"action": {"default_popup": ""}, "options_page": "../options.html"}),
            [PRESS, ""],
        ),
        (
            json!({"action": {"default_popup": 1}, "options_page": "p"}),
            [PRESS, ""],
        ),
    ] {
        assert_eq!(pages(more.clone()), expected, "{more}");
    }
}

#[test]
fn the_details_can_be_kept_in_a_file() {
    let details = details(json!({
        "author": "Somebody", "description": "It works.", "permissions": ["userScripts", "cookies"],
        "host_permissions": ["https://a.example/*"],
    }))
    .unwrap();
    let kept = serde_json::to_value(&details).unwrap();
    assert_eq!(
        kept,
        json!({
            "source": "not-verified", "name": "Test", "author": "Somebody", "description": "It works.", "version": "1.0",
            "rights": {"list": ["cookies", "some-pages"], "sites": ["a.example"]}, "limits": ["user-scripts"],
            "icon": null, "popup": null, "options": null,
        })
    );
    assert_eq!(serde_json::from_value::<Details>(kept).unwrap(), details);
    let store = serde_json::to_value(Origin::Store("chrome".into())).unwrap();
    assert_eq!(store, json!({"store": "chrome"}));
}

#[test]
fn a_version_that_asks_for_more_is_seen() {
    let rights = |list: &[Right], sites: &[&str]| Rights {
        list: list.to_vec(),
        sites: sites.iter().map(|site| site.to_string()).collect(),
    };
    let all = rights(&[Right::AllPages, Right::Tabs], &[]);
    let some = rights(
        &[Right::Tabs, Right::SomePages],
        &["*.a.example", "b.example"],
    );
    for (new, old, is_more) in [
        (&all, &all, false),
        (&some, &some, false),
        (&some, &all, false),
        (&all, &some, true),
        (
            &rights(&[Right::SomePages], &["www.a.example"]),
            &some,
            false,
        ),
        (
            &rights(&[Right::SomePages], &["www.b.example"]),
            &some,
            true,
        ),
        (&rights(&[Right::SomePages], &["c.example"]), &some, true),
        (&rights(&[Right::Tabs, Right::Cookies], &[]), &all, true),
        (&Rights::default(), &some, false),
        (&some, &Rights::default(), true),
    ] {
        assert_eq!(new.exceed(old), is_more, "{new:?} {old:?}");
    }
    let saved = serde_json::to_string(&some).unwrap();
    assert_eq!(
        saved,
        r#"{"list":["tabs","some-pages"],"sites":["*.a.example","b.example"]}"#
    );
    assert_eq!(serde_json::from_str::<Rights>(&saved).unwrap(), some);
}
