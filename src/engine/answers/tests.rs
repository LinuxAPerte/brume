use super::{Decision::*, Way::*, *};

const PAY: &str = "https://shop.example/pay";
const OTHER: &str = "https://shop.example/other";

/// A tab, with the number of its last navigation.
#[derive(Default)]
struct Tab {
    answers: Answers,
    id: u64,
    is_silent: bool,
}

impl Tab {
    fn leaves(&mut self, address: &str, way: Way, shows_form: bool, by_user: bool) -> Decision {
        self.id += 1;
        self.answers.leaves(&Departure {
            id: self.id,
            address,
            way,
            shows_form,
            is_silent: self.is_silent,
            by_user,
        })
    }

    fn goes(&mut self, address: &str, way: Way, shows_form: bool) {
        assert_eq!(self.leaves(address, way, shows_form, true), Go);
    }

    fn shows(&mut self, address: &str, way: Way, shows_form: bool) {
        self.goes(address, way, shows_form);
        self.arrives();
    }

    fn arrives(&mut self) {
        self.answers.arrives(self.id, false);
        self.stays(true);
    }

    /// Alone, without a new page: a file, an empty answer, a stop, or a part of the same page.
    fn stays(&mut self, is_success: bool) {
        assert!(!self.answers.ends(self.id, is_success));
    }

    /// The engine does not show the form.
    fn reload(&mut self, address: &str) -> Decision {
        self.leaves(address, Reload, false, true)
    }

    fn refuses(&mut self, address: &str) {
        assert_eq!(self.reload(address), Ask);
        self.answers.answered(address, false);
    }

    fn paid() -> Self {
        let mut tab = Self::default();
        tab.shows(PAY, New, true);
        tab
    }
}

/// The way, whether the engine shows a form, whether the page on screen answers one, and whether the user agreed.
#[test]
fn a_form_leaves_again_only_after_a_yes() {
    for (way, shows_form, is_shown, is_agreed, decision) in [
        (Reload, true, true, false, Ask),
        (Reload, false, true, false, Ask),
        (Reload, true, false, false, Ask),
        (Reload, false, false, false, Go),
        (Reload, true, true, true, Go),
        (Reload, false, true, true, Go),
        (New, true, true, false, Go),
        (New, false, true, false, Go),
        (History, true, true, false, Go),
        (History, false, false, false, Go),
    ] {
        // What the engine tells besides the form changes nothing.
        for is_silent in [false, true] {
            let mut tab = Tab::default();
            tab.shows(PAY, New, is_shown);
            if is_agreed {
                tab.answers.agrees(PAY);
            }
            tab.is_silent = is_silent;
            let decided = tab.leaves(PAY, way, shows_form, true);
            let case = (way, shows_form, is_shown, is_agreed, is_silent);
            assert_eq!(decided, decision, "{case:?}");
        }
    }
}

#[test]
fn a_yes_is_for_one_departure_of_one_page() {
    let mut tab = Tab::paid();
    assert_eq!(tab.reload(PAY), Ask);
    tab.answers.agrees(PAY);
    tab.answers.answered(PAY, true);
    tab.shows(PAY, Reload, false);
    tab.refuses(PAY);

    tab.answers.agrees(OTHER);
    tab.refuses(PAY);
    tab.answers.agrees(PAY);
    tab.answers.forget();
    tab.refuses(PAY);
}

#[test]
fn the_page_cannot_ask_without_end() {
    let mut tab = Tab::paid();
    assert_eq!(tab.leaves(PAY, Reload, false, false), Ask);
    assert_eq!(tab.leaves(PAY, Reload, false, false), Stop);
    assert_eq!(tab.reload(PAY), Stop);
    tab.answers.answered(PAY, false);
    assert_eq!(tab.leaves(PAY, Reload, false, false), Stop);
    tab.refuses(PAY);
}

#[test]
fn a_part_of_the_page_is_the_same_page() {
    let part = &format!("{PAY}#total");
    let mut tab = Tab::paid();
    tab.goes(part, New, false);
    tab.stays(true);
    tab.refuses(part);
    tab.shows(OTHER, New, false);
    tab.shows(part, History, false);
    tab.refuses(part);
}

