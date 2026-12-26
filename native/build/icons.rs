//! Icons are drawn as text in `ui/icons/pixel`: `#` is full, `+` is half as strong. Those of the simple style have the
//! same names, and are paths in `ui/icons/simple`.

use std::{collections::BTreeMap, error::Error, fmt::Write, fs, path::Path};

/// `folder` has the icons of the interface, and `small` those that only the bars drawn here still show.
pub fn write(folder: &Path, small: &Path) -> Result<String, Box<dyn Error>> {
    let simple = folder.join("simple");
    let mut code = String::new();
    for (drawings, size, prefix) in [(&*folder.join("pixel"), 12, ""), (small, 8, "SMALL_")] {
        for (name, drawing) in files(drawings)? {
            let rows: Vec<&str> = drawing.lines().collect();
            // The bars show none of the icons that only the web interface draws.
            if rows.len() != size || !simple.join(format!("{name}.svg")).exists() {
                continue;
            }
            if rows.iter().any(|row| row.len() != size) {
                return Err(format!("{name} is not {size} by {size}").into());
            }
            let bits = |cell: char| {
                let mut all = [0_u16; 12];
                for (bits, row) in all.iter_mut().zip(&rows) {
                    *bits = row
                        .chars()
                        .enumerate()
                        .fold(0, |bits, (x, found)| bits | u16::from(found == cell) << x);
                }
                all
            };
            let name = name.replace('-', "_").to_uppercase();
            writeln!(
                code,
                "pub static {prefix}{name}: Icon = Icon {{ size: {size}, full: {:?}, soft: {:?}, symbol: &symbols::{name} }};",
                bits('#'),
                bits('+'),
            )?;
        }
    }
    writeln!(code, "pub mod symbols {{\n    use super::Symbol;\n")?;
    write_symbols(&mut code, &simple)?;
    writeln!(code, "}}")?;
    Ok(code)
}

/// The ones in colours, and the second names of a drawing, are for the settings, which the bars do not show.
fn write_symbols(code: &mut String, folder: &Path) -> Result<(), Box<dyn Error>> {
    for (name, source) in files(folder)? {
        if name.starts_with("color-") || source.starts_with("= ") {
            continue;
        }
        let missing = |what| format!("{name}.svg: no {what}");
        let side = attribute(&source, "viewBox").and_then(|places| places.split(' ').nth(2));
        writeln!(
            code,
            "    pub static {}: Symbol = Symbol {{ side: {}_f64, line: {}_f64, path: {:?} }};",
            name.replace('-', "_").to_uppercase(),
            side.ok_or_else(|| missing("viewBox"))?,
            attribute(&source, "stroke-width").unwrap_or("0"),
            attribute(&source, "d").ok_or_else(|| missing("path"))?,
        )?;
    }
    Ok(())
}

fn attribute<'a>(source: &'a str, name: &str) -> Option<&'a str> {
    let start = format!(" {name}=\"");
    let (_, rest) = source.split_once(&start)?;
    Some(rest.split_once('"')?.0)
}

/// The name and the text of each file.
fn files(folder: &Path) -> std::io::Result<BTreeMap<String, String>> {
    let mut files = BTreeMap::new();
    for file in fs::read_dir(folder)? {
        let path = file?.path();
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        files.insert(name.into_owned(), fs::read_to_string(&path)?);
    }
    Ok(files)
}
