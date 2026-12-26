use std::io::Write;

use base64::{Engine, prelude::*};
use flate2::{
    Compression,
    write::{DeflateEncoder, GzEncoder, ZlibEncoder},
};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};

use super::*;

const EMAIL: &str = "Zoe.Martin+shop@example.org";

fn typed(kind: Kind, text: &str) -> Typed {
    Typed {
        kind,
        text: text.to_owned(),
        at: 0,
    }
}

fn only(kind: Kind) -> BTreeSet<Kind> {
    BTreeSet::from([kind])
}

fn nothing() -> BTreeSet<Kind> {
    BTreeSet::new()
}

fn seal(kind: Kind, text: &str) -> Seal {
    Seal::new(&[typed(kind, text)]).unwrap()
}

fn is_found_in_body(body: impl AsRef<[u8]>) -> bool {
    seal(Kind::Email, EMAIL).find("https://t.test/collect", body.as_ref()) == only(Kind::Email)
}

fn percents(text: &str) -> String {
    utf8_percent_encode(text, NON_ALPHANUMERIC).to_string()
}

#[test]
fn finds_a_text_as_it_is() {
    let seal = seal(Kind::Email, EMAIL);
    for address in [
        format!("https://t.test/p?e={EMAIL}"),
        format!("https://t.test?e={}", EMAIL.to_lowercase()),
        format!("https://t.test/p/{}/x", percents(EMAIL)),
        format!("https://t.test/p?next={}", percents(&percents(EMAIL))),
    ] {
        assert_eq!(seal.find(&address, b""), only(Kind::Email), "{address}");
    }
    assert!(is_found_in_body(format!(r#"{{"a":{{"mail":"{EMAIL}"}}}}"#)));
    assert!(is_found_in_body(
        r#"{"m":"zoe.martin\u002bshop\u0040example.org"}"#
    ));
}

#[test]
fn finds_a_text_that_was_wrapped() {
    let event = format!(r#"{{"type":"input","value":"{EMAIL}"}}"#);
    // The place of the text in the message changes every letter of its base64.
    for start in ["", "x", "xx"] {
        let event = format!("{start}{event}");
        assert!(is_found_in_body(BASE64_STANDARD.encode(&event)));
        assert!(is_found_in_body(BASE64_URL_SAFE_NO_PAD.encode(&event)));
        let twice = BASE64_STANDARD.encode(BASE64_STANDARD.encode(&event));
        assert!(is_found_in_body(format!("data={}", percents(&twice))));
    }
    let mut gzip = GzEncoder::new(Vec::new(), Compression::default());
    gzip.write_all(event.as_bytes()).unwrap();
    let gzip = gzip.finish().unwrap();
    assert!(is_found_in_body(&gzip));
    assert!(is_found_in_body(BASE64_STANDARD.encode(&gzip)));
    let mut zlib = ZlibEncoder::new(Vec::new(), Compression::default());
    zlib.write_all(event.as_bytes()).unwrap();
    assert!(is_found_in_body(zlib.finish().unwrap()));
    let mut deflate = DeflateEncoder::new(Vec::new(), Compression::default());
    deflate.write_all(event.as_bytes()).unwrap();
    assert!(is_found_in_body(deflate.finish().unwrap()));
}

#[test]
fn finds_the_hashes_that_advertisers_exchange() {
    let small = EMAIL.to_lowercase();
    let sha256 = Sha256::digest(&small);
    assert!(is_found_in_body(format!(
        "udff[em]={}",
        String::from_utf8(hex(&sha256)).unwrap()
    )));
    assert!(is_found_in_body(format!(
        "em={}",
        BASE64_STANDARD.encode(sha256)
    )));
    assert!(is_found_in_body(
        hex(&md5::hash(small.as_bytes())).to_ascii_uppercase()
    ));
    assert!(is_found_in_body(hex(&Sha1::digest(EMAIL))));
    assert!(is_found_in_body(hex(EMAIL.as_bytes())));
}

#[test]
fn a_number_is_known_without_its_spaces() {
    let phone = seal(Kind::Phone, "06 12 34 56 78");
    for body in ["tel=0612345678", "tel=%2B33612345678", "tel=06 12 34 56 78"] {
        assert_eq!(
            phone.find("https://t.test/", body.as_bytes()),
            only(Kind::Phone),
            "{body}"
        );
    }
    let card = seal(Kind::Card, "4242 4242 4242 4242");
    assert_eq!(
        card.find("https://t.test/?c=4242424242424242", b""),
        only(Kind::Card)
    );
}

#[test]
fn ordinary_requests_leave() {
    let seal = seal(Kind::Email, EMAIL);
    for (address, body) in [
        ("https://example.org/zoe", ""),
        (
            "https://t.test/?u=https%3A%2F%2Fexample.org%2F&t=1735052400000",
            "",
        ),
        (
            "https://t.test/",
            r#"{"event":"focus","field":"email","length":27}"#,
        ),
        ("https://t.test/", "zoe.martin@example.com"),
        ("https://t.test/", "%zz%\\u12 \\ué \u{1f}\u{8b}"),
    ] {
        assert_eq!(
            seal.find(address, body.as_bytes()),
            nothing(),
            "{address} {body}"
        );
    }
    for body in [&[0x1f, 0x8b, 8, 0][..], &[0x78, 0x9c], &[0xff; 5000], &[]] {
        assert_eq!(seal.find("https://t.test/", body), nothing());
    }
    // A site can have the name that was typed.
    let name = super::tests::seal(Kind::Password, "example");
    assert_eq!(name.find("https://example.org/", b""), nothing());
}

#[test]
fn a_short_text_is_not_looked_for() {
    for (kind, text) in [
        (Kind::Email, "a@b"),
        (Kind::Password, " 12345 "),
        (Kind::Phone, "0612"),
        (Kind::Card, ""),
    ] {
        assert!(Seal::new(&[typed(kind, text)]).is_none());
    }
    assert!(Seal::new(&[]).is_none());
}

#[test]
fn a_text_never_ends_up_in_a_message() {
    assert_eq!(format!("{:?}", typed(Kind::Email, EMAIL)), "Email");
}

#[test]
fn a_huge_message_is_read_to_the_end() {
    let seal = seal(Kind::Email, EMAIL);
    let mut words: String = (0..250_000).map(|index| format!("word{index} ")).collect();
    assert_eq!(seal.find("https://t.test/", words.as_bytes()), nothing());
    words.push_str(EMAIL);
    assert_eq!(
        seal.find("https://t.test/", words.as_bytes()),
        only(Kind::Email)
    );
}

#[test]
fn a_field_can_speak_to_its_own_site() {
    let source = Source {
        site: "bank.test".into(),
        typed: vec![typed(Kind::Email, EMAIL)],
    };
    let message = |site: &str, body: &str| Message {
        site: site.into(),
        address: format!("https://{site}/"),
        body: body.into(),
    };
    let messages = [
        message("bank.test", EMAIL),
        message("ads.test", "hello"),
        message("ads.test", EMAIL),
    ];
    assert_eq!(
        search(&[source], &messages),
        [nothing(), nothing(), only(Kind::Email)]
    );
}

#[test]
fn a_password_does_not_leave_behind_an_address() {
    let source = Source {
        site: "shop.test".to_owned(),
        typed: vec![
            typed(Kind::Email, EMAIL),
            typed(Kind::Password, "lamp-4821-post"),
        ],
    };
    let message = |body: String| Message {
        site: "ads.test".to_owned(),
        address: "https://ads.test/raw".to_owned(),
        body: body.into_bytes(),
    };
    let wrapped = BASE64_STANDARD.encode("lamp-4821-post");
    let messages = [
        message(format!("{EMAIL} lamp-4821-post")),
        message(format!("{EMAIL} {wrapped}")),
        message(EMAIL.to_owned()),
    ];
    let both = BTreeSet::from([Kind::Email, Kind::Password]);
    assert_eq!(
        search(&[source], &messages),
        [both.clone(), both, only(Kind::Email)]
    );
}
