use super::*;

const LIST: &str = "! Title: Phishing URL Blocklist
[Adblock Plus 2.0]
bank-login.example.net
198.51.100.7
[::ffff:c633:6407]
github.io
www.dropbox.com
docs.google.com
fake.github.io
||docs.google.com/document/d/BAD/edit^$all
||docs.google.com/presentation/d/BAD/pub?start=false&amp;loop=false^$all
||accounts.google.com/ServiceLogin?continue=https://fake.example/^$all
||github.com/^$all
||bit.ly/3Y4MU7B^$all
||q-r.to/8E^$all
||pages.example.com/a/^$all
||sites.google.com/view/BAD^$all
not an address
";

const WORK: [&str; 32] = [
    "https://docs.google.com/document/d/1AbC-GOOD/edit",
    "https://docs.google.com/document/u/0/",
    "https://docs.google.com/spreadsheets/d/1AbC/edit#gid=0",
    "https://docs.google.com/presentation/d/BADLY/pub?start=false",
    "https://drive.google.com/drive/my-drive",
    "https://accounts.google.com/ServiceLogin?service=mail",
    "https://mail.google.com/mail/u/0/#inbox",
    "https://meet.google.com/abc-defg-hij",
    "https://calendar.google.com/calendar/u/0/r",
    "https://sites.google.com/view/our-team/home",
    "https://github.com/",
    "https://github.com/rust-lang/rust/issues",
    "https://rust-lang.github.io/book/",
    "https://gitlab.com/dashboard",
    "https://onedrive.live.com/edit?id=1",
    "https://contoso.sharepoint.com/sites/team",
    "https://login.microsoftonline.com/common/oauth2/v2.0/authorize?client_id=1",
    "https://outlook.office.com/mail/",
    "https://teams.microsoft.com/v2/",
    "https://forms.office.com/r/abc",
    "https://www.dropbox.com/home",
    "https://www.dropbox.com/scl/fi/abc/plan.pdf?rlkey=1&dl=0",
    "https://www.notion.so/team/Plan-0123",
    "https://team.notion.site/Plan-0123",
    "https://app.slack.com/client/T1/C1",
    "https://us02web.zoom.us/j/123456789",
    "https://team.atlassian.net/jira/boards/1",
    "https://trello.com/b/abc/plan",
    "https://www.figma.com/file/abc/Plan",
    "https://www.canva.com/design/abc/edit",
    "https://bit.ly/3y4mu7b",
    "https://wetransfer.com/downloads/abc",
];

fn on(list: Phishing) -> Phishing {
    Phishing {
        is_on: true,
        ..list
    }
}

fn stops(list: &Phishing, address: &str) -> bool {
    list.stops(&Url::parse(address).unwrap())
}

/// The list names pages of the biggest shared sites every day: the work of the others must go on.
#[test]
fn the_addresses_of_a_day_of_work_open() {
    let list = on(Phishing::read(LIST));
    for address in WORK {
        assert!(!stops(&list, address), "{address}");
    }
}

/// Every line of the list of CERT Polska is a whole site.
#[test]
fn a_site_written_as_a_rule_is_stopped_whole() {
    let list = "[Adblock Plus 2.0]\n! Title: CERT.PL's Warning List\n||fake-shop.example^$all\n||github.io^$all\n";
    let list = on(Phishing::read(list));
    for address in [
        "https://fake-shop.example/a?b",
        "http://www.fake-shop.example/",
    ] {
        assert!(stops(&list, address), "{address}");
    }
    for address in ["https://shop.example/", "https://rust-lang.github.io/book/"] {
        assert!(!stops(&list, address), "{address}");
    }
}

