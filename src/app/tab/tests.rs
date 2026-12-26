use super::*;
use crate::engine::sign_in::Credentials;

fn navigation(id: u64, url: &str) -> Navigation {
    Navigation {
        id,
        url: url.into(),
        redirected: false,
        by_user: true,
        sends_form: false,
    }
}

#[test]
fn knows_when_it_was_opened() {
    let before = clock::milliseconds();
    let tab = Tab::new(1, Kind::Page);
    assert!((before..=clock::milliseconds()).contains(&tab.opened));
}

#[test]
fn counts_blocked_requests_by_host() {
    let mut tab = Tab::new(1, Kind::Page);
    for host in ["a.example", "b.example", "a.example"] {
        tab.count_blocked(host.into());
    }
    assert_eq!(tab.blocked_total, 3);
    assert_eq!(
        tab.blocked,
        [("a.example".into(), 2), ("b.example".into(), 1)]
    );
    // The page stays until the next one arrives, which a file never does.
    tab.start(&navigation(2, "https://example.com/y"));
    tab.give_up();
    assert_eq!(tab.blocked_total, 3);
    tab.replace_page();
    assert_eq!((tab.blocked_total, tab.blocked.len()), (0, 0));
}

#[test]
fn only_the_user_lets_a_page_ask_again() {
    let mut tab = Tab::new(1, Kind::Page);
    let opened = |tab: &mut Tab, navigation| {
        tab.dialog_count = 1;
        (tab.start(&navigation), tab.dialog_count)
    };
    let page = Navigation {
        by_user: false,
        sends_form: false,
        ..navigation(1, "https://example.com/")
    };
    assert_eq!(opened(&mut tab, page), (false, 1));
    // Opened by Brume, but the page asked for the address without encryption.
    tab.navigation = 0;
    tab.target = Some(Target {
        asked: None,
        upgraded_from: Url::parse("http://example.com/").ok(),
        ..Target::chosen("https://example.com/".into())
    });
    let upgrade = navigation(2, "https://example.com/");
    assert_eq!(opened(&mut tab, upgrade), (false, 1));
    let link = navigation(3, "https://example.com/a");
    assert_eq!(opened(&mut tab, link), (true, 0));
}

#[test]
fn a_password_is_only_for_the_site_of_its_address() {
    for (next, is_kept) in [
        ("https://example.com/b", true),
        ("https://other.example/", false),
        ("http://example.com/", false),
    ] {
        let mut tab = Tab::new(1, Kind::Page);
        let mut url = Url::parse("https://bob:pass@example.com/").unwrap();
        tab.target = Some(Target {
            credentials: Credentials::take_from(&mut url),
            ..Target::chosen(url.into())
        });
        tab.start(&navigation(1, "https://example.com/"));
        tab.start(&Navigation {
            redirected: true,
            ..navigation(1, next)
        });
        let target = tab.target.unwrap();
        assert_eq!(target.credentials.is_some(), is_kept, "{next}");
    }
}

