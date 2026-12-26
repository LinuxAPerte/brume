//! Pages that answer a form, such as a payment: loading one again sends the form again.
//!
//! The page on screen is enough to ask the user first, whatever the engine tells of a reload. Only a page
//! where the site has led the form needs a word of the engine: its reload nearly never sends anything.

/// The engine keeps no more pages than this in the history of a tab.
const MOST: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Way {
    New,
    History,
    Reload,
}

#[derive(Debug, PartialEq)]
pub enum Decision {
    Go,
    Stop,
    Ask,
}

/// A navigation that is about to leave.
pub struct Departure<'a> {
    pub id: u64,
    pub address: &'a str,
    pub way: Way,
    /// The engine shows that a form leaves.
    pub shows_form: bool,
    /// The engine tells nothing at all of what leaves.
    pub is_silent: bool,
    pub by_user: bool,
}

/// Whether loading a page again sends a form again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sends {
    Nothing,
    /// The site has received the form, then led to this page. The engine still shows the form there,
    /// even when it has dropped it.
    Perhaps,
    Form,
}

struct Coming {
    id: u64,
    page: Page,
    /// The history only looks for the answer among what the engine has kept.
    is_looked_for: bool,
}

#[derive(Clone, PartialEq)]
struct Page {
    address: String,
    sends: Sends,
}

/// What one tab knows of the forms it has sent.
#[derive(Default)]
pub struct Answers {
    /// The last page that followed a form on screen. It may still be there.
    shown: Option<Page>,
    /// All of them, for the history.
    past: Vec<Page>,
    /// What may still become the page. A file, an empty answer or a stop never does.
    coming: Vec<Coming>,
    /// The visit of the history that has not found the answer to a form.
    lost: Option<u64>,
    /// The address whose form can leave again, once: the user has just said so.
    agreed: Option<String>,
    /// The same, when the user has said no.
    refused: Option<String>,
    is_asking: bool,
}

impl Answers {
    pub fn leaves(&mut self, departure: &Departure) -> Decision {
        let address = page(departure.address);
        let is_agreed = self.agreed.take().as_deref() == Some(address);
        self.lost = None;
        let sends = if departure.shows_form || is_agreed {
            Sends::Form
        } else {
            match departure.way {
                Way::New => Sends::Nothing,
                Way::History => find(&self.past, address),
                Way::Reload => self.shown(address),
            }
        };
        let has_form = sends == Sends::Form || sends == Sends::Perhaps && departure.is_silent;
        if departure.way != Way::Reload {
            self.refused = None;
        } else if has_form && !is_agreed {
            // A page that loads itself again without end would change the question before any answer.
            let is_repeated = !departure.by_user && self.refused.as_deref() == Some(address);
            if self.is_asking || is_repeated {
                return Decision::Stop;
            }
            self.is_asking = true;
            return Decision::Ask;
        }
        self.comes(Coming {
            id: departure.id,
            page: Page {
                address: address.to_owned(),
                sends,
            },
            is_looked_for: departure.shows_form && departure.way == Way::History,
        });
        Decision::Go
    }

    /// The site has already received what was sent, and leads elsewhere. Returns what a reload would send there.
    pub fn redirected(&mut self, id: u64, address: &str) -> Sends {
        let Some(coming) = self.coming.iter_mut().find(|coming| coming.id == id) else {
            return Sends::Nothing;
        };
        coming.page.address = page(address).to_owned();
        coming.page.sends = coming.page.sends.min(Sends::Perhaps);
        coming.page.sends
    }

    fn comes(&mut self, coming: Coming) {
        self.coming.retain(|other| other.id != coming.id);
        self.coming.push(coming);
        keep_last(&mut self.coming);
    }

    /// The request of a page leaves, and the engine shows that it sends something.
    pub fn sends(&mut self, address: &str) {
        for Coming { page: coming, .. } in &mut self.coming {
            if coming.address == page(address) {
                coming.sends = Sends::Form;
            }
        }
    }

    /// This navigation becomes the page. The engine sends the form again to replace its own error, too.
    pub fn arrives(&mut self, id: u64, is_error: bool) {
        let Some(coming) = self.take(id) else {
            return;
        };
        if is_error && coming.is_looked_for {
            self.lost = Some(id);
        }
        self.shown = None;
        self.shows(coming.page);
    }

    /// Returns whether only a second sending would show the answer to the form.
    pub fn ends(&mut self, id: u64, is_success: bool) -> bool {
        // A page kept whole in memory could come back without a word of its content.
        if let Some(coming) = self.take(id).filter(|_| is_success) {
            self.shows(coming.page);
        }
        self.lost.take_if(|lost| *lost == id).is_some()
    }

    fn take(&mut self, id: u64) -> Option<Coming> {
        let index = self.coming.iter().position(|coming| coming.id == id)?;
        Some(self.coming.remove(index))
    }

    fn shows(&mut self, page: Page) {
        if page.sends != Sends::Nothing {
            self.past.retain(|past| *past != page);
            self.past.push(page.clone());
            keep_last(&mut self.past);
            self.shown = Some(page);
        }
    }

    /// What a reload of this page sends, when it is on screen.
    pub fn shown(&self, address: &str) -> Sends {
        find(&self.shown, page(address))
    }

    /// The question is there without a departure.
    pub fn asks(&mut self) {
        self.is_asking = true;
    }

    /// The question is over, whatever ended it.
    pub fn answered(&mut self, address: &str, is_yes: bool) {
        self.is_asking = false;
        self.refused = (!is_yes).then(|| page(address).to_owned());
    }

    pub fn agrees(&mut self, address: &str) {
        self.agreed = Some(page(address).to_owned());
    }

    /// The user stays on the page, and the form does not leave later.
    pub fn forget(&mut self) {
        self.agreed = None;
    }
}

/// A link to a part of the page changes its address, and a reload still sends the form.
fn page(address: &str) -> &str {
    address.split_once('#').map_or(address, |(page, _)| page)
}

fn find<'a>(pages: impl IntoIterator<Item = &'a Page>, address: &str) -> Sends {
    let pages = pages.into_iter().filter(|page| page.address == address);
    pages.map(|page| page.sends).max().unwrap_or(Sends::Nothing)
}

fn keep_last<T>(list: &mut Vec<T>) {
    list.drain(..list.len().saturating_sub(MOST));
}

#[cfg(test)]
mod tests;
