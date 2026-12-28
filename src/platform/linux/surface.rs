//! A place in the window whose pixels come from Brume. GTK keeps them as tiles, and draws them again when it wants.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use brume_native::{MenuKey, Rect};
use gtk::{gdk, glib, graphene, prelude::*};

use super::{
    board::{Board, Tile},
    host::ViewHost,
};
use crate::platform::surface::{Button, Client, Gesture, Pointer, lateness};

const LEFT: u32 = 1;
const MIDDLE: u32 = 2;
const RIGHT: u32 = 3;

/// Side of a tile, in pixels of GTK. A part that changes only costs the tiles that it touches.
const TILE: i32 = 128;

struct Screen {
    client: Rc<dyn Client>,
    board: Board,
    /// In pixels of the screen, which can be several for one pixel of GTK.
    size: Cell<(i32, i32)>,
    is_waiting: Cell<bool>,
    alarm: RefCell<Option<glib::SourceId>>,
    /// The tiles to draw again. Empty means none.
    lost: RefCell<Vec<bool>>,
}

pub struct Surface {
    screen: Rc<Screen>,
    host: ViewHost,
}

impl Surface {
    /// `host` is the place of the surface in the window.
    pub fn new(host: ViewHost, client: Rc<dyn Client>) -> Self {
        let board = Board::new();
        board.set_focusable(true);
        host.hold(&board);
        let screen = Rc::new(Screen {
            client,
            board,
            size: Cell::default(),
            is_waiting: Cell::default(),
            alarm: RefCell::default(),
            lost: RefCell::default(),
        });
        listen(&screen);
        Self { screen, host }
    }

    /// Pixels of the screen for one pixel of GTK.
    fn scale(&self) -> i32 {
        self.screen.board.scale_factor()
    }

    /// What receives the keys.
    pub fn widget(&self) -> &gtk::Widget {
        self.screen.board.upcast_ref()
    }

    pub fn focus(&self) {
        self.screen.board.grab_focus();
    }

    /// Calls `Client::rang` once, after this time. Replaces the former alarm.
    pub fn set_alarm(&self, milliseconds: Option<u32>) {
        let alarm = milliseconds.map(|time| {
            let screen = Rc::downgrade(&self.screen);
            glib::timeout_add_local_once(Duration::from_millis(time.into()), move || {
                if let Some(screen) = screen.upgrade() {
                    screen.alarm.take();
                    screen.client.rang();
                }
            })
        });
        if let Some(old) = self.screen.alarm.replace(alarm) {
            old.remove();
        }
    }

    /// `area` is in pixels of the screen.
    pub fn set_bounds(&self, area: Rect) {
        let scale = self.scale();
        let size = (area.width(), area.height());
        self.host.set_bounds(
            area.left / scale,
            area.top / scale,
            size.0 / scale,
            size.1 / scale,
        );
        if self.screen.size.replace(size) != size {
            self.screen.arrange();
            self.invalidate(Rect::new(0, 0, size.0, size.1));
        }
    }

    pub fn set_visible(&self, visible: bool) {
        self.host.set_visible(visible);
    }

    pub fn raise(&self) {
        self.host.raise();
    }

    /// Whether the mouse stops here, or goes to what is under it.
    pub fn set_reachable(&self, is_reachable: bool) {
        self.host.set_enabled(is_reachable);
    }

    /// What can be used here may have changed. GTK does not know it yet: a screen reader only finds the fields.
    #[expect(clippy::unused_self, reason = "the same call as on Windows")]
    pub const fn describe(&self) {}

    /// Asks for a part to be drawn again, once the current events are handled.
    pub fn invalidate(&self, area: Rect) {
        let mut is_lost = false;
        {
            let mut lost = self.screen.lost.borrow_mut();
            for (index, tile) in self.screen.places().enumerate() {
                if !tile.common(area).is_empty() {
                    lost[index] = true;
                    is_lost = true;
                }
            }
        }
        if !is_lost || self.screen.is_waiting.replace(true) {
            return;
        }
        let screen = self.screen.clone();
        // Before GTK draws, so that it is in the next picture of the window.
        glib::idle_add_local_full(glib::Priority::HIGH, move || {
            screen.is_waiting.set(false);
            screen.draw();
            glib::ControlFlow::Break
        });
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        self.set_alarm(None);
    }
}

