//! Puts the interface in one document, prepares the public suffixes, and embeds the icon, the version and the Windows
//! manifest in the program.

use std::{collections::BTreeSet, env, fmt::Write, fs, io, path::Path};

#[path = "build/interface.rs"]
mod interface;

const SUFFIXES: &str = "src/privacy/suffixes/list.txt";

fn main() -> io::Result<()> {
    for file in ["build.rs", "build", "ui", "assets", SUFFIXES] {
        println!("cargo::rerun-if-changed={file}");
    }
    let folder = env::var_os("OUT_DIR").expect("cargo gives a folder");
    let folder = Path::new(&folder);
    fs::write(
        folder.join("suffixes.rs"),
        suffixes(&fs::read_to_string(SUFFIXES)?),
    )?;

    let interface = interface::assemble(Path::new("ui")).map_err(io::Error::other)?;
    assert!(
        interface.files.len() > 2,
        "the page needs its scripts and its style sheets"
    );
    fs::write(folder.join("interface.html"), &interface.page)?;
    // For the content security policy, in `src/engine/content.rs`.
    println!("cargo::rustc-env=BRUME_SCRIPT={}", interface.script);
    println!("cargo::rustc-env=BRUME_STYLE={}", interface.style);
    if env::var_os("CARGO_CFG_WINDOWS").is_none() {
        return Ok(());
    }
    // A library left next to the program must not be loaded instead of the one of Windows.
    // Only the linker of Microsoft knows this option. The other one serves to check and weigh the program from Linux.
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo::rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    }
    let mut resource = winresource::WindowsResource::new();
    // The window looks for the icon number 1.
    resource
        .set_icon_with_id("assets/brume.ico", "1")
        .set_manifest_file("assets/brume.manifest")
        .set("FileDescription", "Brume");
    resource.compile()
}

/// Writes the rules of the list as three tables. In each one, the text number `n` holds all the names of `n`
/// bytes, sorted and without anything between them: a name is found by halves.
fn suffixes(list: &str) -> String {
    let mut tables = [const { BTreeSet::new() }; 3];
    let lines = list.lines().filter(|line| !line.starts_with("//"));
    for rule in lines.filter(|line| !line.is_empty()) {
        let (table, name) = match (rule.strip_prefix("*."), rule.strip_prefix('!')) {
            (Some(name), _) => (1, name),
            (_, Some(name)) => (2, name),
            _ => (0, rule),
        };
        // The engines write the names in ASCII only, and the list has the letters of each language.
        let ascii: Vec<_> = name.split('.').map(ascii).collect();
        tables[table].insert(ascii.join("."));
        tables[table].insert(name.to_owned());
    }
    let mut text = String::new();
    for (name, table) in ["NAMES", "WILDCARDS", "EXCEPTIONS"].iter().zip(&tables) {
        let longest = table.iter().map(String::len).max().unwrap_or(0);
        let mut lengths = vec![String::new(); longest + 1];
        for name in table {
            lengths[name.len()].push_str(name);
        }
        let _ = writeln!(text, "const {name}: [&str; {}] = {lengths:?};", longest + 1);
    }
    text
}

/// A part of a name in ASCII, as the engines write it (RFC 3492). The names of the list are in lower case.
fn ascii(label: &str) -> String {
    if label.is_ascii() {
        return label.to_owned();
    }
    let letters: Vec<u32> = label.chars().map(u32::from).collect();
    let mut result: String = label.chars().filter(char::is_ascii).collect();
    let basic = result.len() as u32;
    if basic > 0 {
        result.push('-');
    }
    let digit = |value: u32| char::from(b"abcdefghijklmnopqrstuvwxyz0123456789"[value as usize]);
    let (mut last, mut delta, mut bias, mut done) = (128, 0, 72, basic);
    while (done as usize) < letters.len() {
        let next = letters
            .iter()
            .copied()
            .filter(|letter| *letter >= last)
            .min();
        let next = next.unwrap_or(last);
        delta += (next - last) * (done + 1);
        for letter in &letters {
            if *letter < next {
                delta += 1;
            } else if *letter == next {
                let (mut rest, mut turn) = (delta, 36);
                loop {
                    let limit = turn.clamp(bias + 1, bias + 26) - bias;
                    if rest < limit {
                        break;
                    }
                    result.push(digit(limit + (rest - limit) % (36 - limit)));
                    rest = (rest - limit) / (36 - limit);
                    turn += 36;
                }
                result.push(digit(rest));
                delta /= if done == basic { 700 } else { 2 };
                delta += delta / (done + 1);
                bias = 0;
                while delta > 455 {
                    delta /= 35;
                    bias += 36;
                }
                bias += 36 * delta / (delta + 38);
                delta = 0;
                done += 1;
            }
        }
        delta += 1;
        last = next + 1;
    }
    format!("xn--{result}")
}
