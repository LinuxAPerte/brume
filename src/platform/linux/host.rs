//! The place of one view in the window.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gtk::{gdk, prelude::*};

struct Place {
    slot: gtk::Box,
    area: Rc<Cell<gdk::Rectangle>>,
}

/// The views of the window, one above the other. Each one has a place that the browser chooses.
#[derive(Clone)]
pub(super) struct Layers {
    overlay: gtk::Overlay,
    places: Rc<RefCell<Vec<Place>>>,
}

impl Layers {
    pub fn new(back: &impl IsA<gtk::Widget>) -> Self {
        let overlay = gtk::Overlay::new();
        overlay.set_child(Some(back));
        let places = Rc::new(RefCell::new(Vec::<Place>::new()));
        let known = places.clone();
        overlay.connect_get_child_position(move |_, child| {
            let places = known.borrow();
            let place = places.iter().find(|place| place.slot == *child)?;
            Some(place.area.get())
        });
        Self { overlay, places }
    }

    pub fn widget(&self) -> &gtk::Overlay {
        &self.overlay
    }

    pub fn add(&self) -> ViewHost {
        let slot = gtk::Box::new(gtk::Orientation::Vertical, 0);
        slot.set_visible(false);
        // A view must never force the size of the window.
        slot.set_overflow(gtk::Overflow::Hidden);
        let area = Rc::new(Cell::new(gdk::Rectangle::new(0, 0, 1, 1)));
        self.places.borrow_mut().push(Place {
            slot: slot.clone(),
            area: area.clone(),
        });
        self.overlay.add_overlay(&slot);
        ViewHost {
            slot,
            area,
            layers: self.clone(),
        }
    }
}

/// Holds one view. Dropping it takes the view out of the window.
pub struct ViewHost {
    slot: gtk::Box,
    area: Rc<Cell<gdk::Rectangle>>,
    layers: Layers,
}

impl ViewHost {
    pub fn hold(&self, view: &impl IsA<gtk::Widget>) {
        self.release();
        view.set_hexpand(true);
        view.set_vexpand(true);
        self.slot.append(view);
    }

    pub fn release(&self) {
        while let Some(old) = self.slot.first_child() {
            self.slot.remove(&old);
        }
    }

    pub fn set_bounds(&self, x: i32, y: i32, width: i32, height: i32) {
        let area = gdk::Rectangle::new(x, y, width.max(1), height.max(1));
        if self.area.replace(area) != area {
            self.layers.overlay.queue_allocate();
        }
    }

    pub fn set_visible(&self, visible: bool) {
        self.slot.set_visible(visible);
    }

    /// An unreachable view leaves the mouse to the ones below it.
    pub fn set_enabled(&self, enabled: bool) {
        self.slot.set_can_target(enabled);
    }

    pub fn raise(&self) {
        if self.layers.overlay.last_child().as_ref() != Some(self.slot.upcast_ref()) {
            self.slot
                .insert_before(&self.layers.overlay, None::<&gtk::Widget>);
        }
    }

    pub fn window(&self) -> Option<gtk::Window> {
        self.slot.root().and_downcast()
    }
}

impl Drop for ViewHost {
    fn drop(&mut self) {
        self.layers.overlay.remove_overlay(&self.slot);
        self.layers
            .places
            .borrow_mut()
            .retain(|place| place.slot != self.slot);
    }
}
