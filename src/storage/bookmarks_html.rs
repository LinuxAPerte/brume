//! The HTML bookmark file understood by every browser.

use std::{fmt::Write, io};

use super::{
    bookmarks::Bookmark,
    limits::{self, Budget},
};

/// Bytes where the end of a title is looked for. Without this, titles without an end would make the reading of
/// a large file endless.
const LONGEST_TITLE: usize = 4096;

const HEADER: &str = "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n\
<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n\
<TITLE>Bookmarks</TITLE>\n<H1>Bookmarks</H1>\n";

#[derive(Default)]
struct Folder<'a> {
    name: &'a str,
    folders: Vec<Folder<'a>>,
    items: Vec<&'a Bookmark>,
}

pub fn export(bookmarks: &[Bookmark]) -> String {
    let mut root = Folder::default();
    for bookmark in bookmarks {
        let mut folder = &mut root;
        for name in bookmark.folder.split('/').filter(|name| !name.is_empty()) {
            let index = folder
                .folders
                .iter()
                .position(|f| f.name == name)
                .unwrap_or_else(|| {
                    folder.folders.push(Folder {
                        name,
                        ..Default::default()
                    });
                    folder.folders.len() - 1
                });
            folder = &mut folder.folders[index];
        }
        folder.items.push(bookmark);
    }
    let mut html = HEADER.to_owned();
    write_folder(&mut html, &root, 0);
    html
}

fn write_folder(html: &mut String, folder: &Folder, depth: usize) {
    let indent = "    ".repeat(depth);
    let _ = writeln!(html, "{indent}<DL><p>");
    for child in &folder.folders {
        let _ = writeln!(html, "{indent}    <DT><H3>{}</H3>", escape(child.name));
        write_folder(html, child, depth + 1);
    }
    for item in &folder.items {
        let (url, title) = (escape(&item.url), escape(&item.title));
        let _ = writeln!(html, "{indent}    <DT><A HREF=\"{url}\">{title}</A>");
    }
    let _ = writeln!(html, "{indent}</DL><p>");
}

