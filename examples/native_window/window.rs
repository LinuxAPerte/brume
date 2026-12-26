//! The window of the example.

use std::{
    cell::{Cell, OnceCell, RefCell},
    rc::Rc,
    time::Instant,
};

use brume_native::{Canvas, FieldKey, Interface, MenuKey, Part, Rect, Theme};
use serde_json::{Value, json};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::*,
    },
    core::w,
};

use crate::platform::{
    field::{TextField, Writer},
    surface::{Button, Client, Gesture, Pointer, Surface},
};

const STATE: &str = include_str!("../../native/tests/states/pages.json");

/// The page that comes in a new tab.
const ARRIVAL: usize = 1;

struct Demo {
    interface: RefCell<Interface>,
    state: RefCell<Value>,
    started: Instant,
    bars: OnceCell<Surface>,
    /// What is above the page, and where it is.
    panel: OnceCell<Surface>,
    place: Cell<Option<Rect>>,
    field: OnceCell<TextField>,
    has_menu: Cell<bool>,
    has_field: Cell<bool>,
}

thread_local! {
    static DEMO: RefCell<Option<Rc<Demo>>> = const { RefCell::new(None) };
}

/// The bars, or what is above the page.
struct Listener {
    demo: Rc<Demo>,
    is_panel: bool,
}

impl Client for Listener {
    fn rang(&self) {
        self.demo.settle();
    }

    fn draw(&self, area: Rect, pixels: &mut [u32]) {
        let mut interface = self.demo.interface.borrow_mut();
        if self.is_panel {
            let corner = self.demo.place.get().unwrap_or_default();
            interface.draw_panel(&mut Canvas::new(pixels, moved(area, corner, 1)));
        } else {
            interface.draw(&mut Canvas::new(pixels, area));
        }
        interface.set_time(self.demo.elapsed());
        interface.drawn(self.is_panel);
    }

    fn key(&self, key: MenuKey, lateness: u32) -> bool {
        let mut interface = self.demo.interface.borrow_mut();
        interface.set_time(self.demo.elapsed());
        interface.set_gesture(lateness, false);
        let is_used = interface.key(key);
        drop(interface);
        if is_used {
            println!("{key:?}");
            self.demo.settle();
        }
        is_used
    }

    fn lost_keyboard(&self) {
        let has_menu = self.demo.interface.borrow().has_menu();
        if has_menu {
            println!("the menu lost the keyboard");
            self.demo.interface.borrow_mut().close_menu();
            self.demo.settle();
        }
    }

    fn parts(&self) -> Vec<Part> {
        let corner = self.demo.place.get().filter(|_| self.is_panel);
        let corner = corner.unwrap_or_default();
        let mut parts = self.demo.interface.borrow().parts_of(self.is_panel);
        for part in &mut parts {
            part.area = moved(part.area, corner, -1);
        }
        parts
    }

    fn used(&self, number: u64) {
        println!("used {number}");
        let mut interface = self.demo.interface.borrow_mut();
        let area = interface.parts().find(|part| part.id.number() == number);
        if let Some(area) = area.map(|part| part.area) {
            let (x, y) = (area.left + area.width() / 2, area.top + area.height() / 2);
            interface.mouse_moved(x, y);
            interface.mouse_pressed(x, y);
            interface.mouse_released(x, y);
        }
        drop(interface);
        self.demo.settle();
    }

    fn pointer(&self, event: Pointer, gesture: Gesture) {
        let corner = self.demo.place.get().filter(|_| self.is_panel);
        let (left, top) = corner.map_or((0, 0), |corner| (corner.left, corner.top));
        let mut interface = self.demo.interface.borrow_mut();
        interface.set_time(self.demo.elapsed());
        interface.set_gesture(gesture.lateness, gesture.is_finger);
        match event {
            Pointer::Moved(x, y) => interface.mouse_moved(x + left, y + top),
            Pointer::Left => interface.mouse_left(),
            Pointer::Pressed(Button::Left, x, y) => interface.mouse_pressed(x + left, y + top),
            Pointer::Released(Button::Right, x, y) => interface.right_clicked(x + left, y + top),
            Pointer::Released(Button::Left, x, y) => interface.mouse_released(x + left, y + top),
            _ => {}
        }
        drop(interface);
        self.demo.settle();
    }
}

impl Writer for Demo {
    fn wrote(&self, text: &str) {
        println!("wrote {text}");
        self.interface.borrow_mut().typed(text);
        self.settle();
    }

    fn key(&self, key: FieldKey, text: &str) -> bool {
        println!("{key:?} with {text}");
        let is_used = self.interface.borrow_mut().field_key(key, text);
        self.settle();
        is_used
    }

    fn left(&self) {
        println!("left");
        self.interface.borrow_mut().stop_typing();
        self.settle();
    }
}

fn moved(area: Rect, by: Rect, way: i32) -> Rect {
    let (x, y) = (by.left * way, by.top * way);
    Rect::new(area.left + x, area.top + y, area.right + x, area.bottom + y)
}

