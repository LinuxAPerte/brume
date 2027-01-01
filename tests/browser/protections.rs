//! The switches of the protections, in the settings.

use serde_json::json;

use crate::{
    harness::profile::Profile,
    motion::IS_QUIET,
    settings_pages::{in_each_style, reach},
};

const NAMES: [(&str, &str); 4] = [
    ("block", "blocker"),
    ("hold", "holdTyped"),
    ("isolate", "isolateFiles"),
    ("forget", "forgetSites"),
];

/// What the page says of a protection: whether it is on, its words, and whether it is grey.
fn card(part: &str) -> String {
    format!(
        "(() => {{
            const card = document.querySelector('.settings-page [data-part={part}]');
            return [card.querySelector('[role=switch]').checked, card.classList.contains('is-off')].join();
        }})()"
    )
}

#[test]
fn each_protection_has_its_own_switch() {
    for settings in in_each_style(json!({})) {
        let profile = Profile::new("", settings);
        let browser = profile.start_with(&["--web"]);
        browser.run("settings");
        let interface = browser.interface();
        // The first page never says that everything is on when it is not.
        let summary =
            "document.querySelector('.settings-page [data-part=privacy] small').textContent";
        interface.until("document.querySelector('.settings-page [data-part=privacy] small')");
        let all_on = interface.eval(summary);
        for (_, setting) in NAMES {
            browser.set(setting, json!(false));
            interface.until(&format!("{summary} !== {all_on}"));
            browser.set(setting, json!(true));
            interface.until(&format!("{summary} === {all_on}"));
        }
        // The quick ones of the first page, then those of the page about privacy.
        for parts in [vec![0, 3], vec![0, 1, 2, 3]] {
            if parts.len() == 4 {
                interface.eval("FILES['settings.js'].openSection('privacy'); 0");
                interface.until("document.querySelector('.guards')");
            }
            reach(&interface, ".settings-page [data-part=forget]");
            interface
                .until("document.querySelector('.settings-page [data-part=forget] [role=switch]')");
            interface.until(IS_QUIET);
            for (part, setting) in parts.iter().map(|index| NAMES[*index]) {
                let switch = format!(".settings-page [data-part={part}] [role=switch]");
                reach(&interface, &switch);
                for is_on in [false, true] {
                    interface.click(&switch);
                    browser.until(&format!("S.settings.{setting} === {is_on}"));
                    interface.until(&format!("{} === '{is_on},{}'", card(part), !is_on));
                    // It is the only one that changed.
                    let others = NAMES.iter().filter(|(_, other)| *other != setting);
                    for (_, other) in others {
                        assert_eq!(browser.get(&format!("S.settings.{other}")), json!(true));
                    }
                }
            }
        }
        browser.close();
    }
}
