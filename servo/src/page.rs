//! Draws one page with Servo. The engine asks this program for everything that it wants to load, and only gets the page.

use std::{
    cell::RefCell,
    rc::Rc,
    thread,
    time::{Duration, Instant},
};

use servo::{
    EventLoopWaker, RenderingContext, RgbaImage, ServoBuilder, SoftwareRenderingContext,
    WebResourceLoad, WebResourceResponse, WebView, WebViewBuilder, WebViewDelegate,
};

/// Address of the page. No machine can have this name.
const ADDRESS: &str = "https://page.invalid/";

const PATIENCE: Duration = Duration::from_secs(60);

struct Waker(thread::Thread);

impl EventLoopWaker for Waker {
    fn clone_box(&self) -> Box<dyn EventLoopWaker> {
        Box::new(Self(self.0.clone()))
    }

    fn wake(&self) {
        self.0.unpark();
    }
}

struct Loads {
    page: RefCell<Option<Vec<u8>>>,
    /// Addresses that the page asked for and did not get.
    refused: RefCell<Vec<String>>,
}

impl WebViewDelegate for Loads {
    fn load_web_resource(&self, _: WebView, load: WebResourceLoad) {
        let url = load.request().url.clone().into_url();
        let page = (url.as_str() == ADDRESS)
            .then(|| self.page.take())
            .flatten();
        let mut answer = load.intercept(WebResourceResponse::new(url.clone()));
        if let Some(page) = page {
            answer.send_body_data(page);
            answer.finish();
        } else {
            self.refused.borrow_mut().push(url.into());
            answer.cancel();
        }
    }

    fn notify_new_frame_ready(&self, view: WebView) {
        view.paint();
    }
}

pub struct Drawn {
    pub image: RgbaImage,
    pub title: String,
    pub refused: Vec<String>,
}

/// Loads the page, runs its scripts, and draws it once everything it shows has arrived.
pub fn draw(page: Vec<u8>, width: u32, height: u32) -> Result<Drawn, String> {
    // Nothing is ever encrypted here: the engine only wants to know that it could.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let context = SoftwareRenderingContext::new((width, height).into())
        .map_err(|error| format!("nothing to draw on: {error:?}"))?;
    let context = Rc::new(context);
    context
        .make_current()
        .map_err(|error| format!("nothing to draw on: {error:?}"))?;
    let servo = ServoBuilder::default()
        .event_loop_waker(Box::new(Waker(thread::current())))
        .build();
    let loads = Rc::new(Loads {
        page: RefCell::new(Some(page)),
        refused: RefCell::default(),
    });
    let view = WebViewBuilder::new(&servo, context)
        .url(ADDRESS.parse().expect("the address is written above"))
        .delegate(loads.clone())
        .build();
    view.show();

    let result = Rc::new(RefCell::new(None));
    let slot = result.clone();
    view.take_screenshot(None, move |image| *slot.borrow_mut() = Some(image));
    let start = Instant::now();
    let image = loop {
        servo.spin_event_loop();
        if let Some(image) = result.take() {
            break image.map_err(|error| format!("the page was not drawn: {error:?}"))?;
        }
        if start.elapsed() > PATIENCE {
            return Err("the page took too long".into());
        }
        thread::park_timeout(Duration::from_millis(10));
    };
    Ok(Drawn {
        image,
        title: view.page_title().unwrap_or_default(),
        refused: loads.refused.take(),
    })
}
