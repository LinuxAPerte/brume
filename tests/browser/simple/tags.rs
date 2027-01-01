//! The pictures of what opens for a group of tabs.

use serde_json::json;

use super::{fill, fold, with_scene};

#[test]
#[ignore = "only makes pictures"]
fn the_tags_as_they_are() {
    for style in ["cells", "simple"] {
        for layout in ["horizontal", "vertical"] {
            let settings = json!({ "theme": "dark", "style": style, "tabLayout": layout });
            with_scene(settings, |scene| {
                let interface = scene.browser.interface();
                fill(scene);
                fold(scene, &["À lire", "Maison"]);
                scene.show("courrier");
                let ask = |selector: &str| {
                    interface.eval(&format!(
                        "(() => {{
                            const one = document.querySelector('{selector}'), box = one.getBoundingClientRect();
                            const place = {{ clientX: box.x + 20, clientY: box.y + 10 }};
                            one.dispatchEvent(new MouseEvent('contextmenu', {{ bubbles: true, cancelable: true, ...place }}));
                        }})()"
                    ));
                };
                ask(".frame .group-head");
                interface.until("document.querySelector('.group-card')");
                scene.save(&format!("tag-{style}-{layout}"));
                interface.eval("document.querySelector('.backdrop').onpointerdown({}); 0");
                ask(".frame .group-tabs .tab");
                interface.until("document.querySelector('.menu-branch')");
                interface.eval("document.querySelector('.menu-branch button').click(); 0");
                scene.save(&format!("move-{style}-{layout}"));
            });
        }
    }
}

#[test]
#[ignore = "only makes pictures"]
fn the_protections_as_they_are() {
    for style in ["cells", "simple"] {
        for off in [
            json!({}),
            json!({ "holdTyped": false, "isolateFiles": false, "forgetSites": false }),
        ] {
            let mut settings = json!({ "theme": "dark", "style": style });
            let name = if off == json!({}) { "on" } else { "off" };
            settings
                .as_object_mut()
                .unwrap()
                .extend(off.as_object().unwrap().clone());
            with_scene(settings, |scene| {
                scene.browser.run("settings");
                let interface = scene.browser.interface();
                interface.until("document.querySelector('.settings-page.is-home')");
                scene.save(&format!("home-{style}-{name}"));
                interface.eval("FILES['settings.js'].openSection('privacy'); 0");
                interface.until("document.querySelector('.guards')");
                scene.save(&format!("guards-{style}-{name}"));
            });
        }
    }
}
