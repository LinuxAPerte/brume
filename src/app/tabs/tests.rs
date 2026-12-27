use super::*;
use crate::app::opening::Target;

fn tabs(count: usize) -> Tabs {
    let mut tabs = Tabs::default();
    for number in 0..count {
        let tab = tabs.add(Kind::Page, None);
        tab.url = format!("https://example.com/{number}");
    }
    tabs.select(1);
    tabs
}

fn order(tabs: &Tabs) -> Vec<TabId> {
    tabs.iter().map(|tab| tab.id).collect()
}

#[test]
fn closing_selects_the_neighbour() {
    let mut tabs = tabs(3);
    tabs.select(2);
    tabs.close(2);
    assert_eq!(tabs.active_id(), Some(3));
    tabs.close(3);
    assert_eq!(tabs.active_id(), Some(1));
    tabs.close(1);
    assert_eq!(tabs.active_id(), None);
}

#[test]
fn the_last_tab_left_stays_the_same_when_nothing_was_left() {
    let mut tabs = tabs(3);
    let is_hidden = |tabs: &Tabs, id| tabs.get(id).unwrap().sleep.hidden_since.is_some();
    assert_eq!(tabs.last_left(), None);
    tabs.select(2);
    assert_eq!(tabs.last_left(), Some(1));
    assert!(is_hidden(&tabs, 1));
    tabs.select(2);
    assert_eq!(tabs.last_left(), Some(1));
    assert!(!is_hidden(&tabs, 2));
    tabs.close(2);
    tabs.select(3);
    assert_eq!(tabs.last_left(), Some(1));
}

#[test]
fn closing_a_child_goes_back_to_its_opener() {
    let mut tabs = tabs(3);
    let place = tabs.position_after(1);
    let child = tabs.add(Kind::Page, place);
    child.opener = Some(1);
    let child = child.id;
    assert_eq!(order(&tabs), [1, child, 2, 3]);
    assert_eq!(tabs.position_after(1), Some(2));
    tabs.select(child);
    tabs.close(child);
    assert_eq!(tabs.active_id(), Some(1));
}

#[test]
fn what_a_pinned_tab_opens_comes_after_the_pins_and_the_groups() {
    let mut tabs = tabs(4);
    tabs.new_group(2, "Sea");
    tabs.get_mut(1).unwrap().pin = Some(7);
    tabs.arrange();
    for expected in [2, 3] {
        assert_eq!(tabs.position_after(1), Some(expected));
        tabs.add(Kind::Page, Some(expected)).opener = Some(1);
    }
    let former = order(&tabs);
    tabs.arrange();
    assert_eq!(order(&tabs), former);
}

#[test]
fn closed_tabs_come_back_in_reverse_order() {
    let mut tabs = tabs(3);
    tabs.close(1);
    tabs.close(3);
    let mut take = || tabs.take_closed().map(|closed| (closed.url, closed.index));
    assert_eq!(take(), Some(("https://example.com/2".into(), 1)));
    assert_eq!(take(), Some(("https://example.com/0".into(), 0)));
    assert_eq!(take(), None);
}

#[test]
fn any_closed_tab_can_come_back_once() {
    let mut tabs = tabs(4);
    for id in [3, 1, 2] {
        tabs.close(id);
    }
    let known = |tabs: &Tabs| tabs.closed().map(|closed| closed.id).collect::<Vec<_>>();
    assert_eq!(known(&tabs), [2, 1, 3]);
    let closed = tabs.take_closed_tab(1).unwrap();
    assert_eq!((closed.id, &*closed.url), (1, "https://example.com/0"));
    assert_eq!(tabs.take_closed_tab(1), None);
    assert_eq!(known(&tabs), [2, 3]);
    for _ in 0..MAX_CLOSED {
        let tab = tabs.add(Kind::Page, None);
        tab.url = "https://example.com/".into();
        let id = tab.id;
        tabs.close(id);
    }
    assert_eq!(known(&tabs).len(), MAX_CLOSED);
    assert_eq!(tabs.take_closed_tab(2), None);
}

#[test]
fn a_closed_tab_does_not_name_the_page_that_it_was_leaving() {
    let mut tabs = tabs(1);
    let mut close = |change: fn(&mut Tab)| {
        let tab = tabs.add(Kind::Page, None);
        tab.title = "My account".into();
        tab.icon = Some(1);
        change(tab);
        let id = tab.id;
        tabs.close(id);
        let closed = tabs.take_closed().unwrap();
        (closed.url, closed.title, closed.has_icon)
    };
    let next = "https://example.com/next";
    let account = ("https://bank.test/".into(), "My account".into(), true);
    assert_eq!(close(|tab| tab.url = "https://bank.test/".into()), account);
    let leaving = close(|tab| {
        tab.url = "https://bank.test/".into();
        tab.target = Some(Target::chosen("https://example.com/next".into()));
    });
    assert_eq!(leaving, (next.into(), String::new(), false));
    // The text of the link, until the page is opened.
    let waiting = close(|tab| {
        tab.target = Some(Target::chosen("https://example.com/next".into()));
    });
    assert_eq!(waiting, (next.into(), "My account".into(), true));
}

#[test]
fn moving_around() {
    let mut tabs = tabs(3);
    assert_eq!(tabs.neighbour(-1), Some(3));
    assert_eq!(tabs.neighbour(1), Some(2));
    assert_eq!(tabs.at_shortcut(1), Some(2));
    assert_eq!(tabs.at_shortcut(8), Some(3));
    assert_eq!(tabs.at_shortcut(5), None);
    tabs.drag(1, 9);
    assert_eq!(order(&tabs), [2, 3, 1]);
}
