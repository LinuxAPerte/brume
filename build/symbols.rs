//! The icons of both styles, which have the same names. Each one is a symbol that `ui/icons/index.js` uses.

use std::{collections::BTreeMap, fmt::Write, fs, path::Path};

/// The folder of each style, and how the names of its symbols start.
const SETS: [(&str, &str); 2] = [("icons/simple", "icon"), ("icons/pixel", "cell")];
/// How a file starts when its icon is the one of another name.
const SAME: &str = "= ";

/// `known` receives the path of each file.
pub fn symbols(root: &Path, known: &mut Vec<String>) -> Result<String, String> {
    let mut symbols = String::new();
    for (folder, start) in SETS {
        let texts = texts(root, folder, known).map_err(|error| format!("{folder}: {error}"))?;
        for (name, text) in &texts {
            let other = text.strip_prefix(SAME).map(str::trim);
            let shape = other
                .map_or(Some(text), |other| texts.get(other))
                .and_then(|text| inside(text).or_else(|| drawn(text)))
                .ok_or(format!("{folder}: {name} is not understood"))?;
            let _ = write!(symbols, "<symbol id=\"{start}-{name}\"{shape}</symbol>");
        }
    }
    Ok(format!(
        "<svg class=\"filters\" width=\"0\" height=\"0\">{symbols}</svg>\n"
    ))
}

/// The text of each file, by its name.
fn texts(
    root: &Path,
    folder: &str,
    known: &mut Vec<String>,
) -> std::io::Result<BTreeMap<String, String>> {
    let mut texts = BTreeMap::new();
    if !root.join(folder).exists() {
        return Ok(texts);
    }
    for file in fs::read_dir(root.join(folder))? {
        let file = file?.file_name().to_string_lossy().into_owned();
        let path = format!("{folder}/{file}");
        // The end of the lines does not depend on the system.
        let text = fs::read_to_string(root.join(&path))?.replace("\r\n", "\n");
        let name = file.split('.').next().unwrap_or_default();
        texts.insert(name.to_owned(), text);
        known.push(path);
    }
    Ok(texts)
}

fn inside(svg: &str) -> Option<String> {
    let rest = svg
        .trim()
        .strip_prefix("<svg xmlns=\"http://www.w3.org/2000/svg\"")?;
    Some(rest.strip_suffix("</svg>")?.to_owned())
}

/// A square of cells: `#` is full, `+` is half as strong.
fn drawn(text: &str) -> Option<String> {
    let rows: Vec<&str> = text.lines().collect();
    let size = rows.len();
    let is_square = |row: &&str| row.len() == size && row.chars().all(|cell| "#+.".contains(cell));
    if !rows.iter().all(is_square) {
        return None;
    }
    let mut shape = format!(" viewBox=\"0 0 {size} {size}\">");
    for (cell, look) in [('#', ""), ('+', " opacity=\".38\"")] {
        let mut path = String::new();
        for (y, row) in rows.iter().enumerate() {
            let mut end = 0;
            // One rectangle for each run of the same cell.
            while let Some(start) = row[end..].find(cell).map(|at| end + at) {
                let run = row[start..].chars().take_while(|&found| found == cell);
                let length = run.count();
                let _ = write!(path, "M{start} {y}h{length}v1h-{length}z");
                end = start + length;
            }
        }
        if !path.is_empty() {
            let _ = write!(shape, "<path{look} d=\"{path}\"/>");
        }
    }
    Some(shape)
}