impl Demo {
    fn elapsed(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }

    /// Does what is asked, then shows what changed.
    fn settle(&self) {
        let mut interface = self.interface.borrow_mut();
        let mut is_for_page = false;
        for request in interface.take_requests() {
            println!("{request}");
            is_for_page |= request["cmd"] == "focus-page";
            self.obey(&mut interface, &request);
        }
        interface.set_time(self.elapsed());
        interface.arrange();
        let (changes, over) = (interface.take_changes(), interface.take_panel_changes());
        let (place, field, next) = (
            interface.panel_area(),
            interface.field(),
            interface.next_move(),
        );
        let has_menu = interface.has_menu() || interface.has_question();
        let is_panel_used = interface.is_panel_used();
        drop(interface);
        let is_new = !self.has_menu.replace(has_menu);
        let was_writing = self.has_field.replace(field.is_some());
        if let Some(bars) = self.bars.get() {
            changes.into_iter().for_each(|area| bars.invalidate(area));
            bars.set_alarm(next);
            bars.describe();
            if has_menu && field.is_none() && (is_new || was_writing) {
                bars.focus();
            }
        }
        let former = self.place.replace(place);
        if let Some(panel) = self.panel.get() {
            if let Some(place) = place {
                panel.set_reachable(is_panel_used);
                panel.set_bounds(place);
                let lost = over.into_iter().map(|area| moved(area, place, -1));
                lost.for_each(|area| panel.invalidate(area));
                if former.is_none() {
                    panel.set_visible(true);
                    panel.raise();
                }
                panel.describe();
            } else {
                panel.set_visible(false);
            }
        }
        if let Some(shown) = self.field.get() {
            shown.show(field.as_ref());
        }
        // As in Brume while the engine has no view for the page yet.
        if let Some(bars) = self.bars.get().filter(|_| is_for_page) {
            bars.focus();
        }
    }

    /// Does what the browser would do with the tabs.
    fn obey(&self, interface: &mut Interface, request: &Value) {
        let mut state = self.state.borrow_mut();
        let tabs = &mut state["tabs"];
        match request["cmd"].as_str() {
            Some("select-tab") => tabs["active"] = request["id"].clone(),
            Some(
                "answer-permission" | "dismiss-permission" | "answer-dialog" | "answer-sign-in",
            ) => {
                let _ = interface.receive("question", Value::Null);
            }
            Some("close-tab") => {
                if let Some(list) = tabs["list"].as_array_mut() {
                    list.retain(|tab| tab["id"] != request["id"]);
                }
            }
            Some("run") if request["action"] == "focus-address" => interface.start_typing(),
            Some("arrival") => {
                let active = tabs["active"].clone();
                let mut list = tabs["list"].as_array_mut().into_iter().flatten();
                if let Some(tab) = list.find(|tab| tab["id"] == active) {
                    tab["kind"] = json!("page");
                }
            }
            Some("run") if request["action"] == "new-tab" => {
                let list = tabs["list"].as_array_mut().expect("a list of tabs");
                let id = list.len() + 100;
                list.push(json!({ "id": id, "kind": "new-tab" }));
                tabs["active"] = json!(id);
            }
            Some("window") if request["action"] == "close" => {
                // SAFETY: plain call.
                unsafe { PostQuitMessage(0) };
            }
            _ => {}
        }
        let active = tabs["active"].clone();
        let mut list = tabs["list"].as_array().into_iter().flatten();
        let kind = list
            .find(|tab| tab["id"] == active)
            .map(|tab| tab["kind"].clone());
        let _ = interface.receive("tabs", tabs.clone());
        let mut page = state["page"].clone();
        page["kind"] = kind.unwrap_or_default();
        let _ = interface.receive("page", page);
    }
}

extern "system" fn procedure(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if message == WM_SIZE
        && let Some(demo) = DEMO.with_borrow(Clone::clone)
    {
        let size = (i32::from(l.0 as u16), i32::from((l.0 >> 16) as u16));
        demo.interface.borrow_mut().resize(size, SCALE.get());
        if let Some(bars) = demo.bars.get() {
            bars.set_bounds(Rect::new(0, 0, size.0, size.1));
        }
        demo.settle();
    }
    if message == WM_ACTIVATE
        && let Some(demo) = DEMO.with_borrow(Clone::clone)
    {
        let other = HWND(l.0 as *mut _);
        let is_ours = other == hwnd || crate::field_of_windows::is_above_page(other, hwnd);
        let is_in_front = w.0 & 0xffff != 0 || is_ours;
        println!("in front: {is_in_front}");
        let window = json!({ "focused": is_in_front });
        let _ = demo.interface.borrow_mut().receive("window", window);
        demo.settle();
    }
    if message == WM_MOVE
        && let Some(demo) = DEMO.with_borrow(Clone::clone)
    {
        if let (Some(panel), Some(place)) = (demo.panel.get(), demo.place.get()) {
            panel.set_bounds(place);
        }
        if let Some(field) = demo.field.get() {
            field.follow();
        }
    }
    if message == WM_TIMER
        && w.0 == ARRIVAL
        && let Some(demo) = DEMO.with_borrow(Clone::clone)
    {
        // SAFETY: plain call on our own window.
        let _ = unsafe { KillTimer(Some(hwnd), ARRIVAL) };
        println!("the page arrives");
        demo.obey(
            &mut demo.interface.borrow_mut(),
            &json!({ "cmd": "arrival" }),
        );
        demo.settle();
    }
    if message == WM_DESTROY {
        // SAFETY: plain call.
        unsafe { PostQuitMessage(0) };
    }
    // SAFETY: forwards the parameters received from the system.
    unsafe { DefWindowProcW(hwnd, message, w, l) }
}

