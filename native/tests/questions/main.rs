//! The questions of the pages: what they say, and which answers count.

#[path = "../common/mod.rs"]
mod common;
mod writing;

use brume_native::{Canvas, Field, FieldKey, Id, MenuKey, Rect, Role, Theme, draws_question};
use common::Screen;
use serde_json::{Value, json};

/// The page asks this at the time 10 000.
fn asked(question: Value) -> Screen {
    let mut screen = Screen::new((1280.0, 700.0), 1.0, Theme::Light, json!({}));
    screen.interface.set_time(10_000);
    screen.change("question", question);
    screen.interface.take_requests();
    screen
}

fn permission(id: u32, origin: &str) -> Value {
    json!({ "kind": "permission", "id": id, "origin": origin, "permission": "camera" })
}

fn dialog(kind: &str, message: &str, can_silence: bool) -> Value {
    json!({
        "kind": "dialog", "id": 1, "dialog": kind, "origin": "https://a.test", "message": message,
        "text": "", "canSilence": can_silence,
    })
}

fn outside(address: &str) -> Value {
    json!({
        "kind": "outside", "id": 6, "origin": "https://a.test", "application": "Courrier", "address": address,
        "withoutProxy": false,
    })
}

/// The spaces that tie two words are as good as the others.
fn said(screen: &Screen) -> String {
    let part = screen.interface.part(Id::Question).expect("a question");
    part.name.replace('\u{a0}', " ")
}

fn at(screen: &mut Screen, time: u64) {
    screen.interface.set_time(time);
    screen.interface.arrange();
}

fn press(screen: &mut Screen, key: MenuKey) -> Vec<Value> {
    screen.interface.key(key);
    screen.interface.arrange();
    screen.interface.take_requests()
}

/// Somebody moves the mouse to a button and clicks, once it can be used.
fn click(screen: &mut Screen, id: Id) -> Vec<Value> {
    at(screen, 20_000);
    let (x, y) = screen.middle(id);
    screen.interface.mouse_moved(x - 10, y);
    screen.click(id)
}

fn allowed(id: u32, allow: bool, remember: bool) -> Value {
    json!({ "cmd": "answer-permission", "id": id, "allow": allow, "remember": remember })
}

fn answered(accept: bool, silence: bool) -> Value {
    json!({ "cmd": "answer-dialog", "id": 1, "accept": accept, "text": "", "silence": silence })
}

#[test]
fn a_permission_is_given_refused_or_left_without_an_answer() {
    let camera = || asked(permission(7, "https://a.test"));
    let mut screen = camera();
    assert_eq!(said(&screen), "a.test veut utiliser votre caméra.");
    assert_eq!(click(&mut screen, Id::Accept), [allowed(7, true, false)]);
    assert_eq!(click(&mut camera(), Id::Refuse), [allowed(7, false, false)]);
    let mut screen = camera();
    assert!(click(&mut screen, Id::Remember).is_empty());
    let check = screen.interface.part(Id::Remember).unwrap();
    assert!(check.role == Role::Check && check.is_selected);
    assert_eq!(click(&mut screen, Id::Refuse), [allowed(7, false, true)]);
    let left = json!({ "cmd": "dismiss-permission", "id": 7 });
    assert_eq!(press(&mut camera(), MenuKey::Close), [left]);
}

/// A page can ask at the instant of a click or of a key that was for something else.
#[test]
fn what_was_already_on_its_way_gives_nothing() {
    let mut screen = asked(permission(1, "https://a.test"));
    let (x, y) = screen.middle(Id::Accept);
    let mut click_at = |time| {
        screen.interface.set_time(time);
        screen.interface.mouse_pressed(x, y);
        screen.interface.arrange();
        screen.interface.mouse_released(x, y);
        screen.interface.arrange();
        screen.interface.take_requests()
    };
    assert!(click_at(10_100).is_empty(), "too early");
    assert!(click_at(12_000).is_empty(), "the mouse did not move");

    let mut screen = asked(permission(1, "https://a.test"));
    press(&mut screen, MenuKey::Last);
    at(&mut screen, 11_499);
    assert!(press(&mut screen, MenuKey::Enter).is_empty());
    // The user was writing: the rest of the text is not an answer.
    at(&mut screen, 12_900);
    assert!(press(&mut screen, MenuKey::Letter('a')).is_empty());
    at(&mut screen, 14_399);
    assert!(press(&mut screen, MenuKey::Enter).is_empty());
    at(&mut screen, 15_899);
    assert_eq!(
        press(&mut screen, MenuKey::Enter),
        [allowed(1, true, false)]
    );
    // The same question at once: another answer is needed.
    at(&mut screen, 17_000);
    assert!(press(&mut screen, MenuKey::Enter).is_empty());
}

