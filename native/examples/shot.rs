//! Draws a state in a picture: `shot <state.json> <picture.png> <width> <height> <scale> <light|dark|contrast> [changes] [x,y] [button]`.
//! `changes` is JSON whose parts complete those of the state, `x,y` is the place of the mouse, and `button` is the one
//! that it presses there: `left`, `right` or `groups` for those of the menu of a tab, or `list` for the open list of
//! the downloads, or `form` for the one of a bookmark. `list Details Sandbox` also uses these buttons of the file 1.
//! `form 3` changes the bookmark 3, and `form folders` shows the folders. `site` is for the panel of the site, and
//! `logins` for the saved passwords, `mullvad` for the Mullvad mode, or `mullvad-failed` when its proxy does not
//! answer. `palette` is for the command palette, and `palette tab` for what it finds with the text `tab`.

use std::{
    error::Error, fs, fs::File, io::BufWriter, path::PathBuf, sync::LazyLock, time::Instant,
};

use brume_native::{Canvas, Contrast, FieldKey, Id, Interface, MenuKey, Rect, Theme};
use serde_json::Value;

fn main() -> Result<(), Box<dyn Error>> {
    let all: Vec<String> = std::env::args().skip(1).collect();
    let [state, picture, width, height, scale, theme, rest @ ..] = &all[..] else {
        return Err(
            "shot <state.json> <picture.png> <width> <height> <scale> <light|dark|contrast>".into(),
        );
    };
    let scale: f64 = scale.parse()?;
    let pixels = |length: &str| Ok::<_, Box<dyn Error>>((length.parse::<f64>()? * scale) as i32);
    let size = (pixels(width)?, pixels(height)?);
    let theme = match theme.as_str() {
        "dark" => Theme::Dark,
        "contrast" => Theme::Contrast(Contrast {
            paper: 0xff00_0000,
            ink: 0xffff_ffff,
            link: 0xffff_ff00,
            selection: 0xff1a_ebff,
            on_selection: 0xff00_0000,
        }),
        _ => Theme::Light,
    };
    let mut state: Value = serde_json::from_str(&fs::read_to_string(state)?)?;
    if let Some(changes) = rest.first() {
        merge(&mut state, serde_json::from_str(changes)?);
    }
    let started = Instant::now();
    let mut interface = Interface::new(size, scale, theme, true);
    interface.set_letters(letters);
    if let Value::Object(parts) = state {
        for (part, value) in parts {
            interface.receive(&part, value)?;
        }
    }
    interface.arrange();
    if let Some(uses) = rest.get(2).and_then(|button| button.strip_prefix("list")) {
        interface.toggle_list();
        interface.arrange();
        for used in uses.split_whitespace() {
            let id = format!("UseDownload(1, {used})");
            interface.use_part(|part| part.id.to_string() == id);
            interface.arrange();
        }
    }
    if rest.get(2).is_some_and(|button| button == "site") {
        interface.toggle_site();
        interface.arrange();
        interface.use_part(|part| part.id == Id::ShowHosts);
        interface.key(MenuKey::Next);
        interface.arrange();
    }
    if let Some(probe) = rest
        .get(2)
        .and_then(|button| button.strip_prefix("mullvad"))
    {
        interface.toggle_mullvad();
        interface.key(MenuKey::Next);
        if probe == "-failed" {
            interface.key(MenuKey::Enter);
            interface.answered(&serde_json::json!({ "type": "probe", "reachable": false }));
        }
        interface.arrange();
    }
    if rest.get(2).is_some_and(|button| button == "logins") {
        interface.toggle_accounts();
        interface.key(MenuKey::Next);
        interface.arrange();
    }
    if let Some(text) = rest
        .get(2)
        .and_then(|button| button.strip_prefix("palette"))
    {
        interface.toggle_palette();
        interface.typed(text.trim());
        interface.field_key(FieldKey::Down, "");
        interface.arrange();
    }
    if let Some(form) = rest.get(2).and_then(|button| button.strip_prefix("form")) {
        interface.toggle_form(form.trim().parse().ok());
        interface.arrange();
        if form.trim() == "folders" {
            interface.use_part(|part| part.id == Id::ShowFolders);
            interface.field_key(FieldKey::Down, "");
            interface.arrange();
        }
    }
    if let Some((x, y)) = rest.get(1).and_then(|place| place.split_once(',')) {
        let (x, y) = (x.parse()?, y.parse()?);
        interface.mouse_moved(x, y);
        match rest.get(2).map(String::as_str) {
            Some("left") => {
                interface.mouse_pressed(x, y);
                interface.mouse_released(x, y);
            }
            Some("right") => interface.right_clicked(x, y),
            // Without a press: the card of a tab comes when the mouse rests on it.
            Some("rest") => {
                interface.arrange();
                interface.set_time(1000);
            }
            Some("groups") => {
                interface.right_clicked(x, y);
                for key in [MenuKey::Down, MenuKey::Down, MenuKey::Right] {
                    interface.menu_key(key);
                }
            }
            _ => {}
        }
        interface.arrange();
    }
    let area = Rect::new(0, 0, size.0, size.1);
    let mut colors = vec![0xffff_ffff; (size.0 * size.1) as usize];
    interface.draw(&mut Canvas::new(&mut colors, area));
    interface.draw_panel(&mut Canvas::new(&mut colors, area));
    println!("first drawing: {:?}", started.elapsed());
    let started = Instant::now();
    for _ in 0..100 {
        interface.draw(&mut Canvas::new(&mut colors, area));
        interface.draw_panel(&mut Canvas::new(&mut colors, area));
    }
    println!("next drawings: {:?}", started.elapsed() / 100);
    let started = Instant::now();
    for _ in 0..100 {
        interface.arrange();
    }
    println!("arranging: {:?}", started.elapsed() / 100);
    let mut encoder = png::Encoder::new(
        BufWriter::new(File::create(picture)?),
        size.0 as u32,
        size.1 as u32,
    );
    encoder.set_color(png::ColorType::Rgb);
    let bytes: Vec<u8> = colors
        .iter()
        .flat_map(|color| color.to_be_bytes()[1..].to_vec())
        .collect();
    encoder.write_header()?.write_image_data(&bytes)?;
    Ok(())
}

fn merge(state: &mut Value, changes: Value) {
    match (state, changes) {
        (Value::Object(state), Value::Object(changes)) => {
            for (key, value) in changes {
                merge(state.entry(key).or_insert(Value::Null), value);
            }
        }
        (state, changes) => *state = changes,
    }
}

/// The font of Windows, when it is there.
fn letters() -> &'static [Vec<u8>] {
    static LETTERS: LazyLock<Vec<Vec<u8>>> = LazyLock::new(|| {
        let folder = std::env::var_os("SystemRoot").map(PathBuf::from);
        let font = folder.and_then(|folder| fs::read(folder.join("Fonts/SegUIVar.ttf")).ok());
        font.into_iter().collect()
    });
    &LETTERS
}
