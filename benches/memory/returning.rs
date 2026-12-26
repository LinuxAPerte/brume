//! Measures how long a hidden page takes to come back, with and without the network.

use std::{
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};

use serde_json::Value;

use super::{
    browsers::{Browser, Session, tabs::Look, wait_for},
    local::{FRONT, Site},
    record::summary,
};

/// One light site, one of middle size and one heavy.
const SITES: [&str; 3] = [
    "https://en.wikipedia.org/wiki/Web_browser",
    "https://github.com/servo/servo",
    "https://www.bbc.com/news",
];
/// Pixels above the window, then the words nearest to its middle and their distance from the top.
const PLACE: &str = "(() => {
  for (let gap = 0; gap < 300; gap += 10) for (const top of [400 + gap, 400 - gap]) {
    const words = document.elementFromPoint(500, top)?.textContent.trim() ?? '';
    if (words.length > 5 && words.length < 400)
      return JSON.stringify([Math.round(scrollY), top, words.slice(0, 60)]);
  }
  return JSON.stringify([Math.round(scrollY), 0, '']);
})()";
/// Points of the window that a page fills at least.
const SMALLEST_AREA: usize = 1000;
/// Time left to a page to be complete, before it is looked at.
const SETTLED: Duration = Duration::from_secs(6);

#[derive(Default)]
pub struct Returns {
    times: Mutex<Vec<Time>>,
    /// Only one browser comes back to a page at a time: nothing else disturbs it.
    turn: Mutex<()>,
}

struct Time {
    browser: String,
    page: String,
    was_alive: bool,
    image: Option<f64>,
    usable: Option<f64>,
}

impl Returns {
    pub fn measure(&self, browser: &Browser, hidden: Duration) {
        let (site, lost) = (Site::serve(&[]), Site::serve(&[]));
        let front = site.page("front");
        let session = browser.start(Some(&front), true);
        session.resize();
        wait_for("the page in front is shown", || {
            session.run_in(&front, "document.readyState")
        });
        thread::sleep(SETTLED);
        let area = wait_for("the page in front is seen", || {
            let area = session.picture()?.points_in(FRONT);
            (area.len() > SMALLEST_AREA).then_some(area)
        });

        let mut pages = vec![("local page".to_owned(), site.page("page"))];
        pages.extend(SITES.map(|address| (address.to_owned(), address.to_owned())));
        pages.push(("local page, server stopped".to_owned(), lost.page("page")));
        let looks: Vec<_> = pages
            .iter()
            .map(|(_, address)| look(&session, address, &area))
            .collect();
        session.show_tab(1);
        let left = Instant::now();
        thread::sleep(hidden);

        let turn = self.turn.lock().unwrap_or_else(|error| error.into_inner());
        let mut server = Some(lost);
        for (index, ((page, address), look)) in pages.iter().zip(looks).enumerate() {
            if index + 1 == pages.len() {
                server.take().expect("it runs until now").stop();
            }
            let was_alive = session.pages().contains(address);
            let time = session.return_to(index as u16 + 2, address, &look);
            println!(
                "{}, {page}: hidden {} s, {}, image {}, usable {}",
                browser.name,
                left.elapsed().as_secs(),
                if was_alive { "alive" } else { "closed" },
                written(time.image),
                written(time.usable),
            );
            self.times.lock().unwrap().push(Time {
                browser: browser.name.clone(),
                page: page.clone(),
                was_alive,
                image: time.image,
                usable: time.usable,
            });
            session.show_tab(1);
            thread::sleep(Duration::from_secs(2));
        }
        drop(turn);
        session.close();
    }

    pub fn report(&self, browsers: &[&str]) {
        let times = self.times.lock().unwrap();
        let mut pages: Vec<&str> = Vec::new();
        for time in times.iter() {
            if !pages.contains(&time.page.as_str()) {
                pages.push(&time.page);
            }
        }
        for (title, value) in [
            (
                "Image of the page",
                (|time| time.image) as fn(&Time) -> Option<f64>,
            ),
            ("Usable page", |time| time.usable),
        ] {
            if pages.is_empty() {
                return;
            }
            println!("\n| {title}, ms | {} |", browsers.join(" | "));
            println!("| --- |{}", " --- |".repeat(browsers.len()));
            for page in &pages {
                let cells = browsers.iter().map(|browser| {
                    let of_this = |time: &&Time| time.browser == *browser && time.page == *page;
                    let all: Vec<_> = times.iter().filter(of_this).collect();
                    let came: Vec<_> = all.iter().filter_map(|time| value(time)).collect();
                    let alive = all.iter().filter(|time| time.was_alive).count();
                    let (count, total) = (came.len(), all.len());
                    let summary = summary(came);
                    format!("{summary}, came {count} of {total}, alive {alive} of {total}")
                });
                println!("| {page} | {} |", cells.collect::<Vec<_>>().join(" | "));
            }
        }
    }
}

/// Opens a page, moves down in it, and keeps what the window shows.
fn look(session: &Session, address: &str, area: &[usize]) -> Look {
    session.open(address);
    wait_for("the page is there", || {
        let state = session.run_in(address, "document.readyState")?;
        (state != "loading").then_some(())
    });
    thread::sleep(SETTLED);
    session.run_in(address, "scrollTo({ top: 800, behavior: 'instant' }), ''");
    thread::sleep(Duration::from_secs(2));
    let place = session.run_in(address, PLACE).expect("the page answers");
    let place: Value = serde_json::from_str(&place).expect("the page tells its place");
    let picture = session.picture().expect("the window is drawn");
    let (common, marks) = picture.content(area, FRONT);
    println!("{address}: {marks} marks on {} points, {place}", area.len());
    Look {
        area: area.to_vec(),
        front: FRONT,
        common,
        marks,
        scroll: place[0].as_u64().unwrap_or_default() as u32,
        top: place[1].as_u64().unwrap_or_default() as u32,
        words: place[2].as_str().unwrap_or_default().to_owned(),
    }
}

fn written(time: Option<f64>) -> String {
    time.map_or_else(|| "never".to_owned(), |time| format!("{time:.0} ms"))
}
