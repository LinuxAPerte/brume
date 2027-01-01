//! The picture of a page that the user asks for.

use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};

use super::{protocol::call, view::View};
use crate::engine::view::Capture;

/// The engine draws nothing further, in the points of the screen.
const LONGEST: f64 = 16_384.0;

impl View {
    /// What the user sees, or the whole page.
    pub fn capture(&self, is_whole: bool, done: impl FnOnce(Option<Capture>) + 'static) {
        let page = self.raw().clone();
        let take = move |wanted: Value, is_cut: bool| {
            call(&page, "Page.captureScreenshot", &wanted, move |answer| {
                let png = answer["data"].as_str();
                let png = png.and_then(|data| STANDARD.decode(data).ok());
                done(png.map(|png| Capture { png, is_cut }));
            });
        };
        if !is_whole {
            return take(json!({ "format": "png" }), false);
        }
        call(
            self.raw(),
            "Page.getLayoutMetrics",
            &json!({}),
            move |sizes| {
                let number = |part: &str, name: &str| sizes[part][name].as_f64().unwrap_or(1.0);
                let points = number("layoutViewport", "clientWidth")
                    / number("cssLayoutViewport", "clientWidth").max(1.0);
                let longest = LONGEST / points.max(1.0);
                let [width, height] =
                    ["width", "height"].map(|name| number("cssContentSize", name));
                let clip = json!({
                    "x": 0, "y": 0, "scale": 1,
                    "width": width.min(longest), "height": height.min(longest),
                });
                let wanted =
                    json!({ "format": "png", "captureBeyondViewport": true, "clip": clip });
                take(wanted, width.max(height) > longest);
            },
        );
    }
}
