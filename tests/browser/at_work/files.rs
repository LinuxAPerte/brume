//! Files that the user gives to an online tool, and those that it gives back.

use std::{fs, time::Instant};

use serde_json::json;

use crate::{
    harness::{devtools::Page as View, profile::Profile, wait_until},
    sealed::{EMAIL, page, type_in},
    server::{Answer::*, Site, file},
};

const TOOL: &str = "<form onsubmit='return false'><input id=mail type=email><input id=file type=file multiple></form>
    <div id=place style='width:300px;height:100px;background:#cde'>Drop here</div><script>
    file.onchange = () => { for (const one of file.files) post('/upload?' + one.name, one) };
    place.ondragover = (event) => event.preventDefault();
    place.ondrop = (event) => {
      event.preventDefault();
      for (const one of event.dataTransfer.files) post('/dropped?' + one.name, one);
    };</script>";

/// What the user drops in the middle of an element.
fn drop_files(view: &View, selector: &str, files: &[&str]) {
    let place = view.eval(&format!(
        "(({{ x, y, width, height }}) => [x + width / 2, y + height / 2])(document.querySelector('{selector}').getBoundingClientRect())"
    ));
    for kind in ["dragEnter", "dragOver", "drop"] {
        view.call(
            "Input.dispatchDragEvent",
            json!({
                "type": kind, "x": place[0], "y": place[1],
                "data": { "items": [], "files": files, "dragOperationsMask": 1 },
            }),
        );
    }
}

/// Storage often belongs to another site than the tool. The fields of the page are watched meanwhile.
#[test]
fn a_big_file_reaches_the_storage_of_the_tool_whole() {
    let empty = Reply("204 No Content", "");
    let other = Site::start(&[("/upload", empty), ("/dropped", empty)]);
    let site = Site::start(&[("/", Page(page(&other, TOOL)))]);
    let profile = Profile::new("", json!({}));
    let folder = profile.data().with_file_name("given");
    fs::create_dir_all(&folder).unwrap();
    let small = folder.join("notes.txt");
    let big = folder.join("film.bin");
    let content: Vec<u8> = (0..60_000_000_u32)
        .map(|index| (index % 253) as u8)
        .collect();
    fs::write(&small, "Des notes, avec des accents : é à ü.").unwrap();
    fs::write(&big, &content).unwrap();

    let browser = profile.start_at(&site.url("/"));
    let view = browser.loaded(&site.url("/"));
    type_in(&view, "#mail", EMAIL);
    let input = view.call("Runtime.evaluate", json!({ "expression": "file" }));
    let start = Instant::now();
    view.call(
        "DOM.setFileInputFiles",
        json!({ "files": [small, big], "objectId": input["result"]["objectId"] }),
    );
    let whole = |path: &str| {
        let requests = other.requests().into_iter();
        let mut bodies = requests.filter(|request| request.path == path);
        bodies.next().map(|request| request.body)
    };
    wait_until("the small file", || whole("/upload?notes.txt").is_some());
    wait_until("the big file", || whole("/upload?film.bin").is_some());
    println!("60 MB sent in {:?}", start.elapsed());
    assert_eq!(
        whole("/upload?notes.txt").unwrap(),
        fs::read(&small).unwrap()
    );
    assert!(
        whole("/upload?film.bin").unwrap() == content,
        "every byte arrived"
    );
    assert_eq!(browser.get("S.page.sealed"), json!([]));

    drop_files(&view, "#place", &[small.to_str().unwrap()]);
    wait_until("the dropped file", || whole("/dropped?notes.txt").is_some());
    assert_eq!(
        whole("/dropped?notes.txt").unwrap(),
        fs::read(&small).unwrap()
    );
    // The tab still shows the tool, and not the file.
    assert_eq!(browser.get("S.page.url"), site.url("/"));
    browser.close_anyway();
}

#[test]
fn one_click_gives_several_files() {
    let site = Site::start(&[
        (
            "/",
            Page(
                "<title>T</title><button id=all onclick=\"for (const name of ['a', 'b', 'c']) {
                   const link = document.createElement('a');
                   link.href = '/' + name; link.download = name + '.bin'; link.click();
                 }\">x</button>",
            ),
        ),
        ("/a", File),
        ("/b", File),
        ("/c", File),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start_at(&site.url("/"));
    browser.loaded(&site.url("/")).click("#all");
    // The first one comes at once. A page that gives a burst of files needs an agreement.
    browser.until("S.question?.permission === 'downloads'");
    assert_eq!(browser.get("S.downloads.length"), 1);
    browser.send(
        "answer-permission",
        json!({ "id": browser.get("S.question.id"), "allow": true, "remember": false }),
    );
    browser.until("S.downloads.length === 3 && S.downloads.every(({ state }) => state === 'done')");
    let names = fs::read_dir(profile.downloads()).unwrap();
    let mut files: Vec<_> = names.map(|entry| entry.unwrap().path()).collect();
    files.sort();
    assert_eq!(files.len(), 3, "{files:?}");
    for path in files {
        assert_eq!(fs::read(path).unwrap(), file());
    }
    browser.close();
}

/// One white page, without a table of its parts: the engine finds them.
const PDF: &str = "%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj\n\
    3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 300 300]>>endobj\ntrailer<</Root 1 0 R>>\n%%EOF";

#[test]
fn a_pdf_is_read_in_its_tab() {
    let site = Site::start(&[
        ("/", Page("<title>T</title><a id=open href=/plan.pdf>x</a>")),
        (
            "/plan.pdf",
            Headed("", "Content-Type: application/pdf\r\n", PDF),
        ),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start_at(&site.url("/"));
    browser.loaded(&site.url("/")).click("#open");
    let view = browser.loaded(&site.url("/plan.pdf"));
    assert_eq!(view.eval("document.contentType"), "application/pdf");
    assert_eq!(
        view.eval("document.querySelector('embed').type"),
        "application/pdf"
    );
    assert_eq!(browser.get("S.downloads.length"), 0);
    // Its own page keeps nobody inside.
    browser.run("back");
    browser.loaded(&site.url("/"));
    browser.close();
}