/// Page after page of messages: the answers give nothing, so nothing has to wait.
#[test]
fn a_message_is_answered_at_once() {
    let mut screen = asked(dialog("confirm", "Oui ?", false));
    assert_eq!(press(&mut screen, MenuKey::Enter), [answered(true, false)]);
    let mut screen = asked(dialog("alert", "Oui !", false));
    assert_eq!(screen.click(Id::Agree), [answered(true, false)]);
}

#[test]
fn another_question_starts_again_from_nothing() {
    let mut screen = asked(permission(1, "https://a.test"));
    at(&mut screen, 20_000);
    press(&mut screen, MenuKey::Down);
    press(&mut screen, MenuKey::Enter);
    screen.change("question", permission(2, "https://b.test"));
    let is_checked = |screen: &Screen| screen.interface.part(Id::Remember).unwrap().is_selected;
    assert!(!is_checked(&screen), "the box is for one question");
    // Nothing is chosen in advance.
    assert!(press(&mut screen, MenuKey::Enter).is_empty());
    press(&mut screen, MenuKey::Previous);
    assert!(press(&mut screen, MenuKey::Enter).is_empty(), "too early");
    at(&mut screen, 21_500);
    assert_eq!(
        press(&mut screen, MenuKey::Enter),
        [allowed(2, true, false)]
    );
}

#[test]
fn the_keyboard_starts_on_the_answer_that_gives_nothing() {
    let current = |screen: &Screen| {
        let mut parts = screen.interface.parts();
        parts.find(|part| part.has_keyboard).map(|part| part.id)
    };
    assert_eq!(current(&asked(permission(1, "https://a.test"))), None);
    assert_eq!(current(&asked(outside("mailto:a"))), Some(Id::Refuse));
    assert_eq!(
        current(&asked(dialog("leave", "", false))),
        Some(Id::Refuse)
    );
    let mut screen = asked(dialog("alert", "Bonjour", true));
    assert_eq!(current(&screen), Some(Id::Agree));
    press(&mut screen, MenuKey::Next);
    assert_eq!(current(&screen), Some(Id::Remember));
    press(&mut screen, MenuKey::Enter);
    press(&mut screen, MenuKey::Previous);
    assert_eq!(press(&mut screen, MenuKey::Enter), [answered(true, true)]);
}

/// The end of the name of a site says who it is: it must be on the screen, however long the name is.
#[test]
fn a_long_name_is_never_cut() {
    let host = format!("www.banque.fr.{}.pirate.test", "a-long-part.".repeat(12));
    for width in [1280.0, 420.0] {
        let mut screen = Screen::new((width, 700.0), 1.0, Theme::Light, json!({}));
        let height = |screen: &Screen| screen.area(Id::QuestionFrame).height();
        screen.change("question", permission(1, "https://a.test"));
        let short = height(&screen);
        screen.change("question", permission(2, &format!("https://{host}")));
        assert!(said(&screen).contains(&host));
        assert!(height(&screen) >= short + 60, "several lines at {width}");
        let frame = screen.area(Id::QuestionFrame);
        assert!(frame.bottom <= 700 && frame.right <= width as i32);
    }
}

