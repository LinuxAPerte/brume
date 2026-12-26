//! What Brume says without being asked, above the page.

mod common;

use brume_native::{Id, Role, Theme};
use common::Screen;
use serde_json::{Value, json};

const TOP: i32 = 94;

fn screen(width: f64, page: Value) -> Screen {
    Screen::new((width, 700.0), 1.0, Theme::Light, json!({ "page": page }))
}

/// The spaces that tie two words are as good as the others.
fn said(screen: &Screen) -> Vec<String> {
    let parts = screen.interface.parts();
    let notices = parts.filter(|part| part.role == Role::Status);
    notices
        .map(|part| part.name.replace('\u{a0}', " "))
        .collect()
}

/// Such a button does not answer at once, nor under a mouse that did not move: see `guard.rs`.
fn click_later(screen: &mut Screen, id: Id) -> Vec<Value> {
    screen.interface.set_time(500);
    let (x, y) = screen.middle(id);
    screen.interface.mouse_moved(x - 10, y);
    screen.click(id)
}

fn say(screen: &mut Screen, message: Value) {
    screen.interface.answered(&message);
    screen.interface.arrange();
}

#[test]
fn a_short_message_takes_a_line_then_gives_it_back() {
    let mut screen = screen(1280.0, json!({}));
    assert_eq!(screen.interface.page_area().top, TOP);
    // Nobody did anything for a while: nothing else moves.
    screen.interface.set_time(20_000);
    say(&mut screen, json!({ "type": "toast", "code": "copied" }));
    assert_eq!(said(&screen), ["Copié"]);
    assert_eq!(screen.interface.page_area().top, TOP + 50);
    let follow = json!({ "cmd": "follow-bars" });
    assert_eq!(
        screen.interface.take_requests(),
        std::slice::from_ref(&follow)
    );
    // It wakes up to go away, even when nobody is there.
    assert_eq!(screen.interface.next_move(), Some(7000));
    screen.interface.set_time(26_999);
    screen.interface.arrange();
    assert_eq!(said(&screen).len(), 1);
    screen.interface.set_time(27_000);
    screen.interface.arrange();
    assert!(said(&screen).is_empty());
    assert_eq!(screen.interface.page_area().top, TOP);
    assert_eq!(screen.interface.take_requests(), [follow]);

    say(
        &mut screen,
        json!({ "type": "toast", "code": "bookmarks-imported", "count": 3 }),
    );
    assert_eq!(said(&screen), ["3 favoris importés"]);
    screen.click(Id::CloseToast);
    screen.interface.arrange();
    assert!(said(&screen).is_empty());
    say(
        &mut screen,
        json!({ "type": "toast", "code": "download-started" }),
    );
    assert!(
        said(&screen).is_empty(),
        "the button of the downloads says it"
    );
}

#[test]
fn a_blocked_window_can_be_opened_or_forgotten() {
    let address = "https://www.pub.test:8443/x?y";
    let page = json!({ "blockedWindow": address });
    let mut screen = screen(1280.0, page);
    assert_eq!(said(&screen), ["Fenêtre bloquée : www.pub.test:8443"]);
    let answer =
        |open: bool| json!({ "cmd": "open-blocked-window", "open": open, "address": address });
    assert_eq!(click_later(&mut screen, Id::OpenBlocked), [answer(true)]);
    assert_eq!(screen.click(Id::CloseBlocked), [answer(false)]);
}

/// A text that a page chose is never shown as if it was a site.
#[test]
fn a_page_does_not_choose_what_a_notice_says() {
    let page = json!({ "blockedWindow": "data:text/html,Votre banque" });
    let screen = screen(1280.0, page);
    assert_eq!(
        said(&screen),
        ["Fenêtre bloquée : une page qui ne vient d’aucun site"]
    );
    // Brume does not open it either.
    assert!(screen.interface.part(Id::OpenBlocked).is_none());
}

/// The end of the name of a site says who it is: it must be on the screen, however long the name is.
#[test]
fn a_long_name_is_never_cut() {
    let host = format!("www.banque.fr.{}.pirate.test", "a-long-part.".repeat(12));
    let page = json!({ "sealed": [
        { "host": host, "kind": "password", "count": 2 },
        { "host": "other.test", "kind": "email", "count": 1 },
    ] });
    let mut screen = screen(640.0, page);
    let height = screen.interface.page_area().top - TOP;
    assert!(height > 100, "several lines: {height}");
    let text = &said(&screen)[0];
    assert!(
        text.contains(&host) && text.contains("2 envois retenus") && text.contains("1 autre site")
    );
    let allow = json!({ "cmd": "answer-sealed", "allow": host, "kind": "password" });
    assert_eq!(click_later(&mut screen, Id::AllowSealed), [allow]);
}

#[test]
fn a_page_of_brume_shows_the_message_at_the_bottom() {
    let mut screen = screen(1280.0, json!({ "kind": "new-tab" }));
    let page = screen.interface.page_area();
    say(&mut screen, json!({ "type": "toast", "code": "copied" }));
    assert_eq!(screen.interface.page_area(), page);
    assert!(screen.area(Id::Notice).top > 600);
}
