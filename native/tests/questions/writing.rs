//! The questions with a field: the text and the password that a page asks for.

use super::*;

fn prompt(text: &str) -> Value {
    let mut question = dialog("prompt", "Your name?", false);
    question["text"] = json!(text);
    question
}

fn field(screen: &Screen) -> Option<Field> {
    screen.interface.field()
}

fn press_in_field(screen: &mut Screen, key: FieldKey) -> Vec<Value> {
    assert!(screen.interface.field_key(key, ""));
    screen.interface.arrange();
    screen.interface.take_requests()
}

fn written(accept: bool, text: &str) -> Value {
    json!({ "cmd": "answer-dialog", "id": 1, "accept": accept, "text": text, "silence": false })
}

const ENTER: FieldKey = FieldKey::Enter {
    control: false,
    alt: false,
    shift: false,
};

#[test]
fn a_text_is_written_for_the_page() {
    let mut screen = asked(prompt("Ada"));
    assert_eq!(said(&screen), "Message de a.test Your name?");
    let part = screen.interface.part(Id::Written).unwrap();
    assert_eq!((part.role, part.name.as_str()), (Role::Field, "Your name?"));
    // The field is there at once, with the text of the page.
    assert_eq!(field(&screen).unwrap().text, "Ada");
    screen.interface.typed("Grace");
    screen.interface.arrange();
    assert_eq!(press_in_field(&mut screen, ENTER), [written(true, "Grace")]);

    let mut screen = asked(prompt("Ada"));
    screen.interface.typed("Grace");
    let refused = press_in_field(&mut screen, FieldKey::Escape);
    assert_eq!(refused.len(), 1);
    assert_eq!(refused[0]["accept"], false);
    assert_eq!(
        click(&mut asked(prompt("Ada")), Id::Agree),
        [written(true, "Ada")]
    );
}

/// Tab goes from the field to the buttons and comes back, and the text stays.
#[test]
fn the_keyboard_leaves_the_field_and_finds_it_again() {
    let mut screen = asked(prompt(""));
    screen.interface.typed("Grace");
    let first = field(&screen).unwrap();
    assert!(press_in_field(&mut screen, FieldKey::Next).is_empty());
    assert_eq!(field(&screen), None);
    let has_keyboard = |screen: &Screen, id| screen.interface.part(id).unwrap().has_keyboard;
    assert!(has_keyboard(&screen, Id::Refuse));
    press(&mut screen, MenuKey::Next);
    assert!(has_keyboard(&screen, Id::Agree));
    press(&mut screen, MenuKey::Next);
    let again = field(&screen).unwrap();
    assert_eq!(again.text, "Grace");
    assert_ne!(again.turn, first.turn, "the system must take the keyboard");
    press_in_field(&mut screen, FieldKey::Previous);
    assert_eq!(press(&mut screen, MenuKey::Enter), [written(true, "Grace")]);
}

/// A click in the page takes the keyboard, and the address is used while the question waits.
#[test]
fn what_is_written_is_not_lost() {
    let mut screen = asked(prompt(""));
    screen.interface.typed("Grace");
    screen.interface.stop_typing();
    screen.interface.arrange();
    assert_eq!(field(&screen), None);
    screen.click(Id::Written);
    assert_eq!(field(&screen).unwrap().text, "Grace");

    screen.interface.start_typing();
    screen.interface.arrange();
    assert!(!screen.interface.has_question());
    screen.interface.typed("https://b.test");
    screen.interface.stop_typing();
    screen.interface.arrange();
    assert_eq!(field(&screen).unwrap().text, "Grace");
    // Another question starts with its own text.
    let mut other = prompt("Ada");
    other["id"] = json!(2);
    screen.change("question", other);
    screen.click(Id::Written);
    assert_eq!(field(&screen).unwrap().text, "Ada");
}

/// A tab goes away in the middle of a password, and the page behind asks something at once: it would receive the rest.
#[test]
fn a_question_does_not_take_the_end_of_what_is_typed() {
    let on_page = || {
        let mut screen = asked(Value::Null);
        let page = json!({ "kind": "page", "url": "https://a.test/", "title": "A" });
        screen.change("page", page);
        screen
    };
    let find = || {
        let mut screen = on_page();
        screen.interface.open_find();
        screen
    };
    let form = || {
        let mut screen = on_page();
        screen.interface.toggle_form(None);
        screen
    };
    let sign = || asked(sign_in(4, "https://a.test", false));
    for (name, writing) in [
        ("find", &find as &dyn Fn() -> Screen),
        ("form", &form),
        ("password", &sign),
    ] {
        for is_late in [false, true] {
            let mut screen = writing();
            screen.interface.arrange();
            assert!(field(&screen).is_some(), "{name}");
            screen.interface.typed("blue");
            screen.interface.take_requests();
            let list = json!([{ "id": 9, "kind": "page" }]);
            let tabs = json!({ "active": 9, "list": list });
            screen.interface.receive("tabs", tabs).unwrap();
            screen
                .interface
                .receive("question", Value::Null)
                .expect("a state");
            if is_late {
                screen.interface.arrange();
            }
            let mut other = prompt("Ada");
            other["id"] = json!(7);
            screen.change("question", other);
            assert!(screen.interface.has_question(), "{name}");
            assert_eq!(field(&screen), None, "{name}, late: {is_late}");
            let asks = screen.interface.take_requests();
            assert!(!asks.contains(&json!({ "cmd": "focus-page" })), "{name}");
            // The user can look for the password on a paper.
            at(&mut screen, 60_000);
            for key in [
                MenuKey::Letter('s'),
                MenuKey::Next,
                MenuKey::Previous,
                MenuKey::Letter('e'),
                MenuKey::Enter,
                MenuKey::Down,
            ] {
                assert!(press(&mut screen, key).is_empty(), "{name}: {key:?}");
                assert!(field(&screen).is_none(), "{name}: {key:?}");
            }
            // The site takes it back: the page does not get the keyboard either.
            screen.change("question", Value::Null);
            assert!(screen.interface.take_requests().is_empty() && screen.interface.has_keyboard());
            screen.change("question", prompt("Ada"));
            assert!(field(&screen).is_none(), "{name}");

            // The user saw it, and stopped writing.
            if is_late {
                screen.click(Id::Written);
            } else {
                assert!(press(&mut screen, MenuKey::Close).is_empty(), "{name}");
                assert!(press(&mut screen, MenuKey::Enter).is_empty(), "{name}");
                press(&mut screen, MenuKey::Next);
            }
            assert_eq!(field(&screen).unwrap().text, "Ada");
            assert_eq!(press_in_field(&mut screen, ENTER), [written(true, "Ada")]);
        }
    }
}