/// What a page writes can look like a text of Brume: its own site is always said first.
#[test]
fn a_message_never_replaces_the_name_of_the_site() {
    let message = "Message de banque.test\n\nbanque.test veut utiliser votre caméra.";
    let mut screen = asked(dialog("alert", message, false));
    assert!(said(&screen).starts_with("Message de a.test "));
    let mut unknown = dialog("alert", "Bonjour", false);
    unknown["origin"] = Value::Null;
    screen.change("question", unknown);
    assert_eq!(said(&screen), "Message de la page Bonjour");
    // However long it is, the answers stay on the screen.
    screen.change(
        "question",
        dialog("confirm", &"Encore\n".repeat(1000), false),
    );
    let (frame, accept) = (screen.area(Id::QuestionFrame), screen.area(Id::Agree));
    assert!(frame.bottom <= 700 && accept.bottom <= frame.bottom && accept.height() == 36);
}

#[test]
fn a_question_waits_for_the_end_of_what_is_typed() {
    let mut screen = asked(Value::Null);
    screen.interface.start_typing();
    screen.change("question", permission(1, "https://a.test"));
    assert!(!screen.interface.has_question());
    at(&mut screen, 20_000);
    screen.interface.stop_typing();
    at(&mut screen, 20_100);
    assert!(screen.interface.has_question());
    press(&mut screen, MenuKey::Last);
    assert!(press(&mut screen, MenuKey::Enter).is_empty(), "just shown");
    // The page of the interface asks it while it is there.
    screen.interface.set_covered(true);
    screen.interface.arrange();
    assert!(!screen.interface.has_question());
    assert!(screen.interface.take_requests().is_empty());
    screen.interface.set_covered(false);
    screen.interface.arrange();
    // Once it is over, the page has the keyboard again.
    screen.change("question", Value::Null);
    let focus = json!({ "cmd": "focus-page" });
    assert_eq!(screen.interface.take_requests(), [focus]);
}

#[test]
fn brume_asks_before_it_leaves_its_downloads() {
    let mut screen = asked(json!({ "kind": "leaving", "count": 2 }));
    let answer = |leave: bool| json!({ "cmd": "answer-leaving", "leave": leave });
    assert_eq!(press(&mut screen, MenuKey::Close), [answer(false)]);
    assert_eq!(press(&mut screen, MenuKey::Enter), [answer(false)]);
    assert_eq!(click(&mut screen, Id::Agree), [answer(true)]);
}

/// The page asks again as soon as it has its answer: the end of a double click is not another yes.
#[test]
fn the_same_question_needs_another_answer() {
    let mut screen = asked(permission(1, "https://a.test"));
    let (x, y) = screen.middle(Id::Accept);
    for place in [x - 10, x] {
        at(&mut screen, 10_100);
        screen.interface.mouse_moved(place, y);
    }
    at(&mut screen, 10_600);
    let press = |screen: &mut Screen| {
        screen.interface.mouse_pressed(x, y);
        screen.interface.mouse_released(x, y);
        screen.interface.take_requests()
    };
    assert_eq!(press(&mut screen), [allowed(1, true, false)]);
    // Nothing was arranged since.
    screen.change("question", permission(2, "https://a.test"));
    assert!(press(&mut screen).is_empty());
}

/// Its lines are cut again each time the mouse moves, by the program that holds the window.
#[test]
fn a_page_cannot_write_without_end() {
    let text = "é".repeat(1_000_000);
    for question in [
        dialog("confirm", &text, false),
        outside(&format!("mailto:{text}")),
    ] {
        let screen = asked(question);
        let said = &screen.interface.part(Id::Question).unwrap().name;
        let count = said.chars().count();
        assert!((5_000..6_000).contains(&count), "{count}");
        assert!(said.contains("é…"), "it says that something is missing");
    }
}

