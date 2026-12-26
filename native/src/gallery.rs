//! The pictures in use: the drawings of Brume, read once, and the icons of the sites.

use std::{
    cell::{OnceCell, RefCell},
    collections::{BTreeSet, HashMap, HashSet},
    rc::Rc,
};

use crate::pictures::{self, Picture};

/// A drawing of `ui/art`, frame after frame.
pub struct Animation {
    frames: Vec<Rc<Picture>>,
    delays: Vec<u32>,
    /// When nothing moves. A stroke that is being drawn starts almost empty: its first frame would say nothing.
    pub still: Rc<Picture>,
}

impl Animation {
    /// The picture at this moment, and the milliseconds before the next one.
    pub fn at(&self, milliseconds: u64) -> (&Rc<Picture>, u32) {
        let whole: u64 = self.delays.iter().map(|&delay| u64::from(delay)).sum();
        let mut rest = milliseconds % whole.max(1);
        for (frame, &delay) in self.frames.iter().zip(&self.delays) {
            if rest < u64::from(delay) {
                return (frame, (u64::from(delay) - rest) as u32);
            }
            rest -= u64::from(delay);
        }
        (&self.frames[0], u32::MAX)
    }
}

struct SiteIcon {
    /// As the site gave it.
    whole: Picture,
    /// At the size of the screen.
    fitted: RefCell<Option<Rc<Picture>>>,
}

#[derive(Default)]
pub struct Gallery {
    strokes: RefCell<HashMap<&'static str, Rc<Animation>>>,
    /// By day and by night.
    hills: RefCell<[Option<Rc<Picture>>; 2]>,
    /// The one of Brume.
    logo: OnceCell<Option<SiteIcon>>,
    /// By tab, with their version.
    icons: HashMap<u32, (u32, SiteIcon)>,
    /// Those of the bookmarks, by the name of their file. Nothing for a file that cannot be read.
    kept: HashMap<String, Option<SiteIcon>>,
    /// What the page on the screen looked like.
    pub page: PageSlot,
    /// What the tab chosen in the palette looks like.
    pub look: PageSlot,
    /// The ones that were drawn without being known.
    wanted: RefCell<BTreeSet<String>>,
}

/// The picture of a page, with its tab and its version. Nothing for a file that cannot be read.
#[derive(Default)]
pub struct PageSlot(Option<((u32, u32), Option<PagePicture>)>);

struct PagePicture {
    whole: Picture,
    /// At the size of the page.
    fitted: RefCell<Option<Rc<Picture>>>,
}

impl SiteIcon {
    fn read(file: &[u8]) -> Option<Self> {
        Some(Self {
            whole: pictures::read_first(file)?,
            fitted: RefCell::new(None),
        })
    }

    /// In a square of `size` pixels.
    fn fitted(&self, size: i32) -> Option<Rc<Picture>> {
        let mut fitted = self.fitted.borrow_mut();
        if fitted.as_ref().is_none_or(|picture| picture.width != size) {
            *fitted = Some(Rc::new(self.whole.fitted(size)));
        }
        fitted.clone()
    }
}

macro_rules! drawing {
    ($name:literal, $end:literal) => {
        include_bytes!(concat!("../../ui/art/", $name, $end)) as &[u8]
    };
}

/// Each drawing, and the same one when nothing moves.
macro_rules! drawings {
    ($($name:literal),+ $(,)?) => {
        &[$(($name, drawing!($name, ".png"), drawing!($name, "-still.png"))),+]
    };
}

const STROKES: &[(&str, &[u8], &[u8])] = drawings![
    "trait-asleep",
    "trait-danger",
    "trait-downloading",
    "trait-error",
    "trait-idle",
    "trait-loading",
    "trait-nothing",
    "trait-plateau",
    "trait-searching",
    "trait-signet",
    "trait-waiting",
];
const LOGO: &[u8] = drawing!("logo", ".png");
const DAY: &[u8] = drawing!("coast-day", ".png");
const NIGHT: &[u8] = drawing!("coast-night", ".png");

impl Gallery {
    /// A stroke of `ui/art`.
    pub fn stroke(&self, name: &str) -> Rc<Animation> {
        let known = STROKES.iter().find(|(known, ..)| *known == name);
        let &(name, moving, still) = known.unwrap_or(&STROKES[0]);
        let mut strokes = self.strokes.borrow_mut();
        let read = || {
            let drawing = pictures::read(moving).expect("a drawing of Brume");
            Rc::new(Animation {
                frames: drawing.frames.into_iter().map(Rc::new).collect(),
                delays: drawing.delays,
                still: Rc::new(pictures::read_first(still).expect("a drawing of Brume")),
            })
        };
        strokes.entry(name).or_insert_with(read).clone()
    }