#[test]
fn a_file_brings_back_the_page_that_a_message_of_the_engine_replaced() {
    let refused = |upgraded_from: Option<&str>, again: bool| {
        let mut tab = Tab::new(1, Kind::Page);
        tab.history_changed(true, false);
        (tab.url, tab.painted) = ("https://a.example/".into(), true);
        for _ in 0..if again { 2 } else { 1 } {
            tab.aim(Target {
                upgraded_from: upgraded_from.map(|url| Url::parse(url).unwrap()),
                ..Target::chosen("https://old.example/".into())
            });
            tab.start(&navigation(2, "https://old.example/"));
            // On Windows, the engine gives the address before its message.
            tab.address_changed("https://old.example/".into());
            tab.show_engine_message();
        }
        tab.aim(Target::chosen("https://b.example/file".into()));
        tab.start(&navigation(3, "https://b.example/file"));
        tab
    };
    let mut tab = refused(Some("http://old.example/"), false);
    // The engine can already have said that nothing arrived.
    tab.miss();
    assert!(tab.return_from_file() && tab.loading && tab.missed.is_none());
    // The end of the file is not the one of the page.
    assert_ne!(tab.navigation, 3);
    // The user did not want to send a form again to see the page.
    assert!(!tab.return_from_file() && !tab.loading);
    // It has its own message, which explains what the user asked for.
    assert!(!refused(None, false).return_from_file());
    // The page is further.
    assert!(!refused(Some("http://old.example/"), true).return_from_file());
    // The page is the answer to a payment: going back would pay again.
    let mut paid = Tab::new(1, Kind::Page);
    paid.history_changed(true, false);
    paid.work.navigation_started(&Navigation {
        sends_form: true,
        ..navigation(1, "https://a.example/pay")
    });
    paid.work.page_arrived(1);
    (paid.url, paid.painted) = ("https://a.example/pay".into(), true);
    paid.aim(Target {
        upgraded_from: Some(Url::parse("http://old.example/").unwrap()),
        ..Target::chosen("https://old.example/".into())
    });
    paid.show_engine_message();
    paid.aim(Target::chosen("https://b.example/file".into()));
    assert!(!paid.return_from_file());
    // Another page arrived since.
    let mut tab = refused(Some("http://old.example/"), false);
    tab.replace_page();
    assert!(!tab.return_from_file() && !tab.loading);
}

#[test]
fn the_page_behind_a_message_comes_back_when_nothing_else_opens() {
    let mut tab = Tab::new(1, Kind::Page);
    tab.painted = true;
    tab.title = "Page".into();
    tab.problem = Some(Problem::Unencrypted {
        address: "http://example.com/".into(),
    });
    tab.start(&navigation(1, "https://example.com/file"));
    assert_eq!((tab.shows_page(), tab.shown_title()), (false, ""));
    tab.give_up();
    assert_eq!((tab.shows_page(), tab.shown_title()), (true, "Page"));
}

#[test]
fn a_redirection_does_not_put_its_address_over_the_page() {
    let mut tab = Tab::new(1, Kind::Page);
    tab.url = "https://page.example/".into();
    tab.painted = true;
    tab.target = Some(Target::chosen("https://page.example/next".into()));
    tab.start(&navigation(1, "https://page.example/next"));
    tab.start(&Navigation {
        redirected: true,
        ..navigation(1, "https://bank.example/")
    });
    assert_eq!(tab.shown_url(), "https://page.example/next");
    // Nothing else is on screen.
    tab.painted = false;
    assert_eq!(tab.shown_url(), "https://bank.example/");
}

#[test]
fn an_address_asked_for_before_does_not_take_the_place_of_the_next() {
    let mut tab = Tab::new(1, Kind::Page);
    tab.painted = true;
    assert!(!tab.aim(Target::chosen("https://slow.example/".into())));
    assert!(tab.aim(Target::chosen("https://example.com/".into())));
    let late = navigation(1, "https://slow.example/");
    assert!(tab.is_late(&late));
    assert!(tab.is_late(&Navigation {
        redirected: true,
        ..navigation(1, "https://slow.example/home")
    }));
    let expected = navigation(2, "https://example.com/");
    assert!(!tab.is_late(&expected));
    tab.start(&expected);
    assert_eq!(tab.shown_url(), "https://example.com/");
}

#[test]
fn the_address_stays_the_one_of_the_user_after_a_password() {
    let mut tab = Tab::new(1, Kind::Page);
    tab.painted = true;
    tab.target = Some(Target::chosen("https://example.com/".into()));
    tab.start(&navigation(1, "https://example.com/"));
    let again = Navigation {
        by_user: false,
        sends_form: false,
        ..navigation(2, "https://example.com/")
    };
    tab.start(&again);
    assert_eq!(tab.shown_url(), "https://example.com/");
    tab.start(&Navigation {
        url: "https://bank.example/".into(),
        ..again
    });
    assert_eq!(tab.shown_url(), "");
}
