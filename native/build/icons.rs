//! Icons are drawn as text in `ui/icons`: `#` is full, `+` is half as strong. Those of the simple style have the same
//! names, and are paths in `ui/icons/simple`.

use std::{error::Error, fmt::Write, fs, path::Path};

pub fn write(folder: &Path) -> Result<String, Box<dyn Error>> {
    let mut code = String::new();
    for (file, size, prefix) in [
        ("actions.js", 12, ""),
        ("things.js", 12, ""),
        ("small.js", 8, "SMALL_"),
    ] {
        let source = fs::read_to_string(folder.join(file))?;
        for (name, drawing) in drawings(&source) {
            let rows: Vec<&str> = drawing.trim().lines().map(str::trim).collect();
            if rows.len() != size || rows.iter().any(|row| row.len() != size) {
                return Err(format!("{file}: {name} is not {size} by {size}").into());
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
    write_symbols(&mut code, &folder.join("simple"))?;
    writeln!(code, "}}")?;
    Ok(code)
}

/// The ones in colours are pictures of the settings, which the bars do not show.
fn write_symbols(code: &mut String, folder: &Path) -> Result<(), Box<dyn Error>> {
    let mut files: Vec<_> = fs::read_dir(folder)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<_, _>>()?;
    files.sort();
    for file in files {
        let name = file.file_stem().and_then(|name| name.to_str());
        let Some(name) = name.filter(|name| !name.starts_with("color-")) else {
            continue;
        };
        let source = fs::read_to_string(&file)?;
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

/// Each `name: `drawing`` of a file.
fn drawings(source: &str) -> Vec<(&str, &str)> {
    let mut found = Vec::new();
    let mut rest = source;
    while let Some(at) = rest.find(": `") {
        let name = rest[..at].rsplit('\n').next().unwrap_or_default();
        let name = name.trim().trim_matches('"');
        rest = &rest[at + 3..];
        let Some(end) = rest.find('`') else { break };
        found.push((name, &rest[..end]));
        rest = &rest[end + 1..];
    }
    found
}
