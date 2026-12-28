//! The bars of the simple style: their lengths are those of its CSS, and they ask for what the page asks for.

mod common;

use brume_native::{Column, Id, MenuKey, Part, Rect, Role, Theme};
use common::{Screen, merge};
use serde_json::{Value, json};

const CSS: &str = include_str!("../../ui/css/shared/column.css");
const THEME: &str = include_str!("../../ui/css/simple/theme.css");

fn screen(changes: Value) -> Screen {
    let mut state: Value = serde_json::from_str(include_str!("states/simple.json")).unwrap();
    merge(&mut state, changes);
    Screen::new((1200.0, 760.0), 1.0, Theme::Light, state)
}

/// A length in the CSS, by its rule and its name.
fn length(css: &'static str, rule: &str, name: &str) -> i32 {
    let after = |css: &'static str, text: &str| {
        let start = css.find(text).unwrap_or_else(|| panic!("no {text}"));
        &css[start + text.len()..]
    };
    let value = after(after(css, &format!("{rule} {{\n")), &format!(" {name}: "));
    value[..value.find("px").unwrap()].parse().unwrap()
}

fn group(id: u32) -> Id {
    Id::Column(Column::Group(id))
}

fn pin(id: u32) -> Id {
    Id::Column(Column::Pin(id))
}

#[test]
fn the_lengths_are_those_of_the_page() {
    let screen = screen(json!({}));
    let column = length(CSS, ":root[data-style]", "--column");
    let bar = length(THEME, ":root[data-style=\"simple\"]", "--bar");
    let page = screen.interface.page_area();
    // Inside the line of its card.
    assert_eq!((page.left, page.top), (column + 1, bar + 1));
    assert_eq!((page.right, page.bottom), (1200 - 11, 760 - 11));
    let find = screen.area(Id::Column(Column::Find));
    assert_eq!((find.left, find.top), (12, bar + 2));
    assert_eq!(find.height(), length(CSS, ".find-tab", "height"));
    let first = screen.area(pin(1));
    assert_eq!(first.top, find.bottom + 10);
    assert_eq!(first.height(), length(CSS, "}\n\n  .pin", "height"));
    assert_eq!(screen.area(pin(2)).left - first.right, 6);
    let head = screen.area(group(1));
    assert_eq!((head.top, head.height()), (first.bottom + 12, 32));
    let tabs = [2, 3].map(|id| screen.area(Id::Tab(id)));
    assert_eq!((tabs[0].left, tabs[0].top), (24, head.bottom));
    assert_eq!((tabs[1].top, tabs[1].height()), (tabs[0].bottom, 36));
    assert_eq!(screen.area(group(2)).top, tabs[1].bottom + 10);
    let height = json!({ "settings": { "tabHeight": 28 } });
    assert_eq!(self::screen(height).area(Id::Tab(2)).height(), 28);
}

#[test]
fn a_narrow_column_keeps_the_icons() {
    let screen = screen(json!({ "settings": { "sidebarCollapsed": true } }));
    assert_eq!(
        screen.interface.page_area().left,
        length(CSS, ".is-collapsed", "width") + 1
    );
    let tab = screen.area(Id::Tab(6));
    assert_eq!((tab.width(), tab.height()), (44, 40));
    assert_eq!(screen.area(group(2)).height(), 44);
    // The head of an open group is only the line of its colour.
    assert!(screen.area(group(1)).right <= screen.area(Id::Tab(2)).left);
}

#[test]
fn a_folded_group_hides_its_tabs() {
    let mut screen = screen(json!({}));
    let is_there = |screen: &Screen, id| screen.interface.part(id).is_some();
    assert!(is_there(&screen, Id::Tab(2)) && !is_there(&screen, Id::Tab(4)));
    // Its icon at the top is enough for a pinned site.
    assert!(!is_there(&screen, Id::Tab(1)));
    let fold = |id: u32, folded: bool| json!({ "cmd": "group", "action": "fold", "id": id, "folded": folded });
    assert_eq!(screen.click(group(1)), [fold(1, true)]);
    assert_eq!(screen.click(group(2)), [fold(2, false)]);
}