/// Reads the links and their folders. Anything else in the file is ignored. Fails if it gives too much.
pub fn import(html: &str) -> io::Result<Vec<Bookmark>> {
    let lower = html.to_ascii_lowercase();
    let text_until = |start: usize, end: &str| {
        let near = &lower[start..lower.floor_char_boundary(start + LONGEST_TITLE)];
        // A longer title is cut there, and one without an end stops at the next tag.
        let length = near.find(end).or_else(|| near.find('<'));
        let length = length.unwrap_or(near.len());
        unescape(&html[start..start + length])
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    let (mut found, mut budget) = (Vec::new(), Budget::default());
    // The path of the current folder, and its length before each open list.
    let (mut folder, mut lists) = (String::new(), Vec::new());
    let mut title: Option<String> = None;
    let mut position = 0;
    while let Some(start) = html[position..]
        .find('<')
        .map(|offset| position + offset + 1)
    {
        let Some(end) = html[start..].find('>').map(|offset| start + offset) else {
            break;
        };
        position = end + 1;
        match lower[start..end]
            .split(char::is_whitespace)
            .next()
            .unwrap_or_default()
        {
            "dl" => {
                lists.push(folder.len());
                if let Some(title) = title.take() {
                    folder = limits::subfolder(&folder, &title);
                }
            }
            "/dl" => folder.truncate(lists.pop().unwrap_or(0)),
            "h3" => title = Some(text_until(position, "</h3")),
            "a" => {
                let url = attribute(&html[start..end], &lower[start..end], "href");
                if let Some(url) = url.filter(|url| url.len() <= limits::ADDRESS) {
                    let title = limits::name(&text_until(position, "</a")).to_owned();
                    let texts = [title.len(), url.len(), folder.len()];
                    let bookmark = Bookmark {
                        id: 0,
                        title,
                        url,
                        folder: folder.clone(),
                    };
                    found.push(budget.keep(bookmark, &texts)?);
                }
            }
            _ => {}
        }
    }
    Ok(found)
}

fn attribute(tag: &str, lower: &str, name: &str) -> Option<String> {
    let start = lower.find(&format!("{name}=\""))? + name.len() + 2;
    let length = tag[start..].find('"')?;
    Some(unescape(&tag[start..start + length]))
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn unescape(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bookmark(title: &str, url: &str, folder: &str) -> Bookmark {
        Bookmark {
            id: 0,
            title: title.into(),
            url: url.into(),
            folder: folder.into(),
        }
    }

    #[test]
    fn export_then_import_gives_the_same_bookmarks() {
        let bookmarks = [
            bookmark("Deep & <b>", "https://example.com/?a=1&b=\"2\"", "One/Two"),
            bookmark("In one", "https://example.com/1", "One"),
            bookmark("Été", "https://example.org/", ""),
        ];
        assert_eq!(import(&export(&bookmarks)).unwrap(), bookmarks);
    }

    #[test]
    fn reads_files_of_other_browsers() {
        let html = "<!DOCTYPE NETSCAPE-Bookmark-file-1><H1>Bookmarks</H1>\n<DL><p>\n\
            <DT><H3 ADD_DATE=\"1\" PERSONAL_TOOLBAR_FOLDER=\"true\">Bar</H3>\n<DL><p>\n\
            <DT><A HREF=\"https://a.example/\" ADD_DATE=\"2\" ICON=\"data:image/png;base64,AA==\">A\n a</A>\n\
            </DL><p>\n<dt><a href=\"https://b.example/\">B</a>\n</DL><p>";
        assert_eq!(
            import(html).unwrap(),
            [
                bookmark("A a", "https://a.example/", "Bar"),
                bookmark("B", "https://b.example/", "")
            ]
        );
    }

    #[test]
    fn survives_broken_files() {
        for html in [
            "",
            "<",
            "<a href=",
            "<A HREF=\"x",
            "</DL></DL><H3>é",
            "<h3>a<dl><a href=\"\">",
        ] {
            import(html).unwrap();
        }
    }

    #[test]
    fn a_small_file_does_not_give_a_lot() {
        let link = "<A HREF=\"http://a.test/\">a</A>";
        let long = "x".repeat(300_000);
        let html = format!("<DT><H3>{long}</H3><DL>{}</DL>{link}", link.repeat(5000));
        let found = import(&html).unwrap();
        assert_eq!(found.len(), 5001);
        assert!(found.iter().map(|one| one.folder.len()).sum::<usize>() < 5000 * 600);
        assert_eq!(found[5000].folder, "");

        // Folders in folders: each bookmark repeats their names.
        let folder = format!("<DT><H3>{}</H3><DL>", "x".repeat(200));
        let html = format!("{}{}", folder.repeat(100), link.repeat(50_000));
        let found = import(&html).unwrap();
        assert!(found.iter().all(|one| one.folder.len() == 4 * 200 + 3));
        assert!(import(&format!("{html}{}", link.repeat(150_000))).is_err());
    }

    #[test]
    fn a_very_long_title_is_cut() {
        let long = "x".repeat(10_000);
        for html in [
            format!("<A HREF=\"http://a.test/\">{long}</A>"),
            format!("<A HREF=\"http://a.test/\">{long}"),
        ] {
            assert_eq!(import(&html).unwrap()[0].title, limits::name(&long));
        }
        assert_eq!(
            import("<A HREF=\"http://a.test/\">a<BR>").unwrap()[0].title,
            "a"
        );
    }

    #[test]
    fn titles_without_an_end_are_read_quickly() {
        let start = std::time::Instant::now();
        let found = import(&"<A HREF=\"x\">".repeat(300_000)).unwrap();
        assert_eq!(found.len(), 300_000);
        assert!(start.elapsed().as_secs() < 60, "{:?}", start.elapsed());
    }
}
