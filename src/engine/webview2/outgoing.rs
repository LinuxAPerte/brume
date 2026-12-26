//! Requests of a page that wait for a decision before they leave.

use std::rc::Rc;

use webview2_com::{Microsoft::Web::WebView2::Win32::*, WebResourceRequestedEventHandler};
use windows::{
    Win32::System::Com::{IStream, STREAM_SEEK_SET},
    core::{Interface, Result, w},
};

use super::forms::Forms;
use crate::engine::{ViewClient, ViewEvent};

/// The rest of a longer message is not read.
const MAX_BODY: usize = 4_000_000;

/// Dropping it lets the request leave.
pub struct OutgoingRequest {
    pub url: String,
    pub body: Vec<u8>,
    environment: ICoreWebView2Environment,
    args: ICoreWebView2WebResourceRequestedEventArgs,
    deferral: ICoreWebView2Deferral,
}

impl OutgoingRequest {
    fn new(
        environment: &ICoreWebView2Environment,
        args: &ICoreWebView2WebResourceRequestedEventArgs,
    ) -> Result<Self> {
        // SAFETY: plain calls on live objects; the deferral is completed when dropped.
        unsafe {
            let request = args.Request()?;
            Ok(Self {
                url: text!(request, Uri)?,
                body: request
                    .Content()
                    .map(|stream| read(&stream))
                    .unwrap_or_default(),
                environment: environment.clone(),
                args: args.clone(),
                deferral: args.GetDeferral()?,
            })
        }
    }

    pub fn refuse(self) {
        // SAFETY: the event is kept alive by its deferral.
        unsafe {
            let refusal =
                self.environment
                    .CreateWebResourceResponse(None, 403, w!("Refused"), w!(""));
            let _ = refusal.and_then(|refusal| self.args.SetResponse(&refusal));
        }
    }
}

impl Drop for OutgoingRequest {
    fn drop(&mut self) {
        // SAFETY: the deferral is completed once.
        let _ = unsafe { self.deferral.Complete() };
    }
}

/// Reads a copy: the engine reads the stream from its start afterwards.
fn read(stream: &IStream) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut part = [0; 16_384];
    // SAFETY: the buffer and its size go together, and the count is a local variable.
    unsafe {
        while bytes.len() < MAX_BODY {
            let mut count = 0;
            let read = stream.Read(
                part.as_mut_ptr().cast(),
                part.len() as u32,
                Some(&mut count),
            );
            if read.is_err() || count == 0 {
                break;
            }
            bytes.extend_from_slice(&part[..count as usize]);
        }
        let _ = stream.Seek(0, STREAM_SEEK_SET, None);
    }
    bytes
}

/// Where a page, or a frame, sends a form.
fn form(args: &ICoreWebView2WebResourceRequestedEventArgs) -> Option<String> {
    let context = value!(args, ResourceContext).ok()?;
    // SAFETY: plain getter on a live object.
    let request = unsafe { args.Request().ok()? };
    let is_form = context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT
        && text!(request, Method).is_ok_and(|method| method == "POST");
    text!(request, Uri).ok().filter(|_| is_form)
}

/// Sends the requests of the page to `client`, only while they are held.
pub(super) fn listen(
    environment: &ICoreWebView2Environment,
    view: &ICoreWebView2,
    client: &Rc<dyn ViewClient>,
    forms: &Rc<Forms>,
) -> Result<()> {
    let (environment, client, forms) = (environment.clone(), client.clone(), forms.clone());
    let handler = WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
        if let Some(args) = args {
            if let Some(address) = form(&args) {
                forms.sends(&address);
            }
            client.event(ViewEvent::Outgoing(OutgoingRequest::new(
                &environment,
                &args,
            )?));
        }
        Ok(())
    }));
    let mut token = 0;
    // SAFETY: the handler is kept alive by the view.
    unsafe { view.add_WebResourceRequested(&handler, &mut token) }
}

/// Nothing waits, and nothing is slower, while the requests are not held.
pub(super) fn hold(view: &ICoreWebView2, is_held: bool) -> Result<()> {
    // SAFETY: plain calls on a live object with constant texts.
    unsafe {
        let view = view.cast::<ICoreWebView2_22>()?;
        let change = |address| {
            let (context, sources) = (
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
            );
            if is_held {
                view.AddWebResourceRequestedFilterWithRequestSourceKinds(address, context, sources)
            } else {
                view.RemoveWebResourceRequestedFilterWithRequestSourceKinds(
                    address, context, sources,
                )
            }
        };
        change(w!("http://*"))?;
        change(w!("https://*"))
    }
}
