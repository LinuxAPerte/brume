//! Easy reading: Brume draws the article itself. The page stays behind, and nothing that it wrote can act.

use serde_json::json;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_ESCAPE, VK_F8};

use crate::{
    harness::{Browser, devtools::Page, profile::Profile},
    sealed::{EMAIL, received, type_in},
    server::{Answer, Site},
    settings_pages::in_each_style,
};

const PARAGRAPH: &str = "Each autumn, a hundred people come back to measure the forest. They arrive before the day, in small \
    groups, with a tape and a notebook, and they always start with the same beech. ";
const SVG: &str = "<svg xmlns='http://www.w3.org/2000/svg' width='600' height='300'><rect width='600' height='300'/></svg>";

fn article() -> String {
    let text = PARAGRAPH.repeat(3);
    format!(
        "<title>Trees</title><nav><a href='/menu'>Menu</a></nav><article><h1>Trees</h1>
         <p>{text}<a href='/two'>the second page</a> <a href='javascript:document.title=`hurt`'>trap</a></p>
         <p onclick='document.title=`hurt`'>{text}<strong>bold</strong><script>document.title = 'Trees'</script></p>
         <img src='/photo.svg' width='600' height='300' alt='A valley'>
         <ol><li>a tape</li><li>a notebook</li></ol>
         <p>{text}&lt;img src=x onerror=document.title='hurt'&gt;</p></article><textarea>started</textarea>
         <p id='count'>0</p><script>setInterval(() => count.textContent++, 50)</script>"
    )
}

fn site() -> Site {
    let page = Box::leak(article().into_boxed_str());
    Site::start(&[
        ("/article", Answer::Page(page)),
        ("/two", Answer::Page("<title>Two</title>two")),
        (
            "/short",
            Answer::Page("<title>Short</title><p>A few words only.</p>"),
        ),
        (
            "/photo.svg",
            Answer::Reply("200 OK\r\nContent-Type: image/svg+xml", SVG),
        ),
    ])
}

fn read<'a>(browser: &'a Browser) -> Page<'a> {
    browser.until("S.page?.readable");
    let interface = browser.interface();
    interface.click("#reading-button");
    browser.until("S.page.reading && S.reading");
    interface.until("document.querySelector('.reading h1')");
    interface
}

#[test]
fn an_article_is_drawn_without_anything_that_acts() {
    let site = site();
    for settings in in_each_style(json!({ "language": "english" })) {
        let profile = Profile::new("", settings);
        let browser = profile.start();
        let page = browser.open(&site.url("/article"));
        page.click("textarea");
        page.type_text(" and more");
        let asked = site.count("/photo.svg");
        let interface = read(&browser);
        assert_eq!(
            interface.eval("document.querySelector('.reading h1').innerText"),
            "Trees"
        );
        let text = interface.eval("document.querySelector('.reading article').innerText");
        let text = text.as_str().unwrap();
        assert!(
            text.contains("<img src=x onerror="),
            "what looks like code is a text"
        );
        assert!(!text.contains("Menu") && text.contains("minute"));
        assert_eq!(
            interface.eval("document.querySelectorAll('.reading ol li').length"),
            2
        );
        // One link of the Web. The other one is only words.
        assert_eq!(
            interface.eval("document.querySelectorAll('.reading [role=link]').length"),
            1
        );
        assert_eq!(
            interface
                .eval("document.querySelectorAll('.reading :is(a, script, iframe, form)').length"),
            0
        );

        // The letters and the paper.
        let size = "parseFloat(getComputedStyle(document.querySelector('.reading p')).fontSize)";
        let before = interface.eval(size).as_f64().unwrap();
        browser.run("zoom-in");
        browser.until("S.settings.readerSize === 'large' && S.page.zoom === 100");
        interface.until(&format!("{size} > {before}"));
        interface.click(".reading-tones .is-sepia");
        interface.until("getComputedStyle(document.querySelector('.reading')).backgroundColor === 'rgb(246, 239, 226)'");

        // The page is as it was, with what was written there.
        interface.click("#reading-close");
        browser.until("!S.page.reading && S.reading === null && S.page.readable");
        assert_eq!(
            site.count("/photo.svg"),
            asked,
            "the site is not asked for its pictures again"
        );
        assert_eq!(
            page.eval("document.querySelector('textarea').value.includes('more')"),
            true
        );
        assert_eq!(page.eval("document.title"), "Trees");

        let interface = read(&browser);
        interface.click(".reading [role=link]");
        browser.until("S.page?.url?.endsWith('/two') && !S.page.reading && !S.page.readable");
        browser.close();
    }
}