#[test]
fn each_part_asks_for_what_the_page_asks_for() {
    let mut screen =
        screen(json!({ "settings": { "barButtons": ["overview", "bookmarks", "reopen"] } }));
    let open = |panel: &str| json!({ "cmd": "open", "panel": panel });
    let run = |action: &str| json!({ "cmd": "run", "action": action });
    let column = Id::Column;
    for (id, request) in [
        (column(Column::Find), open("palette")),
        (column(Column::Overview), open("overview")),
        (column(Column::Bookmarks), open("bookmarks")),
        (column(Column::Settings), run("settings")),
        (
            pin(2),
            json!({ "cmd": "group", "action": "open-pin", "id": 2 }),
        ),
        (Id::NewTab, run("new-tab")),
        (Id::Tab(7), json!({ "cmd": "select-tab", "id": 7 })),
        (Id::CloseTab(6), json!({ "cmd": "close-tab", "id": 6 })),
        (
            Id::MuteTab(7),
            json!({ "cmd": "mute-tab", "id": 7, "muted": true }),
        ),
    ] {
        assert_eq!(screen.click(id), [request], "{id:?}");
    }
    let mut reopen = screen.interface.parts();
    assert!(reopen.any(|part| part.id == column(Column::Reopen) && part.is_enabled));
}

/// Brume offers to put the tabs in groups, with the words of the page.
#[test]
fn the_offer_knows_one_group_from_several() {
    for (language, groups, text) in [
        ("french", 1, "28 onglets peuvent aller dans un groupe"),
        ("french", 3, "28 onglets peuvent aller dans 3 groupes"),
        ("english", 1, "28 tabs can go in a group"),
    ] {
        let mut screen = screen(json!({
            "settings": { "language": language },
            "tabs": { "possible": { "tabs": 28, "groups": groups } },
        }));
        let offer = screen.interface.part(Id::Column(Column::Offer)).unwrap();
        assert_eq!(offer.name.replace('\u{a0}', " "), text);
        let tidy = json!({ "cmd": "group", "action": "tidy" });
        assert_eq!(screen.click(Id::Column(Column::Tidy)), [tidy]);
    }
}

/// The card of a group is the one of the page of the interface.
#[test]
fn the_other_button_of_the_mouse_opens_their_menu_or_their_card() {
    let mut screen = screen(json!({}));
    for (id, first, count) in [
        (Id::Tab(6), "Épingler", 9),
        (pin(1), "Désépingler", 8),
        (pin(2), "Désépingler", 2),
    ] {
        let (x, y) = screen.middle(id);
        screen.interface.right_clicked(x, y);
        screen.interface.arrange();
        let lines = screen
            .interface
            .parts()
            .filter(|part| part.role == Role::Item);
        let lines: Vec<&str> = lines.map(|part| part.name.as_str()).collect();
        assert_eq!((lines[0], lines.len()), (first, count), "{lines:?}");
        screen.interface.menu_key(MenuKey::Close);
        screen.interface.arrange();
        assert_eq!(
            screen.interface.take_requests(),
            [json!({ "cmd": "focus-page" })]
        );
    }
    let (x, y) = screen.middle(group(2));
    screen.interface.right_clicked(x, y);
    let data = json!({ "group": 2, "x": f64::from(x), "y": f64::from(y) });
    let request = json!({ "cmd": "open", "panel": "group-edit", "data": data });
    assert_eq!(screen.interface.take_requests(), [request]);
    let (x, y) = screen.middle(pin(1));
    screen.interface.middle_clicked(x, y);
    let close = json!({ "cmd": "close-tab", "id": 1 });
    assert_eq!(screen.interface.take_requests(), [close]);
}

/// The place of a tab is counted among those that can be seen, as in the page.
#[test]
fn a_tab_is_dragged_among_those_that_are_shown() {
    let mut screen = screen(json!({}));
    let (x, y) = screen.middle(Id::Tab(9));
    let (_, over) = screen.middle(Id::Tab(6));
    screen.interface.mouse_moved(x, y);
    screen.interface.mouse_pressed(x, y);
    screen.interface.mouse_moved(x, over - 2);
    let requests = screen.interface.take_requests();
    // Two tabs of the open group are before it. Those of the folded one do not count.
    let moved = json!({ "cmd": "move-tab", "id": 9, "index": 2 });
    assert_eq!(requests.last(), Some(&moved));
}