    /// The hills at the bottom of a page.
    pub fn hills(&self, is_dark: bool) -> Rc<Picture> {
        let mut hills = self.hills.borrow_mut();
        let read = || {
            let file = if is_dark { NIGHT } else { DAY };
            Rc::new(pictures::read_first(file).expect("a drawing of Brume"))
        };
        hills[usize::from(is_dark)].get_or_insert_with(read).clone()
    }

    /// The sign of Brume, in a square of `size` pixels.
    pub fn logo(&self, size: i32) -> Option<Rc<Picture>> {
        let logo = self.logo.get_or_init(|| SiteIcon::read(LOGO));
        logo.as_ref()?.fitted(size)
    }

    /// Keeps the icon of a tab. A file that cannot be read leaves the tab with the letter of its site.
    pub fn set_icon(&mut self, tab: u32, version: u32, file: &[u8]) {
        if let Some(icon) = SiteIcon::read(file) {
            self.icons.insert(tab, (version, icon));
        } else {
            self.icons.remove(&tab);
        }
    }

    /// Whether this version of the icon of a tab was given.
    pub fn has_icon(&self, tab: u32, version: u32) -> bool {
        let icon = self.icons.get(&tab);
        icon.is_some_and(|&(known, _)| known == version)
    }

    /// The icon of a tab, in a square of `size` pixels.
    pub fn icon(&self, tab: u32, version: u32, size: i32) -> Option<Rc<Picture>> {
        let icon = self.icons.get(&tab);
        let (_, icon) = icon.filter(|&&(known, _)| known == version)?;
        icon.fitted(size)
    }

    /// Forgets the icons of the tabs that were closed.
    pub fn keep(&mut self, tabs: impl Iterator<Item = u32>) {
        let open: HashSet<u32> = tabs.collect();
        self.icons.retain(|tab, _| open.contains(tab));
    }

    /// The icon of a bookmark, in a square of `size` pixels. One that is not known yet is asked for.
    pub fn kept_icon(&self, name: &str, size: i32) -> Option<Rc<Picture>> {
        match self.kept.get(name) {
            Some(icon) => icon.as_ref()?.fitted(size),
            None => {
                self.wanted.borrow_mut().insert(name.to_owned());
                None
            }
        }
    }

    pub fn set_kept_icon(&mut self, name: String, file: Option<&[u8]>) {
        self.kept.insert(name, file.and_then(SiteIcon::read));
    }

    pub fn take_wanted(&self) -> BTreeSet<String> {
        self.wanted.take()
    }

    /// Forgets the icons of the bookmarks that were removed. A file that could not be read is tried again.
    pub fn keep_bookmarks<'a>(&mut self, names: impl Iterator<Item = &'a str>) {
        let names: HashSet<&str> = names.collect();
        self.kept
            .retain(|name, icon| icon.is_some() && names.contains(name.as_str()));
    }
}

impl PageSlot {
    /// Whether the picture of this page was given.
    pub fn has(&self, wanted: (u32, u32)) -> bool {
        self.0.as_ref().is_some_and(|&(known, _)| known == wanted)
    }

    /// The picture of a page, which covers an area.
    pub fn covering(&self, wanted: (u32, u32), (width, height): (i32, i32)) -> Option<Rc<Picture>> {
        let (_, page) = self.0.as_ref().filter(|&&(known, _)| known == wanted)?;
        let page = page.as_ref()?;
        let mut fitted = page.fitted.borrow_mut();
        let is_fitted = |picture: &Rc<Picture>| (picture.width, picture.height) == (width, height);
        if !fitted.as_ref().is_some_and(is_fitted) {
            *fitted = Some(Rc::new(page.whole.covering(width, height)));
        }
        fitted.clone()
    }

    pub fn set(&mut self, wanted: (u32, u32), file: &[u8]) {
        let picture = pictures::read_page(file).map(|whole| PagePicture {
            whole,
            fitted: RefCell::new(None),
        });
        self.0 = Some((wanted, picture));
    }

    pub fn forget(&mut self) {
        self.0 = None;
    }
}