/// With the list of the day: `BRUME_PHISHING_FOLDER=… cargo test --release phishing -- --ignored --nocapture`.
#[test]
#[ignore = "needs a list that is not in the repository"]
fn the_real_list_leaves_work_alone() {
    let folder = std::env::var("BRUME_PHISHING_FOLDER").unwrap();
    let start = std::time::Instant::now();
    let list = on(Phishing::load(Path::new(&folder)));
    let time = start.elapsed();
    let pages: usize = list.pages.values().map(Vec::len).sum();
    let hosts = list.hosts.len();
    assert!(hosts > 0);
    for address in WORK {
        assert!(!stops(&list, address), "{address}");
    }
    let start = std::time::Instant::now();
    for _ in 0..100 {
        assert_eq!(
            WORK.iter().filter(|address| stops(&list, address)).count(),
            0
        );
    }
    let one = start.elapsed() / 100 / WORK.len() as u32;
    println!("{hosts} hosts and {pages} pages read in {time:?}, one address compared in {one:?}");
}

#[test]
fn a_named_page_is_stopped_and_not_its_neighbours() {
    let list = on(Phishing::read(LIST));
    for address in [
        "https://bank-login.example.net/",
        "http://a.bank-login.example.net/login?x=1",
        "https://BANK-login.example.net./",
        "https://bank-login.example.net:8443/a",
        "http://198.51.100.7/a",
        "http://[::ffff:c633:6407]/a",
        "https://fake.github.io/login",
        "https://docs.google.com/document/d/BAD/edit",
        "https://docs.google.com/document/d/BAD/edit?usp=sharing#top",
        "https://docs.google.com/presentation/d/BAD/pub?start=false&loop=false&delay=3",
        "https://accounts.google.com/ServiceLogin?continue=https://fake.example/",
        "https://bit.ly/3Y4MU7B",
        "https://q-r.to/8E",
        "https://pages.example.com/a/b",
    ] {
        assert!(stops(&list, address), "{address}");
    }
    for address in [
        "https://example.net/",
        "https://not-bank-login.example.net/",
        "http://8.198.51.100.7.example/",
        "https://docs.google.com/document/d/BAD2/edit",
        "https://docs.google.com/document/d/BAD/edition",
        "https://docs.google.com/presentation/d/BAD/pub?start=true",
        "https://q-r.to/8e",
        "https://q-r.to/8E9",
        "https://pages.example.com/ab",
        "data:text/html,bank-login.example.net",
    ] {
        assert!(!stops(&list, address), "{address}");
    }
}

#[test]
fn the_user_opens_one_page_and_not_the_others() {
    let mut list = on(Phishing::read(LIST));
    let page = Url::parse("https://docs.google.com/document/d/BAD/edit").unwrap();
    list.accept(&page);
    assert!(!list.stops(&page));
    assert!(stops(&list, "https://sites.google.com/view/BAD"));
    // A newer list does not ask again.
    list.replace(Phishing::read(LIST));
    assert!(!list.stops(&page));
    assert!(stops(&list, "https://sites.google.com/view/BAD"));
    list.is_on = false;
    assert!(!stops(&list, "https://sites.google.com/view/BAD"));
}

/// What is not read as an address must give what the reading would have given.
#[test]
fn a_plain_address_is_read_the_same_way() {
    let long = format!("{}.example", "a".repeat(80));
    let plain = [
        "bank.example",
        "a-b.c_d.example",
        "-a.b-.example",
        "a.b--c.example",
        "1.2.3.x4",
        "0x7f.1.example",
        &long,
        "bank.example/",
        "bank.example//A/b_c-d.html",
        "bank.example/a./b..c/",
        "bank.example/?",
        "bank.example/a?b=C&d=e/f?g",
    ];
    for address in plain {
        let read = parts(&format!("https://{address}")).unwrap();
        assert_eq!(plain_parts(address), Some((&*read.0, &*read.1)));
    }
    let others = [
        "",
        "localhost",
        "Bank.example",
        "a..example",
        ".a.example",
        "a.example.",
        "198.51.100.7",
        "1.0x7f",
        "a.7",
        "xn--e1afmkfd.example",
        "a.xn--p1ai",
        "é.example",
        "a.example:80",
        "a%2e.example",
        "u@a.example/b",
        "a.example?b=c",
        "a.example/b/../c",
        "a.example/./b",
        "a.example/%2e%2e/c",
        "a.example/b#c",
        "a.example/b\\c",
        "a.example/é",
        "a.example/b?c='d'",
    ];
    for address in others {
        assert_eq!(plain_parts(address), None, "{address}");
    }
}
