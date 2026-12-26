//! The widget behind a surface: tiles next to each other.

use gtk::{gdk, glib, graphene, subclass::prelude::*};

pub enum Tile {
    /// The same colour everywhere, which needs no picture.
    Plain(gdk::RGBA),
    Texture(gdk::MemoryTexture),
}

mod inner {
    use std::cell::RefCell;

    use gtk::{glib, graphene, prelude::*, subclass::prelude::*};

    use super::Tile;

    #[derive(Default)]
    pub struct Board {
        pub tiles: RefCell<Vec<(graphene::Rect, Tile)>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Board {
        const NAME: &'static str = "BrumeBoard";
        type Type = super::Board;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for Board {}

    impl WidgetImpl for Board {
        /// GTK only draws again the tiles that are new.
        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            for (place, tile) in &*self.tiles.borrow() {
                match tile {
                    Tile::Plain(color) => snapshot.append_color(color, place),
                    Tile::Texture(texture) => snapshot.append_texture(texture, place),
                }
            }
        }
    }
}

glib::wrapper! {
    pub struct Board(ObjectSubclass<inner::Board>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Board {
    pub fn new() -> Self {
        glib::Object::new()
    }

    /// Returns how many there are.
    pub fn set_tiles(&self, tiles: Vec<(graphene::Rect, Tile)>) -> usize {
        let count = tiles.len();
        self.imp().tiles.replace(tiles);
        count
    }

    /// `gtk::Widget::queue_draw` must follow.
    pub fn set_tile(&self, index: usize, tile: Tile) {
        self.imp().tiles.borrow_mut()[index].1 = tile;
    }
}
