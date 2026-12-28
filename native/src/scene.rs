//! What is on the screen: marks to draw, and parts to use.

use std::{
    fmt,
    hash::{DefaultHasher, Hash, Hasher},
    rc::Rc,
};

use crate::{
    art::{Icon, Symbol},
    bookmark::Entry,
    canvas::{Canvas, Clip, Shown},
    column::Column,
    downloads::Action,
    fonts::{Fonts, ramp::PLAIN},
    geometry::Rect,
    group_list::InList,
    mullvad::Step,
    pictures::Picture,
    site::Choice,
    smooth::{Round, Shadow},
    theme::{Color, faded},
};

#[derive(Debug, Clone, PartialEq)]
pub enum Paint {
    Fill(Color),
    /// The field of the system is behind, and nothing hides it.
    Hole,
    Icon {
        icon: &'static Icon,
        color: Color,
        /// Pixels of one cell.
        cell: i32,
    },
    Picture {
        picture: Rc<Picture>,
        /// Pixels of the screen for each one of the picture.
        cell: i32,
        strength: f64,
        /// What cuts it.
        frame: Option<Round>,
        is_pale: bool,
    },
    Text(Text),
    Round(Round, Color),
    /// The edge of a box, with its width in pixels.
    Ring(Round, i32, Color),
    Shadow(Shadow, Color),
    /// An icon of the simple style, as large as the mark.
    Symbol(&'static Symbol, Color),
}

/// One line of letters.
#[derive(Debug, Clone, PartialEq)]
pub struct Text {
    pub text: Rc<str>,
    pub color: Color,
    pub weight: u16,
    /// In pixels, like the place of the first letter.
    pub size: f64,
    pub x: f64,
    pub base: i32,
    pub clip: Clip,
}

/// Something drawn. `area` holds all of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Mark {
    pub area: Rect,
    pub clip: Clip,
    pub paint: Paint,
}

impl Mark {
    fn seen(&self) -> Rect {
        self.area.common(self.clip.area)
    }

    fn draw(&self, canvas: &mut Canvas<'_>, fonts: &Fonts) {
        if self.seen().common(canvas.area()).is_empty() {
            return;
        }
        match &self.paint {
            Paint::Fill(color) => canvas.fill(self.area, *color, self.clip),
            Paint::Hole => canvas.erase(self.area),
            Paint::Icon { icon, color, cell } => {
                for (rows, color) in [(&icon.soft, faded(*color, 0.38)), (&icon.full, *color)] {
                    for (y, &row) in (0..).zip(rows) {
                        for (from, to) in runs(row) {
                            let left = self.area.left + from * cell;
                            let top = self.area.top + y * cell;
                            let right = self.area.left + to * cell;
                            canvas.fill(Rect::new(left, top, right, top + cell), color, self.clip);
                        }
                    }
                }
            }
            Paint::Picture {
                picture,
                cell,
                strength,
                frame,
                is_pale,
            } => {
                let shown = Shown {
                    clip: self.clip,
                    strength: *strength,
                    frame: *frame,
                    is_pale: *is_pale,
                };
                canvas.picture(picture, (self.area.left, self.area.top), *cell, shown);
            }
            Paint::Round(shape, color) => canvas.round(*shape, *color, self.clip),
            Paint::Ring(shape, line, color) => canvas.ring(*shape, *line, *color, self.clip),
            Paint::Shadow(shadow, color) => canvas.shadow(*shadow, *color, self.clip),
            Paint::Symbol(symbol, color) => {
                let glyph = fonts.symbol(symbol, self.area.width());
                let clips = [self.clip, Clip::sharp(self.area)];
                canvas.glyph(
                    &glyph,
                    (self.area.left, self.area.top),
                    *color,
                    clips,
                    &PLAIN,
                );
            }
            Paint::Text(text) => {
                let ramp = fonts.ramp(text.weight, text.color);
                let mut x = text.x;
                for letter in text.text.chars() {
                    let (glyph, origin) = fonts.glyph(letter, text.weight, text.size, x);
                    let clips = [self.clip, text.clip];
                    canvas.glyph(&glyph, (origin, text.base), text.color, clips, &ramp);
                    x += fonts.advance(letter, text.weight) * text.size;
                }
            }
        }
    }
}

/// The groups of bits that follow each other, as the first one and the one after the last.
fn runs(row: u16) -> impl Iterator<Item = (i32, i32)> {
    let mut rest = u32::from(row);
    let mut start = 0;
    std::iter::from_fn(move || {
        if rest == 0 {
            return None;
        }
        let from = start + rest.trailing_zeros() as i32;
        rest >>= rest.trailing_zeros();
        let to = from + rest.trailing_ones() as i32;
        rest >>= rest.trailing_ones();
        start = to;
        Some((from, to))
    })
}