#[test]
fn what_never_becomes_the_page_changes_nothing() {
    // The page of the form has the address of its answer.
    let mut tab = Tab::default();
    tab.shows(PAY, New, false);
    tab.goes(PAY, New, true);
    tab.goes(PAY, Reload, false);
    tab.goes(PAY, New, true);
    tab.stays(false);
    tab.goes(PAY, Reload, false);

    let mut tab = Tab::paid();
    for shows_form in [false, true] {
        tab.goes(OTHER, New, shows_form);
        tab.stays(false);
        tab.refuses(PAY);
    }
}

/// A link to a part of the page does not stop the form that is on its way.
#[test]
fn two_navigations_can_be_on_their_way() {
    let mut tab = Tab::default();
    tab.goes(PAY, New, true);
    let form = tab.id;
    tab.goes(&format!("{OTHER}#top"), New, false);
    tab.stays(true);
    tab.answers.arrives(form, false);
    tab.refuses(PAY);
}

/// Nobody knows whether the site has received the form.
#[test]
fn the_error_of_a_form_asks_too() {
    let mut tab = Tab::default();
    tab.goes(PAY, New, true);
    tab.answers.arrives(tab.id, true);
    tab.stays(false);
    tab.refuses(PAY);
}

/// Most sites answer a form this way, and a question there would be for nothing.
#[test]
fn a_page_where_the_site_leads_a_form_needs_a_word_of_the_engine() {
    for (shows_form, is_silent, decision) in
        [(false, false, Go), (true, false, Ask), (false, true, Ask)]
    {
        for is_visited_again in [false, true] {
            let mut tab = Tab::default();
            tab.goes(PAY, New, true);
            tab.answers.redirected(tab.id, OTHER);
            tab.arrives();
            if is_visited_again {
                tab.shows("https://shop.example/", New, false);
                tab.shows(OTHER, History, false);
            }
            tab.is_silent = is_silent;
            let decided = tab.leaves(OTHER, Reload, shows_form, true);
            let case = (shows_form, is_silent, is_visited_again);
            assert_eq!(decided, decision, "{case:?}");
        }
    }
}

#[test]
fn a_page_without_a_form_never_asks() {
    let mut tab = Tab {
        is_silent: true,
        ..Tab::default()
    };
    tab.goes(PAY, New, false);
    tab.answers.redirected(tab.id, OTHER);
    tab.arrives();
    tab.goes(OTHER, Reload, false);
}

#[test]
fn a_request_can_show_the_form_that_the_navigation_hid() {
    let mut tab = Tab::default();
    tab.goes(PAY, New, false);
    tab.answers.sends(OTHER);
    tab.arrives();
    tab.goes(PAY, Reload, false);
    tab.answers.sends(PAY);
    tab.arrives();
    tab.refuses(PAY);
}

#[test]
fn the_history_brings_back_the_answer_to_a_form() {
    let mut tab = Tab::paid();
    tab.shows(OTHER, New, false);
    tab.goes(OTHER, Reload, false);
    tab.shows(PAY, History, false);
    tab.refuses(PAY);

    // Kept whole in memory, the page comes back without a word of its content.
    tab.shows(OTHER, New, false);
    tab.goes(PAY, History, false);
    tab.stays(true);
    tab.refuses(PAY);
}

#[test]
fn an_answer_that_was_not_kept_is_asked_for() {
    let mut tab = Tab::paid();
    tab.shows(OTHER, New, false);
    tab.goes(PAY, History, true);
    tab.answers.arrives(tab.id, true);
    assert!(tab.answers.ends(tab.id, false));
    tab.answers.asks();
    assert_eq!(tab.reload(PAY), Stop);
    tab.answers.answered(PAY, false);
    tab.refuses(PAY);
}

#[test]
fn the_memory_of_a_tab_has_an_end() {
    let mut tab = Tab::default();
    for index in 0..3 * MOST {
        tab.shows(&format!("{PAY}/{index}"), New, true);
        tab.goes(OTHER, New, true);
    }
    let Answers { past, coming, .. } = tab.answers;
    assert_eq!((past.len(), coming.len()), (MOST, MOST));
}
