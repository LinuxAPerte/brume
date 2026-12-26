//! Puts the interface in one document. The engine asks the browser for each file, one after the other: with sixty of
//! them, the start waited. The sources stay in separate files, in `ui`, and nothing is needed to read or to change them.
//!
//! Each script keeps its own names, inside a function of its own. A script and a style sheet are accepted by the
//! interface only if their SHA-256 is the one that is computed here.

use std::{
    collections::HashMap,
    fmt::Write,
    fs,
    path::{Path, PathBuf},
};

use base64::{Engine, engine::general_purpose::STANDARD};
use sha2::{Digest, Sha256};

/// The object that holds what each script gives to the others. Only the tests read it from outside.
const FILES: &str = "FILES";

pub struct Interface {
    pub page: String,
    /// What the content security policy says of the only script, and of the only style sheet.
    pub script: String,
    pub style: String,
    /// Paths of the files that the page holds, from the folder of the interface.
    pub files: Vec<String>,
}

type Result<T> = std::result::Result<T, String>;

struct Import {
    /// As written between `import` and `from`.
    names: String,
    from: String,
}

struct Export {
    name: String,
    /// It can be used before the script that defines it has run.
    is_function: bool,
}

struct Script {
    path: String,
    imports: Vec<Import>,
    exports: Vec<Export>,
    body: String,
}

/// Reads `index.html` in this folder, and everything that it needs to show the interface.
pub fn assemble(root: &Path) -> Result<Interface> {
    let (mut page, mut style, mut files) = (String::new(), String::new(), Vec::new());
    let mut scripts = None;
    for line in read(root, "index.html")?.lines() {
        if let Some(path) = attribute(line, "<link rel=\"stylesheet\" href=\"") {
            style += &style_sheet(&read(root, path)?, path)?;
            files.push(path.to_owned());
        } else if let Some(path) = attribute(line, "<script type=\"module\" src=\"") {
            scripts = Some(in_order(root, path)?);
        } else if line.contains("<script") || line.contains("<style") {
            return Err(format!("index.html: `{}` is not understood", line.trim()));
        } else {
            page.push_str(line);
            page.push('\n');
        }
    }
    let mut scripts = scripts.ok_or("index.html: no script")?;
    // The page does not name them: they only do something in the demonstration.
    if root.join("demo.js").exists() {
        style += &style_sheet(&read(root, "css/demo.css")?, "css/demo.css")?;
        files.push("css/demo.css".to_owned());
        scripts.push(parse(&read(root, "demo.js")?, "demo.js")?);
    }
    let script = one_script(&scripts)?;
    files.extend(scripts.into_iter().map(|script| script.path));
    for (text, end) in [
        (&style, "</style"),
        (&script, "</script"),
        (&script, "<!--"),
    ] {
        if text.to_ascii_lowercase().contains(end) {
            return Err(format!("`{end}` would end the script or the style sheet"));
        }
    }
    let page = insert(&page, "</head>", &format!("<style>{style}</style>\n"))?;
    let page = insert(&page, "</body>", &symbols(root, &mut files)?)?;
    // At the end: the elements of the page are there when it runs.
    let page = insert(&page, "</body>", &format!("<script>{script}</script>\n"))?;
    Ok(Interface {
        script: fingerprint(&script),
        style: fingerprint(&style),
        page,
        files,
    })
}

/// The icons of the simple style. Each one is a symbol that `ui/icons/index.js` uses by its name.
fn symbols(root: &Path, known: &mut Vec<String>) -> Result<String> {
    let folder = root.join("icons/simple");
    if !folder.exists() {
        return Ok(String::new());
    }
    let files = fs::read_dir(&folder).map_err(|error| format!("icons/simple: {error}"))?;
    let mut names: Vec<_> = files
        .filter_map(|file| file.ok()?.file_name().into_string().ok())
        .collect();
    names.sort();
    let mut symbols = String::new();
    for file in names {
        let text = read(&folder, &file)?;
        let symbol = file
            .strip_suffix(".svg")
            .zip(
                text.trim()
                    .strip_prefix("<svg xmlns=\"http://www.w3.org/2000/svg\""),
            )
            .and_then(|(name, rest)| Some((name, rest.strip_suffix("</svg>")?)))
            .ok_or(format!("icons/simple/{file} is not understood"))?;
        let _ = write!(
            symbols,
            "<symbol id=\"icon-{}\"{}</symbol>",
            symbol.0, symbol.1
        );
        known.push(format!("icons/simple/{file}"));
    }
    Ok(format!(
        "<svg class=\"filters\" width=\"0\" height=\"0\">{symbols}</svg>\n"
    ))
}

/// The end of the lines does not depend on the system: the engine would compute another SHA-256.
fn read(root: &Path, path: &str) -> Result<String> {
    let text = fs::read_to_string(root.join(path)).map_err(|error| format!("{path}: {error}"))?;
    Ok(text.replace("\r\n", "\n"))
}

fn attribute<'a>(line: &'a str, start: &str) -> Option<&'a str> {
    Some(line.trim().strip_prefix(start)?.split_once('"')?.0)
}

fn insert(page: &str, before: &str, text: &str) -> Result<String> {
    let place = page
        .find(before)
        .ok_or(format!("index.html: no {before}"))?;
    Ok(format!("{}{text}{}", &page[..place], &page[place..]))
}

fn fingerprint(text: &str) -> String {
    format!("sha256-{}", STANDARD.encode(Sha256::digest(text)))
}