/// The name of a part, which stays the same while it moves or changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Id {
    /// What the page looked like, until it is drawn again.
    PagePicture,
    /// Moves the window.
    Drag,
    /// Changes the height of the window.
    TopEdge,
    Collapse,
    /// Something of the column that only the simple style has.
    Column(Column),
    Tab(u32),
    CloseTab(u32),
    MuteTab(u32),
    NewTab,
    Back,
    Forward,
    /// Loads the page again, or stops it.
    Reload,
    Site,
    Address,
    /// The field of the page of a new tab.
    Search,
    OpenBookmark(u32),
    BookmarkMenu(u32),
    /// Takes the bookmarks of another browser.
    Moving,
    /// A line of the list under the field, or of the palette.
    Result(usize),
    /// The whole palette, where nothing happens.
    PaletteFrame,
    /// Its field.
    Palette,
    /// The whole menu, where nothing happens.
    MenuFrame,
    MenuLine(usize),
    /// The lines that one of them opened, and where nothing happens around.
    BranchFrame,
    BranchLine(usize),
    /// What the tab under the mouse looks like.
    TabLook,
    /// Of the list of a folded group.
    InList(InList),
    /// The whole list of the downloads, where nothing happens.
    ListFrame,
    ForgetDownloads,
    /// A line of this list, where nothing happens.
    DownloadRow(u32),
    /// Its name, which opens the file.
    Download(u32),
    UseDownload(u32, Action),
    /// A text about this file, by its place.
    FileText(u32, u8),
    /// The whole form of a bookmark, where nothing happens.
    FormFrame,
    /// What it is for.
    FormTitle,
    /// Its fields.
    Entry(Entry),
    /// Shows the folders that exist, or hides them.
    ShowFolders,
    /// Their list, where nothing happens.
    FoldersFrame,
    KnownFolder(usize),
    RemoveBookmark,
    LeaveForm,
    SaveBookmark,
    /// The whole panel of the site, where nothing happens.
    SiteFrame,
    SiteName,
    SiteConnection,
    /// Something that the user chooses for this site.
    Choice(Choice),
    /// Shows the addresses that were blocked, or hides them.
    ShowHosts,
    Hosts,
    Host(usize),
    /// What the site may do.
    Permission(usize),
    ForgetPermission(usize),
    /// The whole panel of the saved passwords, where nothing happens.
    AccountsFrame,
    AccountsTitle,
    /// Fills the page with this one.
    Account(u32),
    /// The whole panel of the Mullvad mode, where nothing happens.
    MullvadFrame,
    /// What it says of the proxy.
    MullvadText,
    MullvadStep(Step),
    /// The whole question, where nothing happens.
    QuestionFrame,
    /// What it says.
    Question,
    /// The field where the user writes the answer, or a name for a site.
    Written,
    Password,
    Remember,
    /// Gives what a page asks for.
    Accept,
    /// Answers yes, which gives nothing that the page does not already have.
    Agree,
    Refuse,
    /// The text of a notice.
    Notice,
    /// The text of the notice of the full screen.
    Fullscreen,
    /// The text of the bar of a bubble.
    Bubble,
    CutWire,
    /// The field of the search in the page.
    Find,
    FindResult,
    FindPrevious,
    FindNext,
    FindCase,
    CloseFind,
    CloseToast,
    AllowSealed,
    CloseSealed,
    OpenBlocked,
    CloseBlocked,
    ZoomOut,
    ZoomReset,
    ZoomIn,
    Zoom,
    Blocked,
    Logins,
    Bookmark,
    Veil,
    Mullvad,
    Downloads,
    Menu,
    Minimize,
    Maximize,
    Close,
}

impl Id {
    /// A number for the screen readers, which stays the same while the program runs. The first ones are for them.
    pub fn number(self) -> u64 {
        let mut hasher = DefaultHasher::new();
        self.hash(&mut hasher);
        hasher.finish().max(16)
    }

    /// Whether it is in the form of a bookmark, and does something.
    pub const fn is_of_form(self) -> bool {
        matches!(
            self,
            Self::Entry(_)
                | Self::ShowFolders
                | Self::KnownFolder(_)
                | Self::RemoveBookmark
                | Self::LeaveForm
                | Self::SaveBookmark
        )
    }