impl Screen {
    /// The places of the tiles, in pixels of the screen. The last ones are cut at the edge.
    fn places(&self) -> impl Iterator<Item = Rect> + use<> {
        let (width, height) = self.size.get();
        let side = TILE * self.board.scale_factor();
        let all = Rect::new(0, 0, width, height);
        let rows = (0..height.max(0)).step_by(side as usize);
        rows.flat_map(move |top| {
            let columns = (0..width.max(0)).step_by(side as usize);
            columns.map(move |left| Rect::new(left, top, left + side, top + side).common(all))
        })
    }

    /// The size changed: the tiles have other places. What they showed stays until they are drawn again.
    fn arrange(&self) {
        let scale = self.board.scale_factor() as f32;
        let tiles = self.places().map(|place| {
            let place = graphene::Rect::new(
                place.left as f32 / scale,
                place.top as f32 / scale,
                place.width() as f32 / scale,
                place.height() as f32 / scale,
            );
            (place, Tile::Plain(gdk::RGBA::TRANSPARENT))
        });
        let count = self.board.set_tiles(tiles.collect());
        *self.lost.borrow_mut() = vec![false; count];
    }

    fn draw(&self) {
        let mut pixels = Vec::new();
        let lost: Vec<_> = {
            let mut lost = self.lost.borrow_mut();
            let places = self.places().enumerate();
            places
                .filter(|(index, _)| std::mem::take(&mut lost[*index]))
                .collect()
        };
        for (index, place) in lost {
            pixels.clear();
            pixels.resize((place.width() * place.height()) as usize, 0);
            self.client.draw(place, &mut pixels);
            self.board.set_tile(index, tile(place, &pixels));
        }
        self.board.queue_draw();
    }

    fn at(&self, x: f64, y: f64) -> (i32, i32) {
        let scale = f64::from(self.board.scale_factor());
        ((x * scale) as i32, (y * scale) as i32)
    }
}

/// The screens of Linux count the time of their gestures as this clock does.
fn late(gesture: u32) -> u32 {
    lateness((glib::monotonic_time() / 1000) as u32, gesture)
}

fn gesture_of(event: Option<gdk::Event>) -> Gesture {
    use gdk::EventType::{TouchBegin, TouchEnd, TouchUpdate};
    event.map_or_else(Gesture::default, |event| Gesture {
        lateness: late(event.time()),
        is_finger: matches!(event.event_type(), TouchBegin | TouchEnd | TouchUpdate),
    })
}

/// Hears the mouse. The surface owns the controllers, which only know it weakly.
fn listen(screen: &Rc<Screen>) {
    let send = {
        let screen = Rc::downgrade(screen);
        move |gesture: Option<gdk::Event>, event: &dyn Fn(&Screen) -> Option<Pointer>| {
            if let Some(screen) = screen.upgrade()
                && let Some(event) = event(&screen)
            {
                screen.client.pointer(event, gesture_of(gesture));
            }
        }
    };
    let motion = gtk::EventControllerMotion::new();
    let to = send.clone();
    motion.connect_motion(move |motion, x, y| {
        to(motion.current_event(), &|screen| {
            let (x, y) = screen.at(x, y);
            Some(Pointer::Moved(x, y))
        });
    });
    let to = send.clone();
    motion.connect_leave(move |_| to(None, &|_| Some(Pointer::Left)));
    screen.board.add_controller(motion);

    let click = gtk::GestureClick::builder().button(0).build();
    let to = send.clone();
    click.connect_pressed(move |click, _, x, y| {
        let button = click.current_button();
        to(click.current_event(), &|screen| {
            let (x, y) = screen.at(x, y);
            Some(Pointer::Pressed(button_of(button)?, x, y))
        });
    });
    let to = send.clone();
    click.connect_released(move |click, _, x, y| {
        let button = click.current_button();
        to(click.current_event(), &|screen| {
            let (x, y) = screen.at(x, y);
            Some(Pointer::Released(button_of(button)?, x, y))
        });
    });
    let to = send.clone();
    click.connect_cancel(move |_, _| to(None, &|_| Some(Pointer::Lost)));
    screen.board.add_controller(click);

    let wheel = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::BOTH_AXES);
    wheel.connect_scroll(move |_, x, y| {
        send(None, &|_| {
            Some(Pointer::Wheel(if y == 0.0 { x } else { y }))
        });
        glib::Propagation::Stop
    });
    screen.board.add_controller(wheel);
    listen_to_keyboard(screen);
}

