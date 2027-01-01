//! The picture of a page. The clipboard belongs to the person who runs the tests: only the file is looked at.

use std::{fs, io::Cursor};

use serde_json::json;
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;

use crate::{
    harness::{Browser, profile::Profile, wait_until},
    server::{Answer, Site},
    settings_pages::in_each_style,
};

/// A red page with a blue end, three times higher than the window.
const PAGE: &str = "<title>Flags</title><style>body { margin: 0; background: #f00 } p { margin: 0; height: 2000px }
    div { height: 100px; background: #00f }</style><p></p><div></div>";
const RED: [u8; 3] = [255, 0, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const IS_THERE: &str =
    "S.capture?.version && document.querySelector('.capture-picture img')?.naturalWidth > 0";

struct Picture {
    width: u32,
    height: u32,
    colors: Vec<u8>,
    step: usize,
}

impl Picture {
    /// The only one of this folder, which leaves it.
    fn saved(profile: &Profile) -> Self {
        let mut found = None;
        wait_until("the picture is saved", || {
            let files = fs::read_dir(profile.downloads()).into_iter().flatten();
            let mut files = files.flatten().map(|file| file.path());
            found = files.find(|path| path.extension().is_some_and(|end| end == "png"));
            found.is_some()
        });
        let path = found.unwrap();
        let name = path.file_name().unwrap().to_str().unwrap().to_owned();
        assert!(name.starts_with("Capture 127.0.0.1 20"), "{name}");
        let mut read = None;
        wait_until("the picture is whole", || {
            let file = fs::read(&path).unwrap();
            let mut reader = png::Decoder::new(Cursor::new(file)).read_info().ok();
            read = reader.as_mut().and_then(|reader| {
                let mut colors = vec![0; reader.output_buffer_size()?];
                let info = reader.next_frame(&mut colors).ok()?;
                Some(Self {
                    width: info.width,
                    height: info.height,
                    colors,
                    step: info.color_type.samples(),
                })
            });
            read.is_some()
        });
        fs::remove_file(path).unwrap();
        read.unwrap()
    }

    fn at(&self, x: u32, y: u32) -> &[u8] {
        let place = (y * self.width + x) as usize * self.step;
        &self.colors[place..place + 3]
    }
}

fn save(browser: &Browser) {
    let buttons = "[...document.querySelectorAll('.capture-card .form-actions button')]";
    let press = format!("{buttons}.find((button) => button.innerText === 'Save').click()");
    browser.interface().eval(&press);
    browser.until("!S.capture && !V.panel");
}

#[test]
fn the_page_or_a_part_of_it_becomes_a_picture() {
    let site = Site::start(&[("/", Answer::Page(PAGE))]);
    for settings in in_each_style(json!({ "language": "english" })) {
        let profile = Profile::new("", settings);
        let browser = profile.start();
        let page = browser.open(&site.url("/"));
        page.until("document.readyState === 'complete'");
        let shown = page.eval("[innerWidth * devicePixelRatio, innerHeight * devicePixelRatio]");
        let size = |of: &Picture| json!([of.width, of.height]);

        browser.run("capture");
        browser.until(IS_THERE);
        save(&browser);
        let seen = Picture::saved(&profile);
        assert_eq!(size(&seen), shown);
        assert_eq!(seen.at(5, seen.height - 5), RED);

        browser.run("capture");
        browser.until(IS_THERE);
        browser.send("take-capture", json!({ "isWhole": true }));
        browser.until(&format!("S.capture.isWhole && {IS_THERE}"));
        save(&browser);
        let whole = Picture::saved(&profile);
        assert_eq!(json!(whole.height), page.eval("2100 * devicePixelRatio"));
        assert_eq!(whole.at(5, 5), RED);
        assert_eq!(whole.at(5, whole.height - 5), BLUE);

        // A frame from the middle of the picture to a corner, a bit further than its edge.
        browser.run("capture");
        browser.until(IS_THERE);
        // The card has stopped moving.
        browser.until("document.querySelector('.capture-card').getAnimations({ subtree: true }).every((one) => one.playState === 'finished')");
        let interface = browser.interface();
        let edges = "(({ left, top, right, bottom }) => [left, top, right, bottom])(document.querySelector('.capture-picture img').getBoundingClientRect())";
        let edges = interface.eval(edges);
        let whole = "[document.querySelector('.capture-picture img')].map((it) => [it.naturalWidth, it.naturalHeight])[0]";
        let whole = interface.eval(whole);
        let edge = |place: usize| edges[place].as_f64().unwrap();
        let middle = ((edge(0) + edge(2)) / 2.0, (edge(1) + edge(3)) / 2.0);
        for (kind, (x, y), buttons) in [
            ("mousePressed", middle, 1),
            ("mouseMoved", (edge(2) + 30.0, edge(3) + 30.0), 1),
            ("mouseReleased", (edge(2) + 30.0, edge(3) + 30.0), 0),
        ] {
            let event = json!({ "type": kind, "x": x, "y": y, "button": "left", "buttons": buttons, "clickCount": 1 });
            interface.call("Input.dispatchMouseEvent", event);
        }
        browser.until("V.area && document.querySelector('.capture-area')");
        save(&browser);
        let part = Picture::saved(&profile);
        for (part, whole) in [(part.width, &whole[0]), (part.height, &whole[1])] {
            let half = whole.as_u64().unwrap() as u32 / 2;
            assert!(part.abs_diff(half) <= 3, "{part} and {half}");
        }

        // Escape forgets the picture.
        browser.run("capture");
        browser.until(IS_THERE);
        browser.press(&[], VK_ESCAPE, "!V.panel && !S.capture");
        browser.close();
        assert_eq!(fs::read_dir(profile.downloads()).unwrap().count(), 0);
    }
}
