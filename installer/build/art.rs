//! Turns the drawings of the interface into numbers of colours, so that the installer needs no library to
//! read them.

use std::{error::Error, fmt::Write, fs, fs::File, io::BufReader, path::Path};

const HILLS: [&str; 2] = ["coast-day", "coast-night"];
const STROKES: [&str; 6] = [
    "trait-idle",
    "trait-loading",
    "trait-waiting",
    "trait-asleep",
    "trait-error",
    "trait-danger",
];
const ICONS: [&str; 5] = ["eye-slash", "shield-check", "cookie", "suitcase", "tunnel"];

/// Writes `art.rs`, and the pixels of each drawing next to it.
pub fn write(interface: &Path, out: &Path) -> Result<(), Box<dyn Error>> {
    println!(
        "cargo::rerun-if-changed={}",
        interface.join("art").display()
    );
    println!(
        "cargo::rerun-if-changed={}",
        interface.join("icons").display()
    );
    let mut code = String::new();
    let read = |name: &str| Drawing::read(&interface.join("art").join(format!("{name}.png")));
    for name in HILLS.into_iter().chain(STROKES) {
        let drawing = read(name)?;
        let still = if HILLS.contains(&name) {
            0
        } else {
            drawing
                .place_of(&read(&format!("{name}-still"))?)
                .ok_or_else(|| format!("{name} never looks like its still drawing"))?
        };
        fs::write(out.join(format!("{name}.bin")), &drawing.pixels)?;
        writeln!(
            code,
            "pub static {}: Drawing = Drawing {{ width: {}, height: {}, colors: &{:?}, delays: &{:?}, \
             still: {still}, pixels: include_bytes!(concat!(env!(\"OUT_DIR\"), \"/{name}.bin\")) }};",
            constant(name),
            drawing.width,
            drawing.height,
            drawing.colors,
            drawing.delays,
        )?;
    }
    let things = fs::read_to_string(interface.join("icons").join("things.js"))?;
    for name in ICONS {
        let cells = icon(&things, name).ok_or_else(|| format!("no icon {name}"))?;
        writeln!(
            code,
            "pub static ICON_{}: Icon = {cells:?};",
            constant(name)
        )?;
    }
    fs::write(out.join("art.rs"), code)?;
    Ok(())
}

fn constant(name: &str) -> String {
    name.replace('-', "_").to_uppercase()
}

/// The strength of each cell, 0 to 2, of an icon written as text.
fn icon(source: &str, name: &str) -> Option<[u8; 144]> {
    let start = [format!("\n  \"{name}\": `\n"), format!("\n  {name}: `\n")]
        .iter()
        .find_map(|key| Some(source.find(key)? + key.len()))?;
    let cells: Vec<u8> = source[start..]
        .chars()
        .take_while(|&cell| cell != '`')
        .filter_map(|cell| ['.', '+', '#'].iter().position(|&kind| kind == cell))
        .map(|strength| strength as u8)
        .collect();
    cells.try_into().ok()
}

struct Drawing {
    width: u32,
    height: u32,
    /// Alpha, red, green and blue, from the highest byte.
    colors: Vec<u32>,
    /// Milliseconds of each frame.
    delays: Vec<u32>,
    /// The number of the colour of each pixel, one whole frame after the other.
    pixels: Vec<u8>,
}

impl Drawing {
    fn read(path: &Path) -> Result<Self, Box<dyn Error>> {
        let mut reader = png::Decoder::new(BufReader::new(File::open(path)?)).read_info()?;
        let (width, height) = reader.info().size();
        let count = reader
            .info()
            .animation_control()
            .map_or(1, |all| all.num_frames);
        let mut frame = vec![0; (width * height) as usize];
        let mut part = vec![
            0;
            reader
                .output_buffer_size()
                .ok_or("the drawing is too large")?
        ];
        let mut drawing = Self {
            width,
            height,
            colors: Vec::new(),
            delays: Vec::new(),
            pixels: Vec::new(),
        };
        for _ in 0..count {
            reader.next_frame(&mut part)?;
            // A frame only holds the part that changes, which replaces what was there.
            let (size, corner, delay) = match reader.info().frame_control() {
                Some(control) => {
                    let unit = u32::from(control.delay_den).max(1);
                    (
                        (control.width, control.height),
                        (control.x_offset, control.y_offset),
                        u32::from(control.delay_num) * 1000 / unit,
                    )
                }
                None => ((width, height), (0, 0), 0),
            };
            for (index, pixel) in part
                .as_chunks::<4>()
                .0
                .iter()
                .take((size.0 * size.1) as usize)
                .enumerate()
            {
                let (x, y) = (index as u32 % size.0, index as u32 / size.0);
                let color = u32::from_be_bytes([pixel[3], pixel[0], pixel[1], pixel[2]]);
                let color = if pixel[3] == 0 { 0 } else { color };
                let place = (corner.1 + y) * width + corner.0 + x;
                frame[place as usize] = drawing.number(color)?;
            }
            drawing.pixels.extend(&frame);
            drawing.delays.push(delay);
        }
        Ok(drawing)
    }

    /// The colours of each frame.
    fn frames(&self) -> impl Iterator<Item = Vec<u32>> {
        let size = (self.width * self.height) as usize;
        let colors = |&number: &u8| self.colors[usize::from(number)];
        self.pixels
            .chunks(size)
            .map(move |frame| frame.iter().map(colors).collect())
    }

    /// The frame that shows the same thing as the only one of `still`.
    fn place_of(&self, still: &Self) -> Option<usize> {
        let wanted = still.frames().next()?;
        self.frames().position(|frame| frame == wanted)
    }

    fn number(&mut self, color: u32) -> Result<u8, Box<dyn Error>> {
        let known = self.colors.iter().position(|&known| known == color);
        let number = known.unwrap_or_else(|| {
            self.colors.push(color);
            self.colors.len() - 1
        });
        Ok(u8::try_from(number)?)
    }
}