fn listen_to_keyboard(screen: &Rc<Screen>) {
    let keys = gtk::EventControllerKey::new();
    let weak = Rc::downgrade(screen);
    keys.connect_key_pressed(move |keys, key, _, held| {
        let commands = gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK;
        let key = match key {
            gdk::Key::Up | gdk::Key::KP_Up => Some(MenuKey::Up),
            gdk::Key::Down | gdk::Key::KP_Down => Some(MenuKey::Down),
            gdk::Key::Right | gdk::Key::KP_Right => Some(MenuKey::Right),
            gdk::Key::Left | gdk::Key::KP_Left => Some(MenuKey::Left),
            gdk::Key::Home | gdk::Key::KP_Home => Some(MenuKey::First),
            gdk::Key::End | gdk::Key::KP_End => Some(MenuKey::Last),
            gdk::Key::Return | gdk::Key::KP_Enter | gdk::Key::space => Some(MenuKey::Enter),
            gdk::Key::Escape => Some(MenuKey::Close),
            gdk::Key::Tab => Some(MenuKey::Next),
            gdk::Key::ISO_Left_Tab => Some(MenuKey::Previous),
            _ if held.intersects(commands) => None,
            key => key.to_unicode().map(MenuKey::Letter),
        };
        match (weak.upgrade(), key) {
            (Some(screen), Some(key))
                if screen.client.key(key, late(keys.current_event_time())) =>
            {
                glib::Propagation::Stop
            }
            _ => glib::Propagation::Proceed,
        }
    });
    screen.board.add_controller(keys);
    let focus = gtk::EventControllerFocus::new();
    let weak = Rc::downgrade(screen);
    focus.connect_leave(move |_| {
        if let Some(screen) = weak.upgrade() {
            screen.client.lost_keyboard();
        }
    });
    screen.board.add_controller(focus);
}

fn tile(place: Rect, pixels: &[u32]) -> Tile {
    let first = pixels[0];
    if first >> 24 == 0xff && pixels.iter().all(|&pixel| pixel == first) {
        let part = |shift: u32| (first >> shift & 0xff) as f32 / 255.0;
        return Tile::Plain(gdk::RGBA::new(part(16), part(8), part(0), 1.0));
    }
    let bytes: Vec<u8> = pixels
        .iter()
        .flat_map(|pixel| pixel.to_ne_bytes())
        .collect();
    let format = if cfg!(target_endian = "little") {
        gdk::MemoryFormat::B8g8r8a8Premultiplied
    } else {
        gdk::MemoryFormat::A8r8g8b8Premultiplied
    };
    let row = place.width() as usize * 4;
    let bytes = glib::Bytes::from_owned(bytes);
    let texture = gdk::MemoryTexture::new(place.width(), place.height(), format, &bytes, row);
    Tile::Texture(texture)
}

fn button_of(number: u32) -> Option<Button> {
    match number {
        LEFT => Some(Button::Left),
        MIDDLE => Some(Button::Middle),
        RIGHT => Some(Button::Right),
        _ => None,
    }
}