    /// Whether it is in the panel of the site, and does something.
    pub const fn is_of_site(self) -> bool {
        matches!(
            self,
            Self::Choice(_) | Self::ShowHosts | Self::Permission(_) | Self::ForgetPermission(_)
        )
    }

    /// Whether this button gives something to a page. See `guard`.
    pub const fn gives(self) -> bool {
        matches!(
            self,
            Self::AllowSealed
                | Self::OpenBlocked
                | Self::Accept
                | Self::Account(_)
                | Self::UseDownload(_, Action::Keep)
        )
    }
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// Nothing for the keyboard nor for a screen reader.
    None,
    Button,
    Tab,
    Field,
    /// A line of a list.
    Option,
    /// A line of a menu.
    Item,
    /// It is selected when it is checked.
    Check,
    /// Something that Brume says by itself.
    Status,
}

/// Something that the user can use. Also what a screen reader and the tests see.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub id: Id,
    pub area: Rect,
    pub role: Role,
    /// Read aloud, and shown when the mouse stays on it.
    pub name: String,
    /// What a field holds.
    pub value: String,
    pub is_enabled: bool,
    /// The tab in front, or the line that Enter opens.
    pub is_selected: bool,
    /// The button of a question that Enter uses.
    pub has_keyboard: bool,
}

#[derive(Debug, Default)]
pub struct Scene {
    pub marks: Vec<Mark>,
    pub parts: Vec<Part>,
}

impl Scene {
    pub fn draw(&self, canvas: &mut Canvas<'_>, fonts: &Fonts) {
        for mark in &self.marks {
            mark.draw(canvas, fonts);
        }
    }

    /// The part under the mouse. The last one is above the others.
    pub fn at(&self, x: i32, y: i32) -> Option<&Part> {
        self.parts
            .iter()
            .rev()
            .find(|part| part.area.contains(x, y))
    }

    pub fn part(&self, id: Id) -> Option<&Part> {
        self.parts.iter().find(|part| part.id == id)
    }

    /// The areas to draw again when this scene replaces `former`.
    pub fn changes(&self, former: &Self) -> Vec<Rect> {
        let (new, old) = (&self.marks[..], &former.marks[..]);
        let start = new
            .iter()
            .zip(old)
            .take_while(|(new, old)| new == old)
            .count();
        let (new, old) = (&new[start..], &old[start..]);
        let pairs = new.iter().rev().zip(old.iter().rev());
        let end = pairs.take_while(|(new, old)| new == old).count();
        let (new, old) = (&new[..new.len() - end], &old[..old.len() - end]);
        let gone = old.iter().filter(|mark| !new.contains(mark));
        let come = new.iter().filter(|mark| !old.contains(mark));
        let mut areas: Vec<Rect> = Vec::new();
        for area in gone.chain(come).map(Mark::seen) {
            if area.is_empty() {
                continue;
            }
            // Areas that touch become one.
            let mut whole = area;
            areas.retain(|other| {
                let is_near = !other.common(whole).is_empty();
                if is_near {
                    whole = whole.around(*other);
                }
                !is_near
            });
            areas.push(whole);
        }
        areas
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fill(left: i32, color: Color) -> Mark {
        Mark {
            area: Rect::new(left, 0, left + 10, 10),
            clip: Clip::sharp(Rect::new(0, 0, 100, 100)),
            paint: Paint::Fill(color),
        }
    }

    #[test]
    fn rows_become_runs() {
        assert_eq!(runs(0b1100_1110).collect::<Vec<_>>(), [(1, 4), (6, 8)]);
        assert_eq!(runs(0).count(), 0);
        assert_eq!(runs(u16::MAX).collect::<Vec<_>>(), [(0, 16)]);
    }

    #[test]
    fn only_what_changed_is_drawn_again() {
        let scene = |marks: Vec<Mark>| Scene {
            marks,
            parts: Vec::new(),
        };
        let first = scene(vec![fill(0, 1), fill(20, 2), fill(40, 3)]);
        let same = scene(first.marks.clone());
        assert!(same.changes(&first).is_empty());
        let second = scene(vec![fill(0, 1), fill(20, 9), fill(40, 3)]);
        assert_eq!(second.changes(&first), [Rect::new(20, 0, 30, 10)]);
        let third = scene(vec![fill(0, 1), fill(40, 3)]);
        assert_eq!(third.changes(&first), [Rect::new(20, 0, 30, 10)]);
        let moved = scene(vec![fill(0, 1), fill(25, 2), fill(40, 3)]);
        assert_eq!(moved.changes(&first), [Rect::new(20, 0, 35, 10)]);
    }
}