thread_local! {
    static SCALE: std::cell::Cell<f64> = const { std::cell::Cell::new(1.0) };
}

pub fn run() {
    let started = Instant::now();
    let options: Vec<String> = std::env::args().skip(1).collect();
    let has = |name: &str| options.iter().any(|option| option == name);
    let scale = options.iter().find_map(|option| option.parse().ok());
    SCALE.set(scale.unwrap_or(1.0));
    let mut state: Value = serde_json::from_str(STATE).expect("the state of the example");
    if has("vertical") {
        state["settings"]["tabLayout"] = json!("vertical");
    }
    if has("prompt") {
        state["question"] = json!({
            "kind": "dialog", "id": 1, "dialog": "prompt", "origin": "https://a.test",
            "message": "Votre nom ?", "text": "Ada", "canSilence": false,
        });
    }
    if has("password") {
        state["question"] = json!({
            "kind": "sign-in", "id": 1, "origin": "http://a.test", "isExposed": true, "refused": true,
        });
    }
    if has("question") {
        state["question"] = json!({
            "kind": "permission", "id": 1, "origin": "https://sea.example.fr", "permission": "camera",
        });
    }
    let theme = if has("dark") {
        Theme::Dark
    } else {
        Theme::Light
    };
    let mut interface = Interface::new((1, 1), SCALE.get(), theme, true);
    for (part, value) in state.as_object().expect("the parts of the state") {
        interface
            .receive(part, value.clone())
            .expect("a known part");
    }
    let demo = Rc::new(Demo {
        interface: RefCell::new(interface),
        state: RefCell::new(state),
        started,
        bars: OnceCell::new(),
        panel: OnceCell::new(),
        place: Cell::default(),
        field: OnceCell::new(),
        has_menu: Cell::default(),
        has_field: Cell::default(),
    });
    // SAFETY: the standard creation of a window, with valid names and a procedure of the expected signature.
    unsafe {
        let instance = GetModuleHandleW(None).expect("this program").into();
        RegisterClassExW(&WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            lpszClassName: w!("BrumeNativeExample"),
            ..Default::default()
        });
        let mut size = RECT {
            left: 0,
            top: 0,
            right: (1280.0 * SCALE.get()) as i32,
            bottom: (560.0 * SCALE.get()) as i32,
        };
        let _ = AdjustWindowRect(&raw mut size, WS_OVERLAPPEDWINDOW, false);
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("BrumeNativeExample"),
            w!("Brume, native"),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            0,
            0,
            size.right - size.left,
            size.bottom - size.top,
            None,
            None,
            Some(instance),
            None,
        )
        .expect("a window");
        let surface = |is_panel| {
            let demo = demo.clone();
            let listener = Rc::new(Listener { demo, is_panel });
            let created = if is_panel {
                Surface::create_panel(hwnd, listener)
            } else {
                Surface::create(hwnd, listener)
            };
            created.expect("a surface")
        };
        let _ = demo.bars.set(surface(false));
        let _ = demo.panel.set(surface(true));
        let field = TextField::create(hwnd, demo.clone()).expect("a field");
        let _ = demo.field.set(field);
        if let Some(bars) = demo.bars.get() {
            bars.set_visible(true);
        }
        DEMO.set(Some(demo.clone()));
        let _ = ShowWindow(hwnd, SW_SHOW);
        if has("arrival") {
            for action in ["new-tab", "focus-address"] {
                let request = json!({ "cmd": "run", "action": action });
                demo.obey(&mut demo.interface.borrow_mut(), &request);
                demo.settle();
            }
            SetTimer(Some(hwnd), ARRIVAL, 6000, None);
        }
        drop(demo);
        let mut client = RECT::default();
        let _ = GetClientRect(hwnd, &raw mut client);
        println!("window of {} by {}", client.right, client.bottom);
        println!("shown after {:?}", started.elapsed());
        let mut message = MSG::default();
        while GetMessageW(&raw mut message, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&raw const message);
            DispatchMessageW(&raw const message);
        }
        DEMO.set(None);
    }
}