/// At the top, the pinned tabs and the folded groups are in the line, but nothing moves among them.
#[test]
fn a_tab_at_the_top_is_dragged_among_those_that_can_move() {
    let mut screen = screen(json!({ "settings": { "tabLayout": "horizontal" } }));
    let (x, y) = screen.middle(Id::Tab(9));
    let (before, _) = screen.middle(Id::Tab(8));
    screen.interface.mouse_moved(x, y);
    screen.interface.mouse_pressed(x, y);
    screen.interface.mouse_moved(before - 2, y);
    // The tab 1 is pinned, 4 and 5 are in the folded group: 2, 3, 6 and 7 stay before it.
    let moved = json!({ "cmd": "move-tab", "id": 9, "index": 4 });
    assert_eq!(screen.interface.take_requests().last(), Some(&moved));
}

/// The name of a site that the user hides from the shared screens.
#[test]
fn a_hidden_pin_does_not_say_its_name() {
    let hidden = json!([{ "id": 2, "title": "", "icon": null, "veiled": true }]);
    let screen = screen(json!({ "tabs": { "pins": hidden } }));
    let mut parts = screen.interface.parts();
    let hidden = parts.find(|part| part.id == pin(2)).unwrap();
    assert_eq!(hidden.name, "Page voilée");
}

/// The page of a new tab has the bookmarks as cards, and the groups of the last time.
#[test]
fn a_new_tab_has_its_field_and_its_cards() {
    let bookmark = |id: u32| json!({ "id": id, "title": format!("Site {id}"), "url": "https://sea.test/", "folder": "" });
    let kept = json!([{ "name": "Voyage", "colour": 0, "count": 5, "titles": ["Cartes"] }]);
    let mut screen = screen(json!({
        "page": { "kind": "new-tab" },
        "bookmarks": [bookmark(1), bookmark(2)],
        "tabs": { "kept": kept },
    }));
    assert!(screen.interface.part(Id::Address).is_none());
    let (search, first) = (screen.area(Id::Search), screen.area(Id::OpenBookmark(1)));
    assert!(first.top > search.bottom);
    assert_eq!((first.width(), first.height()), (102, 98));
    assert_eq!(screen.area(Id::OpenBookmark(2)).left - first.right, 12);
    let resume = json!({ "cmd": "group", "action": "resume", "index": 0 });
    assert_eq!(screen.click(Id::Column(Column::Resume(0))), [resume]);
    screen.interface.start_typing();
    screen.interface.arrange();
    let field = screen.interface.field().unwrap();
    assert!(field.is_of_system && field.area.common(search) == field.area);
}

/// The palette says where each tab is, and shows what the chosen one looks like.
#[test]
fn the_palette_shows_the_chosen_tab() {
    const PANELS: &str = include_str!("../../ui/css/shared/panels.css");
    let mut screen = screen(json!({}));
    screen.change("tabs", json!({ "active": 1, "groups": [{ "id": 1, "name": "Sea" }], "list": [
        { "id": 1, "kind": "page", "title": "Here", "url": "https://here.test/" },
        { "id": 2, "kind": "page", "title": "Tides", "url": "https://sea.test/", "group": 1, "picture": 4 },
        { "id": 3, "kind": "page", "title": "Alone", "url": "https://alone.test/x", "veiled": true, "picture": 5 },
    ] }));
    assert!(screen.interface.missing_look().is_none());
    screen.interface.open_palette();
    screen.interface.arrange();
    let frame = screen.area(Id::PaletteFrame);
    assert_eq!(frame.width(), 820);
    let field = length(PANELS, ".palette-field .field-text", "height");
    assert_eq!(screen.area(Id::Palette).height(), field);
    let names = [0, 1].map(|index| {
        screen
            .interface
            .part(Id::Result(index))
            .unwrap()
            .name
            .clone()
    });
    assert_eq!(names, ["Tides, Sea", "Alone, alone.test/x"]);
    // The two tabs, their group, then what Brume can do.
    let rows = [0, 1, 2, 3].map(|index| screen.area(Id::Result(index)));
    assert_eq!(
        rows.map(|row| row.height()),
        [52, 52, 52, length(PANELS, "}\n\n  .result", "height")]
    );
    assert_eq!(frame.right - rows[0].right, 319);
    assert_eq!(screen.interface.missing_look(), Some((2, 4)));
    let file = include_bytes!("pictures/page.jpg");
    screen.interface.set_look((2, 4), file);
    assert!(screen.interface.missing_look().is_none());
}

