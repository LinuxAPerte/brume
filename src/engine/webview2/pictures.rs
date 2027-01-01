//! Gives the pictures that a page shows, as the engine keeps them: the site is not asked again.

use std::collections::{HashMap, VecDeque};

use serde_json::{Value, json};
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2;

use super::{protocol::call, view::View};
use crate::engine::view::Picture;

/// In letters of base64. A larger one stays out.
const MAX_SIZE: usize = 16_000_000;

struct Search {
    page: ICoreWebView2,
    frame: Value,
    kinds: HashMap<String, String>,
    addresses: VecDeque<String>,
    found: Vec<Option<Picture>>,
}

impl View {
    /// `done` receives one answer for each address, in the same order.
    pub fn pictures(
        &self,
        addresses: Vec<String>,
        done: impl FnOnce(Vec<Option<Picture>>) + 'static,
    ) {
        let page = self.raw().clone();
        call(&page.clone(), "Page.enable", &json!({}), move |_| {
            let tree = page.clone();
            call(&tree, "Page.getResourceTree", &json!({}), move |answer| {
                let tree = &answer["frameTree"];
                let resources = tree["resources"].as_array().into_iter().flatten();
                let kinds = resources.filter_map(|resource| {
                    let text = |name: &str| resource[name].as_str().map(str::to_owned);
                    Some((text("url")?, text("mimeType")?))
                });
                next(
                    Search {
                        page,
                        frame: tree["frame"]["id"].clone(),
                        kinds: kinds.collect(),
                        addresses: addresses.into(),
                        found: Vec::new(),
                    },
                    done,
                );
            });
        });
    }
}

fn next(mut search: Search, done: impl FnOnce(Vec<Option<Picture>>) + 'static) {
    let Some(address) = search.addresses.pop_front() else {
        call(&search.page, "Page.disable", &json!({}), |_| {});
        return done(search.found);
    };
    let wanted = json!({ "frameId": search.frame, "url": address });
    let page = search.page.clone();
    call(&page, "Page.getResourceContent", &wanted, move |answer| {
        let content = answer["content"].as_str();
        let content =
            content.filter(|text| answer["base64Encoded"] == true && text.len() < MAX_SIZE);
        search.found.push(
            content
                .zip(search.kinds.get(&address))
                .map(|(content, kind)| Picture {
                    kind: kind.clone(),
                    content: content.to_owned(),
                }),
        );
        next(search, done);
    });
}