/// The site draws the pictures of another one itself: the page shows them, and their address never left.
const PAINTER: &str = "onfetch = (event) => {
  if (!event.request.url.includes('/picture')) return;
  const canvas = new OffscreenCanvas(600, 300);
  canvas.getContext('2d').fillRect(0, 0, 600, 300);
  event.respondWith(canvas.convertToBlob().then((picture) => new Response(picture)));
};";

/// A page writes what is typed in the address of a picture and of a style: reading must not carry it out.
#[test]
fn reading_takes_no_typed_text_out() {
    let other = Site::start(&[]);
    let there = other.url_of("localhost", "");
    let html = format!(
        "{}<input id=field type=email><script>field.oninput = ({{ target }}) => {{
           // As in `sealed.rs`: a first piece of an address names nobody.
           if (!target.value.includes('@') || target.value.length < 14) return;
           const text = encodeURIComponent(target.value);
           const add = (tag, name, address) => {{
             const one = document.createElement(tag);
             one[name] = address;
             one.width = 600;
             one.height = 300;
             if (tag === 'link') one.rel = 'stylesheet';
             document.querySelector('article p').after(one);
           }};
           add('img', 'src', `{there}/picture?${{text}}`);
           add('link', 'href', `{there}/style?${{text}}`);
           document.title = text;
         }}</script>",
        article()
    );
    let page: &'static str = Box::leak(html.into_boxed_str());
    let site = Site::start(&[
        ("/article", Answer::Page(page)),
        ("/painter.js", Answer::Script(PAINTER)),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let view = browser.open(&site.url("/article"));
    view.eval("navigator.serviceWorker.register('/painter.js').then(() => navigator.serviceWorker.ready).then(() => 1)");
    view.eval("location.reload()");
    view.until("navigator.serviceWorker.controller !== null && document.readyState === 'complete'");
    browser.until("S.page?.readable");
    type_in(&view, "#field", EMAIL);
    view.until("document.title.length > 15");
    std::thread::sleep(std::time::Duration::from_secs(1));
    assert_eq!(received(&other), [""; 0], "the page is held");
    let interface = read(&browser);
    interface.until("document.querySelector('.reading-picture img')?.naturalWidth === 600");
    std::thread::sleep(std::time::Duration::from_secs(3));
    assert_eq!(received(&other), [""; 0]);
}

#[test]
fn the_keyboard_is_enough() {
    let site = site();
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let page = browser.open(&site.url("/article"));
    browser.until("S.page?.readable");
    page.click("h1");
    browser.press(&[], VK_F8, "S.page.reading");
    let interface = browser.interface();
    interface.until("document.activeElement.className === 'reading-page'");
    browser.press(&[], VK_ESCAPE, "!S.page.reading");
    page.until("document.hasFocus()");
    browser.close();
}

#[test]
fn the_button_is_only_there_for_an_article() {
    let site = site();
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    browser.open(&site.url("/article"));
    browser.until("S.page?.readable");
    browser.open(&site.url("/short"));
    std::thread::sleep(std::time::Duration::from_secs(1));
    assert_eq!(browser.get("S.page.readable"), false);
    let interface = browser.interface();
    assert_eq!(
        interface.eval("document.querySelector('#reading-button') === null"),
        true
    );
    browser.run("read");
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert_eq!(browser.get("S.page.reading"), false);
    browser.close();
}

/// The message of a click comes to the blocker, and the engine would give this click to the next page that it asks.
#[test]
fn an_article_does_not_receive_the_click_that_led_to_it() {
    let text = PARAGRAPH.repeat(9);
    let page =
        Box::leak(format!("<title>Trees</title><article><p>{text}</p></article>").into_boxed_str());
    let form = "<title>Form</title><form action=/article><input name=word><button id=send>x</button></form>";
    let site = Site::start(&[("/", Answer::Page(form)), ("/article", Answer::Page(page))]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let page = browser.open(&site.url("/"));
    page.click("input");
    page.type_text("trees");
    page.click("#send");
    browser.until("S.page.title === 'Trees' && S.page.readable");
    let page = browser.page(&site.url("/article?word=trees"));
    assert_eq!(page.eval("navigator.userActivation.isActive"), false);
}

/// A message that comes while an article is read is above the tools, which stay in reach.
#[test]
fn a_message_leaves_the_tools_of_the_article_in_reach() {
    let site = site();
    for settings in in_each_style(json!({})) {
        let profile = Profile::new("", settings);
        let browser = profile.start();
        browser.open(&site.url("/two"));
        browser.open_tab(&site.url("/article"));
        let interface = read(&browser);
        let again = json!({ "input": site.url("/two"), "newTab": true, "background": true });
        browser.send("navigate", again);
        interface.until("document.querySelector('.toast:not(.is-docked)')");
        interface.until(
            "document.querySelector('.toast').getBoundingClientRect().bottom <= document.querySelector('.reading-tools').getBoundingClientRect().top",
        );
        browser.close();
    }
}