/// What is in a bar stays in it, however narrow the window is.
#[test]
fn nothing_goes_out_of_a_small_window() {
    let mut state: Value = serde_json::from_str(include_str!("states/simple.json")).unwrap();
    for width in [480.0, 640.0, 900.0, 1400.0] {
        for (layout, is_collapsed) in [
            ("vertical", false),
            ("vertical", true),
            ("horizontal", false),
        ] {
            let settings = json!({ "tabLayout": layout, "sidebarCollapsed": is_collapsed });
            merge(&mut state, json!({ "settings": settings }));
            let screen = Screen::new((width, 500.0), 1.25, Theme::Dark, state.clone());
            let window = Rect::new(0, 0, screen.size.0, screen.size.1);
            let bar =
                |part: &&Part| part.area.top < 50 && !matches!(part.id, Id::Drag | Id::Tab(_));
            for part in screen.interface.parts().filter(|part| bar(part)) {
                assert_eq!(
                    part.area.common(window),
                    part.area,
                    "{width} {layout} {:?}",
                    part.id
                );
            }
            let address = screen.area(Id::Address);
            assert!(address.width() > 15, "{width} {layout}: {address:?}");
        }
    }
}

/// The card of a tab comes when the mouse rests on it, and lets the mouse through.
#[test]
fn a_card_shows_the_tab_under_the_mouse() {
    const PANELS: &str = include_str!("../../ui/css/shared/panels.css");
    let mut screen = screen(json!({}));
    let rest = |screen: &mut Screen, id: Id, (start, time): (u64, u64)| {
        screen.interface.set_time(start);
        screen.move_to(id);
        screen.interface.set_time(start + time);
        screen.interface.arrange();
        screen.interface.part(Id::TabLook).map(|part| part.area)
    };
    assert_eq!(rest(&mut screen, Id::Tab(7), (1000, 599)), None);
    // It comes without another gesture.
    assert!(screen.interface.next_move().is_some_and(|wait| wait <= 1));
    screen.interface.take_requests();
    screen.interface.set_time(1600);
    screen.interface.arrange();
    let card = screen.area(Id::TabLook);
    assert_eq!(
        screen.interface.take_requests(),
        [json!({ "cmd": "previews" })]
    );
    assert_eq!(card.width(), length(PANELS, "  .tab-look", "width"));
    assert_eq!(card.top, screen.area(Id::Tab(7)).top);
    assert!(card.left > screen.area(Id::Tab(7)).right);
    assert!(!screen.interface.is_panel_used());

    // Another tab starts the wait again, and the press shows the page itself.
    assert_eq!(rest(&mut screen, Id::Tab(8), (2000, 599)), None);
    assert!(rest(&mut screen, Id::Tab(8), (2000, 600)).is_some());
    screen.change("tabs", json!({ "active": 8 }));
    assert!(screen.interface.part(Id::TabLook).is_none());

    let mut screen = self::screen(json!({}));
    assert_eq!(
        rest(&mut screen, Id::Tab(6), (1000, 5000)),
        None,
        "the tab in use"
    );
    let (x, y) = screen.middle(Id::Tab(7));
    screen.interface.right_clicked(x, y);
    screen.interface.arrange();
    assert_eq!(
        rest(&mut screen, Id::Tab(8), (1000, 5000)),
        None,
        "under a menu"
    );
    for off in [
        json!({ "hoverPreview": false }),
        json!({ "tabLayout": "horizontal" }),
    ] {
        let mut screen = self::screen(json!({ "settings": off }));
        assert_eq!(rest(&mut screen, Id::Tab(7), (1000, 5000)), None);
    }
}