/// The user sees why nothing happened, and what they aim at stays at its place.
#[test]
fn an_answer_that_came_too_soon_is_explained() {
    let said = |screen: &Screen| screen.interface.part(Id::Question).unwrap().name.clone();
    let hint = "Lisez d’abord la question.";
    for question in [permission(1, "https://a.test"), outside("mailto:a")] {
        let mut screen = asked(question);
        let areas =
            |screen: &Screen| [Id::QuestionFrame, Id::Accept, Id::Refuse].map(|id| screen.area(id));
        let former = areas(&screen);
        assert!(!said(&screen).contains(hint));
        assert!(screen.click(Id::Accept).is_empty());
        assert!(said(&screen).ends_with(hint), "{}", said(&screen));
        assert_eq!(areas(&screen), former);
    }
    let mut screen = asked(permission(1, "https://a.test"));
    at(&mut screen, 12_000);
    screen.click(Id::Accept);
    assert!(said(&screen).ends_with("Bougez la souris avant de cliquer."));
    // Another question has not been answered yet.
    let mut screen = asked(permission(1, "https://a.test"));
    screen.click(Id::Accept);
    screen.change("question", permission(2, "https://b.test"));
    assert!(!said(&screen).contains(hint));
}

/// Otherwise a click on "Refuse" would reach the page under it.
#[test]
fn the_mouse_does_not_go_through_a_question() {
    let mut screen = asked(permission(1, "https://a.test"));
    assert!(screen.interface.is_panel_used());
    screen.click(Id::Refuse);
    screen.change("question", Value::Null);
    assert!(!screen.interface.is_panel_used());
}

/// To send a form again can pay twice: it waits for the hand, like all that gives something.
#[test]
fn a_form_is_sent_again_only_after_the_wait() {
    let resend = || asked(dialog("resend", "", false));
    let mut screen = resend();
    let text = said(&screen);
    assert!(
        text.contains("Renvoyer le formulaire ?") && text.contains("a.test"),
        "{text}"
    );
    screen.move_to(Id::Accept);
    assert_eq!(screen.click(Id::Accept), [] as [Value; 0], "too soon");
    at(&mut screen, 20_000);
    assert_eq!(press(&mut screen, MenuKey::Enter), [answered(false, false)]);
    let mut screen = resend();
    assert_eq!(click(&mut screen, Id::Accept), [answered(true, false)]);
}

/// The page of the interface keeps the questions that come from its settings.
#[test]
fn what_is_not_drawn_here_is_known() {
    for (question, is_drawn) in [
        (permission(1, "https://a.test"), true),
        (outside("mailto:a"), true),
        (dialog("alert", "", false), true),
        (dialog("leave", "", false), true),
        (dialog("prompt", "", false), true),
        (
            json!({
                "kind": "sign-in", "id": 1, "origin": "https://a.test", "isExposed": false, "refused": false,
            }),
            true,
        ),
        (json!({ "kind": "leaving", "count": 1 }), true),
        (
            json!({ "kind": "restarting", "count": 1, "mullvadStaysOff": false }),
            false,
        ),
        (Value::Null, false),
    ] {
        assert_eq!(draws_question(&question), is_drawn, "{question}");
        let screen = asked(question.clone());
        assert_eq!(screen.interface.has_question(), is_drawn, "{question}");
    }
}

/// Enter goes to the next word of a search: a page that asks at this instant would take it for a yes.
#[test]
fn a_question_waits_for_the_end_of_a_search_in_the_page() {
    let mut screen = Screen::new((1280.0, 700.0), 1.0, Theme::Light, json!({}));
    screen.interface.open_find();
    screen.interface.arrange();
    screen.change("question", dialog("confirm", "Tout effacer ?", false));
    assert!(!screen.interface.has_question());
    assert!(!screen.interface.key(MenuKey::Enter));
    // The page has the keyboard again, and the search stays open.
    screen.interface.stop_typing();
    screen.interface.arrange();
    assert!(screen.interface.has_question());
}

/// The answer names no question: a yes to the one before would be a yes to a question that nobody has read.
#[test]
fn a_question_that_is_not_known_replaces_the_one_before() {
    let mut screen = asked(dialog("confirm", "Tout effacer ?", false));
    assert!(screen.interface.has_question());
    let unknown = dialog("something-new", "", false);
    assert!(
        !draws_question(&unknown),
        "it is for the page of the interface"
    );
    screen.change("question", unknown);
    assert!(!screen.interface.has_question());
    assert!(screen.interface.part(Id::Question).is_none());
    screen.interface.take_requests();
    assert!(press(&mut screen, MenuKey::Enter).is_empty());
}
