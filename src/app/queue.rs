//! Everything that happens goes through one queue, read by the main thread. The engine calls back
//! at any time, even in the middle of one of our own calls, so nothing is handled on the spot.

use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    rc::Rc,
    sync::mpsc,
};

use super::{App, tab::TabId};
#[cfg(windows)]
use crate::platform::handover::Handover;
use crate::{
    engine::{Navigation, ViewEvent},
    platform::{wake::Waker, window::WindowEvent},
};

pub enum Event {
    Window(WindowEvent),
    Page(TabId, ViewEvent),
    /// HTTPS-only mode stopped a navigation.
    Stopped(TabId, Navigation, Stop),
    Interface(ViewEvent),
    Blocker(ViewEvent),
    /// The engine process ended.
    EngineExited,
    /// Rest of an operation, run once the engine has answered.
    Then(Box<dyn FnOnce(&mut App)>),
}

#[derive(Debug, PartialEq)]
pub enum Stop {
    /// Open this encrypted address instead.
    Upgrade(url::Url),
    /// The site has no encrypted version.
    Unavailable,
    /// The address belongs to another application.
    Outside,
    /// The list of fake sites names this page.
    Phishing,
}

type Work = Box<dyn FnOnce(&mut App) + Send>;

pub struct Queue {
    events: RefCell<VecDeque<Event>>,
    from_threads: mpsc::Receiver<Work>,
    sender: mpsc::Sender<Work>,
    waker: Cell<Option<Waker>>,
    #[cfg(windows)]
    handover: Handover,
    /// A shortcut that leads to a field waits here: the pages do not get the keyboard any more.
    #[cfg(windows)]
    leads_to_a_field: Cell<bool>,
}

impl Queue {
    pub fn new() -> Rc<Self> {
        let (sender, from_threads) = mpsc::channel();
        Rc::new(Self {
            events: RefCell::default(),
            from_threads,
            sender,
            waker: Cell::new(None),
            #[cfg(windows)]
            handover: Handover::default(),
            #[cfg(windows)]
            leads_to_a_field: Cell::new(false),
        })
    }

    pub fn set_waker(&self, waker: Waker) {
        self.waker.set(Some(waker));
        #[cfg(windows)]
        self.handover.prepare(waker.window());
    }

    /// What is typed from now on is not for the pages. Must be called before the engine has its answer about the shortcut: it
    /// gives the next key at once to whatever has the keyboard.
    #[cfg(windows)]
    pub fn leave_pages(&self, is_in_page: bool) {
        self.leads_to_a_field.set(true);
        if let Some(waker) = self.waker.get().filter(|_| is_in_page) {
            self.handover.take(waker.window());
        }
    }

    #[cfg(windows)]
    pub fn leads_to_a_field(&self) -> bool {
        self.leads_to_a_field.get()
    }

    /// The shortcut is no longer in the queue.
    #[cfg(windows)]
    pub fn reach_field(&self) {
        self.leads_to_a_field.set(false);
    }

    pub fn push(&self, event: Event) {
        self.events.borrow_mut().push_back(event);
        if let Some(waker) = self.waker.get() {
            waker.wake();
        }
    }

    /// Goes before everything that waits.
    pub fn first(&self, work: impl FnOnce(&mut App) + 'static) {
        let event = Event::Then(Box::new(work));
        self.events.borrow_mut().push_front(event);
        if let Some(waker) = self.waker.get() {
            waker.wake();
        }
    }

    pub fn then(&self, work: impl FnOnce(&mut App) + 'static) {
        self.push(Event::Then(Box::new(work)));
    }

    pub fn next(&self) -> Option<Event> {
        let event = self.events.borrow_mut().pop_front();
        event.or_else(|| {
            self.from_threads
                .try_recv()
                .ok()
                .map(|work| Event::Then(work))
        })
    }

    /// Lets a thread hand its result over to the main thread.
    pub fn remote(&self) -> Remote {
        Remote {
            sender: self.sender.clone(),
            waker: self.waker.get(),
        }
    }
}

#[derive(Clone)]
pub struct Remote {
    sender: mpsc::Sender<Work>,
    waker: Option<Waker>,
}

impl Remote {
    pub fn run(&self, work: impl FnOnce(&mut App) + Send + 'static) {
        if self.sender.send(Box::new(work)).is_ok()
            && let Some(waker) = self.waker
        {
            waker.wake();
        }
    }
}
