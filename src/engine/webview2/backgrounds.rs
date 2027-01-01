//! Asks the background code of each extension for a sign of life. It sleeps most of the time, and only the one that runs is
//! asked.

use std::rc::Rc;

use serde_json::json;
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2;

use super::{
    protocol::{call, call_attached},
    view::View,
};

/// The identifier of an extension, and whether it answered or was only asked.
type Heard = Rc<dyn Fn(&str, bool)>;

impl View {
    pub fn ask_backgrounds(&self, heard: impl Fn(&str, bool) + 'static) {
        let (page, heard): (_, Heard) = (self.raw().clone(), Rc::new(heard));
        call(self.raw(), "Target.getTargets", &json!({}), move |answer| {
            let targets = answer["targetInfos"].as_array().into_iter().flatten();
            for target in targets.filter(|target| target["type"] == "service_worker") {
                let address = target["url"].as_str().unwrap_or_default();
                let inside = address.strip_prefix("chrome-extension://");
                if let Some((id, _)) = inside.and_then(|inside| inside.split_once('/'))
                    && let Some(target) = target["targetId"].as_str()
                {
                    ask(&page, target, id.to_owned(), heard.clone());
                }
            }
        });
    }
}

fn ask(page: &ICoreWebView2, target: &str, id: String, heard: Heard) {
    let chosen = json!({ "targetId": target, "flatten": true });
    let asked = page.clone();
    call(page, "Target.attachToTarget", &chosen, move |answer| {
        let Some(session) = answer["sessionId"].as_str() else {
            return;
        };
        heard(&id, false);
        let ended = json!({ "sessionId": session });
        let question = json!({ "expression": "1" });
        let page = asked.clone();
        let _ = call_attached(&asked, session, "Runtime.evaluate", &question, move |_| {
            heard(&id, true);
            call(&page, "Target.detachFromTarget", &ended, |_| {});
        });
    });
}