fn sign_in(id: u32, origin: &str, refused: bool) -> Value {
    json!({
        "kind": "sign-in", "id": id, "origin": origin, "isExposed": origin.starts_with("http:"),
        "refused": refused,
    })
}

fn signed(id: u32, credentials: &Value) -> Value {
    json!({ "cmd": "answer-sign-in", "id": id, "credentials": credentials })
}

#[test]
fn a_name_and_a_password_are_given_to_a_site() {
    let mut screen = asked(sign_in(4, "http://a.test:8080", true));
    assert_eq!(
        said(&screen),
        "http://a.test:8080 demande un mot de passe Le nom d’utilisateur ou le mot de passe a été refusé. \
         La connexion n’est pas chiffrée : le réseau peut lire ce mot de passe."
    );
    let name = |screen: &Screen, id| screen.interface.part(id).unwrap().name.clone();
    assert_eq!(name(&screen, Id::Written), "Nom d’utilisateur");
    assert_eq!(name(&screen, Id::Password), "Mot de passe");
    // Nothing to send: the keyboard stays in the first field.
    assert!(press_in_field(&mut screen, ENTER).is_empty());
    assert!(!field(&screen).unwrap().is_secret);
    screen.interface.typed("ada");
    assert!(press_in_field(&mut screen, FieldKey::Next).is_empty());
    let secret = field(&screen).unwrap();
    assert!(secret.is_secret);
    assert_eq!(secret.text, "");
    screen.interface.typed("blue");
    screen.interface.arrange();
    let sent = signed(4, &json!({ "user": "ada", "password": "blue" }));
    assert_eq!(press_in_field(&mut screen, ENTER), [sent]);

    let mut screen = asked(sign_in(4, "https://a.test", false));
    assert_eq!(said(&screen), "https://a.test demande un mot de passe");
    assert_eq!(
        press_in_field(&mut screen, FieldKey::Escape),
        [signed(4, &Value::Null)]
    );
}

/// Neither on the screen, nor for the tests and the screen readers, nor in what waits for the user.
#[test]
fn a_password_is_never_shown_and_not_kept() {
    let mut screen = asked(sign_in(4, "https://a.test", false));
    screen.interface.typed("ada");
    press_in_field(&mut screen, FieldKey::Next);
    screen.interface.typed("blue");
    screen.interface.arrange();
    let all = format!("{:?}", screen.interface.parts().collect::<Vec<_>>());
    assert!(all.contains("••••") && !all.contains("blue"), "{all}");
    // The user goes to the address and comes back.
    screen.interface.start_typing();
    screen.interface.arrange();
    screen.interface.stop_typing();
    screen.interface.arrange();
    assert_eq!(field(&screen).unwrap().text, "ada");
    press_in_field(&mut screen, FieldKey::Next);
    assert_eq!(field(&screen).unwrap().text, "");

    // The site refused: nothing comes back from the first answer.
    screen.interface.typed("blue");
    press_in_field(&mut screen, ENTER);
    screen.change("question", Value::Null);
    screen.change("question", sign_in(4, "https://a.test", false));
    assert_eq!(field(&screen).unwrap().text, "");
}

/// The field of the system is under the panel. It is seen exactly where it is, and only while it is used.
#[test]
fn the_field_is_seen_through_the_panel() {
    let mut screen = asked(prompt("Ada"));
    let place = field(&screen).unwrap().area;
    let empty = |screen: &Screen| {
        let all = Rect::new(0, 0, 1280, 700);
        let mut pixels = vec![0xff12_3456; 1280 * 700];
        screen
            .interface
            .draw_panel(&mut Canvas::new(&mut pixels, all));
        let points = pixels.iter().enumerate();
        points
            .filter(|&(_, &pixel)| pixel == 0)
            .map(|(index, _)| index)
            .collect::<Vec<_>>()
    };
    let hole = empty(&screen);
    assert_eq!(hole.len() as i32, place.width() * place.height());
    assert!(
        hole.iter()
            .all(|&index| { place.contains((index % 1280) as i32, (index / 1280) as i32) })
    );
    press_in_field(&mut screen, FieldKey::Next);
    assert!(empty(&screen).is_empty());
}
