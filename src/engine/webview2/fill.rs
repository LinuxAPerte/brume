//! Writes a saved login in a page. The script runs in an isolated world of the main frame, and this world
//! disappears with the page: a page that opens meanwhile receives nothing.

use serde_json::json;

use super::{protocol::call, view::View};
use crate::engine::fill::{Filling, Outcome, SCRIPT};

impl View {
    /// Fills the form of the page, if it has exactly the origin of the login.
    pub fn fill(&self, filling: Filling, done: impl FnOnce(Outcome) + 'static) {
        let page = self.raw().clone();
        call(
            &page.clone(),
            "Page.getFrameTree",
            &json!({}),
            move |tree| {
                let frame = &tree["frameTree"]["frame"];
                if frame["securityOrigin"] != filling.origin {
                    return done(Outcome::OtherSite);
                }
                let world = json!({ "frameId": frame["id"], "worldName": "brume-fill" });
                call(
                    &page.clone(),
                    "Page.createIsolatedWorld",
                    &world,
                    move |world| {
                        let arguments = [
                            filling.origin.as_str(),
                            &filling.username,
                            filling.password.text(),
                        ];
                        let run = json!({
                            "functionDeclaration": SCRIPT,
                            "executionContextId": world["executionContextId"],
                            "arguments": arguments.map(|value| json!({ "value": value })),
                            "returnByValue": true,
                        });
                        call(&page, "Runtime.callFunctionOn", &run, move |answer| {
                            done(Outcome::read(&answer["result"]["value"]));
                        });
                    },
                );
            },
        );
    }
}