/// The addresses in a style sheet start from its folder, and those of the page from the root.
fn style_sheet(text: &str, path: &str) -> Result<String> {
    if text.contains("@import") {
        return Err(format!("{path}: `@import` would ask for another file"));
    }
    Ok(format!(
        "\n/* {path} */\n{}",
        text.replace("url(\"../", "url(\"")
    ))
}

/// The scripts in the order in which an engine runs them: each one after those that it imports.
fn in_order(root: &Path, first: &str) -> Result<Vec<Script>> {
    fn visit(
        root: &Path,
        path: &str,
        seen: &mut Vec<String>,
        done: &mut Vec<Script>,
    ) -> Result<()> {
        if seen.iter().any(|known| known == path) {
            return Ok(());
        }
        seen.push(path.to_owned());
        let script = parse(&read(root, path)?, path)?;
        for import in &script.imports {
            visit(root, &import.from, seen, done)?;
        }
        done.push(script);
        Ok(())
    }
    let mut done = Vec::new();
    visit(root, first, &mut Vec::new(), &mut done)?;
    Ok(done)
}

fn parse(text: &str, path: &str) -> Result<Script> {
    let mut script = Script {
        path: path.to_owned(),
        imports: Vec::new(),
        exports: Vec::new(),
        body: String::new(),
    };
    for (index, line) in text.lines().enumerate() {
        let refused = || format!("{path}:{}: `{line}` is not understood", index + 1);
        if line.contains("import(") || line.contains("import.meta") {
            return Err(refused());
        } else if line.starts_with("import ") {
            script.imports.push(import(line, path).ok_or_else(refused)?);
        } else if let Some(rest) = line.strip_prefix("export ") {
            let (exports, rest) = export(rest).ok_or_else(refused)?;
            script.exports.extend(exports);
            script.body += rest;
        } else {
            script.body += line;
        }
        // The empty lines of the imports keep the number of each line.
        script.body.push('\n');
    }
    Ok(script)
}

/// Reads `import { a, b as c } from "./d.js";` or `import * as a from "./d.js";`.
fn import(line: &str, path: &str) -> Option<Import> {
    let (names, from) = line.strip_prefix("import ")?.split_once(" from \"")?;
    let from = from.strip_suffix("\";")?;
    let is_known = names.starts_with("* as ") || names.starts_with('{') && names.ends_with('}');
    let mut target = PathBuf::from(path);
    target.pop();
    for part in from.split('/') {
        match part {
            "." => {}
            ".." => {
                target.pop().then_some(())?;
            }
            name => target.push(name),
        }
    }
    let from = target.to_str()?.replace('\\', "/");
    is_known.then(|| Import {
        names: names.to_owned(),
        from,
    })
}

/// Reads what follows `export`, and returns what stays in the script. What can change later (`let`) is refused: the
/// other scripts would keep the first value.
fn export(rest: &str) -> Option<(Vec<Export>, &str)> {
    if let Some(names) = rest.strip_prefix("{ ") {
        let exports = names.strip_suffix(" };")?.split(", ").map(|name| Export {
            name: name.to_owned(),
            is_function: false,
        });
        return Some((exports.collect(), ""));
    }
    let kinds = [
        ("const ", false),
        ("class ", false),
        ("function ", true),
        ("function* ", true),
        ("async function ", true),
    ];
    let (name, is_function) = kinds
        .iter()
        .find_map(|(kind, is_function)| Some((rest.strip_prefix(kind)?, *is_function)))?;
    let is_part = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '$';
    let end = name.find(|c| !is_part(c))?;
    let export = Export {
        name: name[..end].to_owned(),
        is_function,
    };
    (end > 0).then_some((vec![export], rest))
}

/// Each script first says what it gives, then all of them run: like in the engine, two scripts can use the functions of
/// each other.
fn one_script(scripts: &[Script]) -> Result<String> {
    let known: HashMap<&str, (usize, &Script)> = scripts
        .iter()
        .enumerate()
        .map(|(index, script)| (script.path.as_str(), (index, script)))
        .collect();
    let mut text =
        format!("\n\"use strict\";\nconst {FILES} = {{}};\n(() => {{\nconst scripts = [\n");
    for (index, script) in scripts.iter().enumerate() {
        let path = &script.path;
        write!(
            text,
            "function* () {{\n// {path}\n{FILES}[\"{path}\"] = {{ "
        )
        .unwrap();
        for Export { name, .. } in &script.exports {
            write!(text, "get {name}() {{ return {name}; }}, ").unwrap();
        }
        text.push_str("};\nyield;\n");
        for Import { names, from } in &script.imports {
            let (place, other) = known[from.as_str()];
            let Some(space) = names.strip_prefix("* as ") else {
                for name in names.trim_matches(['{', '}', ' ']).split(", ") {
                    let name = name.split(" as ").next().unwrap_or_default();
                    let export = other.exports.iter().find(|export| export.name == name);
                    let export = export.ok_or(format!("{path}: {from} has no `{name}`"))?;
                    if place > index && !export.is_function {
                        return Err(format!("{path}: `{name}` of {from} does not exist yet"));
                    }
                }
                let names = names.replace(" as ", ": ");
                writeln!(text, "const {names} = {FILES}[\"{from}\"];").unwrap();
                continue;
            };
            writeln!(text, "const {space} = {FILES}[\"{from}\"];").unwrap();
        }
        writeln!(
            text,
            "{}}},",
            script.body.trim_matches('\n').to_owned() + "\n"
        )
        .unwrap();
    }
    text.push_str(
        "].map((script) => script());\n\
         for (const script of scripts) script.next();\n\
         for (const script of scripts) script.next();\n\
         })();\n",
    );
    Ok(text)
}
