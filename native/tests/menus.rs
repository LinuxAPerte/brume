//! The menus: what they offer, with the mouse and with the keyboard.

mod common;

use brume_native::{Id, MenuKey, Role, Theme};
use common::Screen;
use serde_json::{Value, json};

fn focus_page() -> Value {
    json!({ "cmd": "focus-page" })
}

fn names(screen: &Screen) -> Vec<String> {
    let parts = screen.interface.parts();
    let lines = parts.filter(|part| part.role == Role::Item);
    lines.map(|part| part.name.clone()).collect()
}

/// The line that the keyboard is on.
fn current(screen: &mut Screen) -> Option<String> {
    screen.interface.arrange();
    let mut parts = screen.interface.parts();
    let line = parts.find(|part| part.role == Role::Item && part.is_selected);
    line.map(|part| part.name.clone())
}

#[test]
fn the_main_menu_is_drawn_and_used_with_the_mouse() {
    let mut screen = Screen::new((1280.0, 700.0), 1.0, Theme::Light, json!({}));
    assert_eq!(screen.click(Id::Menu), Vec::<Value>::new());
    assert!(screen.interface.has_menu());
    assert_eq!(names(&screen).len(), 12);
    assert!(names(&screen).iter().any(|name| name == "Capturer la page"));
    // Nothing else answers while it is open.
    assert_eq!(screen.click(Id::Reload), [focus_page()]);
    assert!(!screen.interface.has_menu());

    screen.click(Id::Menu);
    // The zoom does not close it.
    let zoom = json!({ "cmd": "run", "action": "zoom-in" });
    assert_eq!(screen.click(Id::ZoomIn), [zoom]);
    assert!(screen.interface.has_menu());
    let line = screen.line("Imprimer");
    let print = json!({ "cmd": "run", "action": "print" });
    assert_eq!(screen.click(line), [focus_page(), print]);
    assert!(screen.interface.panel_area().is_none());
}

#[test]
fn a_menu_is_used_with_the_keyboard() {
    let mut screen = Screen::new((1280.0, 700.0), 1.0, Theme::Light, json!({}));
    screen.click(Id::Menu);
    let press = |screen: &mut Screen, key| {
        screen.interface.menu_key(key);
        current(screen)
    };
    let name = |name: &str| Some(name.to_owned());
    assert_eq!(current(&mut screen), None);
    assert_eq!(press(&mut screen, MenuKey::Down), name("Nouvel onglet"));
    assert_eq!(press(&mut screen, MenuKey::Up), name("Réglages"));
    assert_eq!(press(&mut screen, MenuKey::Down), name("Nouvel onglet"));
    assert_eq!(press(&mut screen, MenuKey::Last), name("Réglages"));
    // The same letter goes from line to line.
    let r = MenuKey::Letter('R');
    assert_eq!(press(&mut screen, r), name("Rouvrir l’onglet fermé"));
    assert_eq!(press(&mut screen, r), name("Rechercher dans la page"));
    assert_eq!(
        press(&mut screen, MenuKey::Letter('$')),
        name("Rechercher dans la page")
    );
    assert!(screen.interface.take_requests().is_empty());
    screen.interface.menu_key(MenuKey::Enter);
    let find = json!({ "cmd": "run", "action": "find" });
    assert_eq!(screen.interface.take_requests(), [focus_page(), find]);
    assert!(!screen.interface.has_menu());

    screen.click(Id::Menu);
    screen.interface.menu_key(MenuKey::Close);
    assert_eq!(screen.interface.take_requests(), [focus_page()]);
    // Without a menu, the keys belong to somebody else.
    screen.interface.menu_key(MenuKey::Enter);
    assert!(screen.interface.take_requests().is_empty());
}

#[test]
fn a_line_that_cannot_be_used_does_nothing() {
    let changes = json!({ "page": { "problem": { "kind": "crashed" } } });
    let mut screen = Screen::new((1280.0, 700.0), 1.0, Theme::Light, changes);
    screen.click(Id::Menu);
    let line = screen.line("Rechercher dans la page");
    let part = screen.interface.part(line).unwrap();
    assert!(!part.is_enabled);
    assert_eq!(screen.click(line), Vec::<Value>::new());
    assert!(screen.interface.has_menu());
    for _ in 0..names(&screen).len() {
        screen.interface.menu_key(MenuKey::Down);
        assert_ne!(
            current(&mut screen).as_deref(),
            Some("Rechercher dans la page")
        );
    }
}

#[test]
fn a_menu_goes_away_with_what_it_is_about() {
    let mut screen = Screen::new((1280.0, 700.0), 1.0, Theme::Light, json!({}));
    let (x, y) = screen.middle(Id::Tab(3));
    screen.interface.right_clicked(x, y);
    screen.interface.arrange();
    let count = names(&screen).len();
    assert_eq!(count, 9);
    // The page changes behind it: it stays.
    screen.change("downloads", json!([]));
    assert!(screen.interface.has_menu());
    let others = json!({ "active": 2, "canReopen": true, "list": [{ "id": 2, "kind": "page" }] });
    screen.change("tabs", others);
    assert!(!screen.interface.has_menu());
}

