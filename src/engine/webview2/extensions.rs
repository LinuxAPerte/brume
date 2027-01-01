//! The extensions of a profile. Turning one off keeps its settings, removing it erases them.

use serde_json::json;
use webview2_com::{
    AddScriptToExecuteOnDocumentCreatedCompletedHandler, BrowserExtensionEnableCompletedHandler,
    BrowserExtensionRemoveCompletedHandler,
    Microsoft::Web::WebView2::Win32::{
        ICoreWebView2_13, ICoreWebView2BrowserExtension, ICoreWebView2Profile7,
    },
    ProfileGetBrowserExtensionsCompletedHandler,
};
use windows::core::{Error, HSTRING, Interface, Result};

use super::{protocol::call, view::View};

/// The small window of an extension: the size that its content asks for, as soon as it is not `former` any more, and the
/// number that extensions give to its view.
const MEASURE: &str = r#"(former) => new Promise((done) => {
  const { body, documentElement: root } = document;
  if (!body) return done(null);
  const own = chrome.tabs?.getCurrent().then((tab) => tab?.id, () => null);
  const measure = async () => {
    const { width, height } = root.style;
    Object.assign(root.style, { width: "fit-content", height: "fit-content" });
    const box = root.getBoundingClientRect();
    Object.assign(root.style, { width, height });
    return [Math.ceil(box.width), Math.ceil(box.height), await own];
  };
  if (!former) return done(measure());
  const watch = new ResizeObserver(async () => {
    const size = await measure();
    if (String(size.slice(0, 2)) === String(former)) return;
    watch.disconnect();
    done(size);
  });
  watch.observe(body);
})"#;

impl View {
    pub fn turn_extension(&self, id: &str, is_on: bool) {
        self.with_extension(id, move |extension| {
            let ignored = BrowserExtensionEnableCompletedHandler::create(Box::new(|_| Ok(())));
            // SAFETY: a plain call on a live object.
            unsafe { extension.Enable(is_on, &ignored) }
        });
    }

    pub fn remove_extension(&self, id: &str) {
        self.with_extension(id, |extension| {
            let ignored = BrowserExtensionRemoveCompletedHandler::create(Box::new(|_| Ok(())));
            // SAFETY: a plain call on a live object.
            unsafe { extension.Remove(&ignored) }
        });
    }

    /// `tab` is the number that extensions give to the tab behind the small window, which takes itself for the active one.
    pub fn open_popup(&self, address: &str, tab: Option<i64>) -> Result<()> {
        let (page, address) = (self.raw().clone(), HSTRING::from(address));
        let known = AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(
            // SAFETY: a plain call on a live object.
            move |_, _| unsafe { page.Navigate(&address) },
        ));
        let script = HSTRING::from(format!("self.brumeTab = {};", json!(tab)));
        // SAFETY: the engine copies the text.
        unsafe {
            self.raw()
                .AddScriptToExecuteOnDocumentCreated(&script, &known)
        }
    }

    pub fn measure(
        &self,
        former: Option<(f64, f64)>,
        done: impl FnOnce((f64, f64), Option<i64>) + 'static,
    ) {
        let script = format!("({MEASURE})({})", json!(former));
        let question = json!({ "expression": script, "awaitPromise": true, "returnByValue": true });
        call(self.raw(), "Runtime.evaluate", &question, move |answer| {
            let size = &answer["result"]["value"];
            if let (Some(width), Some(height)) = (size[0].as_f64(), size[1].as_f64()) {
                done((width, height), size[2].as_i64());
            }
        });
    }

    /// Nothing happens for an extension that the engine does not know.
    fn with_extension(
        &self,
        id: &str,
        act: impl FnOnce(ICoreWebView2BrowserExtension) -> Result<()> + 'static,
    ) {
        let id = id.to_owned();
        let found =
            ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move |status, list| {
                status?;
                let list = list.ok_or(Error::empty())?;
                for place in 0..value!(list, Count)? {
                    // SAFETY: `place` is under the length of the list.
                    let extension = unsafe { list.GetValueAtIndex(place) }?;
                    if text!(extension, Id)? == id {
                        return act(extension);
                    }
                }
                Ok(())
            }));
        // SAFETY: plain calls on live objects.
        let _ = unsafe {
            self.raw()
                .cast::<ICoreWebView2_13>()
                .and_then(|view| view.Profile())
                .and_then(|profile| profile.cast::<ICoreWebView2Profile7>())
                .and_then(|profile| profile.GetBrowserExtensions(&found))
        };
    }
}