#[test]
fn a_menu_stays_in_a_small_window() {
    let mut screen = Screen::new((420.0, 300.0), 1.5, Theme::Light, json!({}));
    screen.click(Id::Menu);
    let place = screen.interface.panel_area().unwrap();
    assert!(place.left >= 0 && place.top >= 0);
    assert!(place.right <= screen.size.0 && place.bottom <= screen.size.1);
    // The line chosen with the keyboard comes in sight.
    screen.interface.menu_key(MenuKey::Last);
    screen.interface.arrange();
    let line = screen.area(screen.line("Réglages"));
    assert!(line.bottom <= place.bottom && line.top >= place.top);
}

fn right_click(target: Value) -> Screen {
    let items: Vec<Value> = ["back", "reload", "copy", "paste", "saveLinkAs", "strange"]
        .iter()
        .zip(10..)
        .map(|(name, command)| json!({ "name": name, "command": command, "enabled": *name != "back" }))
        .collect();
    let opens = target["link"].is_string();
    let menu = json!({ "target": target, "opensLink": opens, "items": items, "inPage": true });
    let mut screen = Screen::new((1280.0, 700.0), 1.0, Theme::Light, json!({}));
    screen.change("menu", menu);
    screen
}

fn close_menu() -> Value {
    json!({ "cmd": "menu", "command": null })
}

#[test]
fn a_page_has_its_menu_with_the_commands_of_the_engine() {
    let mut screen = right_click(json!({ "x": 400, "y": 300 }));
    assert_eq!(names(&screen), ["Page précédente", "Recharger"]);
    let back = screen.line("Page précédente");
    assert!(!screen.interface.part(back).unwrap().is_enabled);
    let reload = json!({ "cmd": "menu", "command": 11 });
    let line = screen.line("Recharger");
    assert_eq!(screen.click(line), [focus_page(), reload, close_menu()]);
}

#[test]
fn a_link_and_a_text_have_their_own_lines() {
    let link = "https://sea.test/?utm_source=x";
    let mut screen = right_click(json!({ "x": 400, "y": 300, "link": link }));
    let known = [
        "Ouvrir dans un nouvel onglet",
        "Ouvrir en arrière-plan",
        "Copier le lien sans pistage",
        "Enregistrer le lien sous…",
    ];
    assert_eq!(names(&screen), known);
    let line = screen.line(known[1]);
    let open = json!({ "cmd": "open-from-menu", "image": false, "background": true });
    assert_eq!(screen.click(line), [focus_page(), open, close_menu()]);

    let words = "\n des mots choisis dans une longue page \n";
    let mut screen = right_click(json!({ "x": 400, "y": 300, "selection": words }));
    assert_eq!(names(&screen).len(), 2);
    screen.interface.menu_key(MenuKey::Last);
    let search = current(&mut screen).unwrap();
    assert!(search.contains("des mots choisis dans un…"), "{search}");
    screen.interface.menu_key(MenuKey::Enter);
    let search = json!({ "cmd": "search", "text": words.trim() });
    assert_eq!(
        screen.interface.take_requests(),
        [focus_page(), search, close_menu()]
    );
}

/// The engine waits for an answer.
#[test]
fn the_menu_of_a_page_always_ends_with_an_answer() {
    let target = json!({ "x": 400, "y": 300, "editable": true });
    let mut screen = right_click(target.clone());
    screen.interface.menu_key(MenuKey::Close);
    assert_eq!(
        screen.interface.take_requests(),
        [close_menu(), focus_page()]
    );
    let mut screen = right_click(target);
    // The page took the keyboard.
    screen.interface.close_menu();
    assert_eq!(screen.interface.take_requests(), [close_menu()]);
    let mut screen = right_click(json!({}));
    screen.change("menu", Value::Null);
    assert!(!screen.interface.has_menu());
    assert!(screen.interface.take_requests().is_empty());
}

#[test]
fn a_menu_near_the_bottom_goes_up() {
    let screen = right_click(json!({ "x": 400, "y": 690 }));
    let place = screen.interface.panel_area().unwrap();
    assert!(place.bottom <= 700 && place.top > 500, "{place:?}");
}

/// The menu opens under the mouse. The systems then say where it is, which is not a gesture.
#[test]
fn the_first_key_counts_in_a_menu_that_opened_under_the_mouse() {
    let mut screen = right_click(json!({ "x": 400, "y": 300, "link": "https://sea.test/" }));
    screen.interface.menu_key(MenuKey::Down);
    screen.interface.mouse_moved(400, 300);
    screen.interface.mouse_moved(401, 302);
    let first = current(&mut screen);
    assert_eq!(first.as_deref(), Some("Ouvrir dans un nouvel onglet"));
    // A real move chooses.
    let line = screen.line("Ouvrir en arrière-plan");
    screen.move_to(line);
    assert_eq!(
        current(&mut screen).as_deref(),
        Some("Ouvrir en arrière-plan")
    );
    // Coming back to where it opened chooses too.
    let (x, y) = screen.middle(screen.line("Ouvrir dans un nouvel onglet"));
    screen.interface.mouse_moved(x, y);
    assert_eq!(current(&mut screen), first);
}
