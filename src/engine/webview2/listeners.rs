//! Listens to the engine and translates its events into `ViewEvent`.

use std::rc::Rc;

use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    Win32::System::Com::IStream,
    core::{BOOL, Interface, Result, w},
};

use super::{
    crash_reports,
    dialogs::ScriptDialog,
    downloads,
    forms::{Forms, Verdict},
    keys,
    requests::{ContextMenuRequest, NewWindowRequest, PermissionQuestion, PermissionRequest},
    sign_in::SignInRequest,
};
use crate::{
    engine::{Failure, LoadError, Navigation, OutsideLink, ViewClient, ViewEvent},
    timeline::mark_name,
};

/// Largest icon accepted from a site.
const MAX_ICON: usize = 512 * 1024;

/// Creates a COM event handler that ignores its sender.
macro_rules! on {
    ($handler:ident, $args:ident => $body:expr) => {
        &$handler::create(Box::new(move |_, $args| {
            #[allow(clippy::redundant_closure_call)]
            (|| -> Result<()> { $body })()
        }))
    };
}

/// # Safety
/// Must be called on the thread that created the view. The handlers are kept alive by the view.
pub(super) unsafe fn listen(
    controller: &ICoreWebView2Controller,
    view: &ICoreWebView2,
    client: &Rc<dyn ViewClient>,
) -> Result<Rc<Forms>> {
    let forms = Rc::new(Forms::default());
    // SAFETY: guaranteed by the caller; every handler matches the signature of its event.
    unsafe {
        navigation(view, client, &forms)?;
        page(view, client)?;
        questions(view, client, &forms)?;
        downloads::listen(view, client)?;
        input(controller, client)?;
    }
    Ok(forms)
}

unsafe fn navigation(
    view: &ICoreWebView2,
    client: &Rc<dyn ViewClient>,
    forms: &Rc<Forms>,
) -> Result<()> {
    let mut token = 0;
    // SAFETY: see `listen`.
    unsafe {
        let (c, f, v) = (client.clone(), forms.clone(), view.clone());
        view.add_NavigationStarting(
            on!(NavigationStartingEventHandler, args => {
                let Some(args) = args else { return Ok(()) };
                // Only what is sent has a type.
                let mut sends_form = BOOL::default();
                let headers = args.RequestHeaders()?;
                let _ = headers.Contains(w!("Content-Type"), &mut sends_form);
                let navigation = Navigation {
                    sends_form: sends_form.as_bool(),
                    id: value!(args, NavigationId)?,
                    url: text!(args, Uri)?,
                    redirected: flag!(args, IsRedirected)?,
                    by_user: flag!(args, IsUserInitiated)?,
                };
                match f.check(&v, &args, &navigation) {
                    Verdict::Go => {}
                    Verdict::Stop => return args.SetCancel(true),
                    Verdict::Ask(question) => {
                        args.SetCancel(true)?;
                        c.event(ViewEvent::Dialog(question));
                        return Ok(());
                    }
                }
                if c.allow_navigation(&navigation) {
                    c.event(ViewEvent::NavigationStarted(navigation));
                    Ok(())
                } else {
                    args.SetCancel(true)
                }
            }),
            &mut token,
        )?;
        let (c, f) = (client.clone(), forms.clone());
        view.add_ContentLoading(
            on!(ContentLoadingEventHandler, args => {
                let Some(args) = args else { return Ok(()) };
                let (id, is_error) = (value!(args, NavigationId)?, flag!(args, IsErrorPage)?);
                f.arrives(id, is_error);
                c.event(ViewEvent::ContentLoading { id, is_error });
                Ok(())
            }),
            &mut token,
        )?;
        let (c, f, v) = (client.clone(), forms.clone(), view.clone());
        view.add_NavigationCompleted(
            on!(NavigationCompletedEventHandler, args => {
                let Some(args) = args else { return Ok(()) };
                let is_success = flag!(args, IsSuccess)?;
                let error = if is_success {
                    None
                } else {
                    // A page sent with an error code such as 404 is still a page.
                    let status = value!(args, WebErrorStatus)?;
                    mark_name("a page failed", &status.0.to_string());
                    (status != COREWEBVIEW2_WEB_ERROR_STATUS_UNKNOWN).then(|| load_error(status))
                };
                let id = value!(args, NavigationId)?;
                c.event(ViewEvent::NavigationCompleted { id, error });
                if let Some(question) = f.asks_after(&v, id, is_success) {
                    c.event(ViewEvent::Dialog(question));
                }
                Ok(())
            }),
            &mut token,
        )?;
        let (c, v) = (client.clone(), view.clone());
        view.add_SourceChanged(
            on!(SourceChangedEventHandler, _args => {
                c.event(ViewEvent::UrlChanged(text!(v, Source)?));
                Ok(())
            }),
            &mut token,
        )?;
        let (c, v) = (client.clone(), view.clone());
        view.add_HistoryChanged(
            on!(HistoryChangedEventHandler, _args => {
                c.event(ViewEvent::HistoryChanged {
                    back: flag!(v, CanGoBack)?,
                    forward: flag!(v, CanGoForward)?,
                });
                Ok(())
            }),
            &mut token,
        )?;
        let c = client.clone();
        // Certificate errors always stop the page: there is no way to ignore them.
        view.cast::<ICoreWebView2_14>()?
            .add_ServerCertificateErrorDetected(
                on!(ServerCertificateErrorDetectedEventHandler, args => {
                    let Some(args) = args else { return Ok(()) };
                    c.event(ViewEvent::CertificateRefused(text!(args, RequestUri)?));
                    args.SetAction(COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_CANCEL)
                }),
                &mut token,
            )
    }
}

unsafe fn page(view: &ICoreWebView2, client: &Rc<dyn ViewClient>) -> Result<()> {
    let mut token = 0;
    // SAFETY: see `listen`.
    unsafe {
        let (c, v) = (client.clone(), view.clone());
        view.add_DocumentTitleChanged(
            on!(DocumentTitleChangedEventHandler, _args => {
                c.event(ViewEvent::TitleChanged(text!(v, DocumentTitle)?));
                Ok(())
            }),
            &mut token,
        )?;
        let view15: ICoreWebView2_15 = view.cast()?;
        let (c, v) = (client.clone(), view15.clone());
        view15.add_FaviconChanged(
            on!(FaviconChangedEventHandler, _args => {
                let c = c.clone();
                if text!(v, FaviconUri)?.is_empty() {
                    c.event(ViewEvent::IconChanged(Vec::new()));
                    return Ok(());
                }
                let done = GetFaviconCompletedHandler::create(Box::new(move |status, stream| {
                    status?;
                    c.event(ViewEvent::IconChanged(stream.map(|s| read(&s)).unwrap_or_default()));
                    Ok(())
                }));
                v.GetFavicon(COREWEBVIEW2_FAVICON_IMAGE_FORMAT_PNG, &done)
            }),
            &mut token,
        )?;
        let view8: ICoreWebView2_8 = view.cast()?;
        let (c, v) = (client.clone(), view8.clone());
        let audio = move || -> Result<()> {
            c.event(ViewEvent::AudioChanged {
                playing: flag!(v, IsDocumentPlayingAudio)?,
                muted: flag!(v, IsMuted)?,
            });
            Ok(())
        };
        let a = audio.clone();
        view8.add_IsDocumentPlayingAudioChanged(
            on!(IsDocumentPlayingAudioChangedEventHandler, _args => a()),
            &mut token,
        )?;
        view8.add_IsMutedChanged(
            on!(IsMutedChangedEventHandler, _args => audio()),
            &mut token,
        )?;
        let (c, v) = (client.clone(), view.clone());
        view.add_ContainsFullScreenElementChanged(
            on!(ContainsFullScreenElementChangedEventHandler, _args => {
                c.event(ViewEvent::FullscreenChanged(flag!(v, ContainsFullScreenElement)?));
                Ok(())
            }),
            &mut token,
        )?;
        // Older engines do not have it, but can still show pages.
        if let Ok(view) = view.cast::<ICoreWebView2_27>() {
            let c = client.clone();
            view.add_ScreenCaptureStarting(
                on!(ScreenCaptureStartingEventHandler, _args => {
                    c.event(ViewEvent::ScreenShared);
                    Ok(())
                }),
                &mut token,
            )?;
        }
        let c = client.clone();
        view.add_WindowCloseRequested(
            on!(WindowCloseRequestedEventHandler, _args => {
                c.event(ViewEvent::CloseRequested);
                Ok(())
            }),
            &mut token,
        )?;
        let c = client.clone();
        let reports = crash_reports::folder(&view.cast::<ICoreWebView2_2>()?.Environment()?)?;
        view.add_ProcessFailed(
            on!(ProcessFailedEventHandler, args => {
                let Some(args) = args else { return Ok(()) };
                crash_reports::erase(reports.clone());
                let failure = match value!(args, ProcessFailedKind)? {
                    COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED => Failure::Engine,
                    COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED => Failure::Page,
                    COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE => {
                        Failure::Unresponsive
                    }
                    // The engine restarts its other processes by itself.
                    _ => return Ok(()),
                };
                c.event(ViewEvent::Failed(failure));
                Ok(())
            }),
            &mut token,
        )
    }
}

unsafe fn questions(
    view: &ICoreWebView2,
    client: &Rc<dyn ViewClient>,
    forms: &Rc<Forms>,
) -> Result<()> {
    let mut token = 0;
    // SAFETY: see `listen`.
    unsafe {
        let c = client.clone();
        view.add_NewWindowRequested(
            on!(NewWindowRequestedEventHandler, args => {
                let Some(args) = args else { return Ok(()) };
                c.event(ViewEvent::NewWindow(NewWindowRequest::new(&args)?));
                Ok(())
            }),
            &mut token,
        )?;
        let (c, f) = (client.clone(), forms.clone());
        view.add_ScriptDialogOpening(
            on!(ScriptDialogOpeningEventHandler, args => {
                let Some(args) = args else { return Ok(()) };
                c.event(ViewEvent::Dialog(ScriptDialog::read(&args, f.clone())?));
                Ok(())
            }),
            &mut token,
        )?;
        let c = client.clone();
        view.cast::<ICoreWebView2_10>()?
            .add_BasicAuthenticationRequested(
                on!(BasicAuthenticationRequestedEventHandler, args => {
                    let Some(args) = args else { return Ok(()) };
                    c.event(ViewEvent::SignIn(SignInRequest::new(&args)?));
                    Ok(())
                }),
                &mut token,
            )?;
        let c = client.clone();
        // Only the frames of a page come here: `allow_navigation` stops the links of the page itself.
        view.cast::<ICoreWebView2_18>()?
            .add_LaunchingExternalUriScheme(
                on!(LaunchingExternalUriSchemeEventHandler, args => {
                    let Some(args) = args else { return Ok(()) };
                    args.SetCancel(true)?;
                    c.event(ViewEvent::OutsideLink(OutsideLink {
                        address: text!(args, Uri)?,
                        from: text!(args, InitiatingOrigin)?,
                        by_user: flag!(args, IsUserInitiated)?,
                    }));
                    Ok(())
                }),
                &mut token,
            )?;
        let c = client.clone();
        view.add_PermissionRequested(
            on!(PermissionRequestedEventHandler, args => {
                let Some(args) = args else { return Ok(()) };
                if let PermissionQuestion::Ask(request) = PermissionRequest::read(&args)? {
                    c.event(ViewEvent::Permission(request));
                }
                Ok(())
            }),
            &mut token,
        )?;
        let c = client.clone();
        view.cast::<ICoreWebView2_11>()?.add_ContextMenuRequested(
            &ContextMenuRequestedEventHandler::create(Box::new(move |page, args| {
                if let (Some(page), Some(args)) = (page, args) {
                    let request = ContextMenuRequest::new(&page, &args)?;
                    c.event(ViewEvent::ContextMenu(request));
                }
                Ok(())
            })),
            &mut token,
        )?;
        let c = client.clone();
        view.add_WebMessageReceived(
            on!(WebMessageReceivedEventHandler, args => {
                let Some(args) = args else { return Ok(()) };
                c.event(ViewEvent::Message(text!(args, WebMessageAsJson)?));
                Ok(())
            }),
            &mut token,
        )
    }
}

unsafe fn input(controller: &ICoreWebView2Controller, client: &Rc<dyn ViewClient>) -> Result<()> {
    let mut token = 0;
    // SAFETY: see `listen`.
    unsafe {
        let c = client.clone();
        controller.add_AcceleratorKeyPressed(
            on!(AcceleratorKeyPressedEventHandler, args => {
                let Some(args) = args else { return Ok(()) };
                let kind = value!(args, KeyEventKind)?;
                if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                    && kind != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN
                {
                    return Ok(());
                }
                let press = keys::press(value!(args, VirtualKey)?);
                let status: COREWEBVIEW2_PHYSICAL_KEY_STATUS = value!(args, PhysicalKeyStatus)?;
                let handled = if status.WasKeyDown.as_bool() {
                    c.repeated_shortcut(press)
                } else {
                    c.shortcut(press)
                };
                if handled { args.SetHandled(true) } else { Ok(()) }
            }),
            &mut token,
        )?;
        let c = client.clone();
        controller.add_GotFocus(
            on!(FocusChangedEventHandler, _args => {
                c.event(ViewEvent::Focused);
                Ok(())
            }),
            &mut token,
        )?;
        let (c, zoomed) = (client.clone(), controller.clone());
        controller.add_ZoomFactorChanged(
            on!(ZoomFactorChangedEventHandler, _args => {
                c.event(ViewEvent::ZoomChanged(value!(zoomed, ZoomFactor)?));
                Ok(())
            }),
            &mut token,
        )
    }
}

fn read(stream: &IStream) -> Vec<u8> {
    let mut data = Vec::new();
    let mut buffer = [0u8; 8192];
    while data.len() < MAX_ICON {
        let mut count = 0;
        // SAFETY: the buffer and its length match.
        let status = unsafe {
            stream.Read(
                buffer.as_mut_ptr().cast(),
                buffer.len() as u32,
                Some(&mut count),
            )
        };
        if status.is_err() || count == 0 {
            break;
        }
        data.extend_from_slice(&buffer[..count as usize]);
    }
    data
}

fn load_error(status: COREWEBVIEW2_WEB_ERROR_STATUS) -> LoadError {
    match status {
        COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_COMMON_NAME_IS_INCORRECT
        | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_EXPIRED
        | COREWEBVIEW2_WEB_ERROR_STATUS_CLIENT_CERTIFICATE_CONTAINS_ERRORS
        | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_REVOKED
        | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_IS_INVALID => LoadError::Certificate,
        COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED => LoadError::NameNotFound,
        COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED => LoadError::Offline,
        COREWEBVIEW2_WEB_ERROR_STATUS_CANNOT_CONNECT
        | COREWEBVIEW2_WEB_ERROR_STATUS_SERVER_UNREACHABLE => LoadError::Refused,
        COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT => LoadError::Timeout,
        COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_ABORTED
        | COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_RESET
        | COREWEBVIEW2_WEB_ERROR_STATUS_ERROR_HTTP_INVALID_SERVER_RESPONSE => {
            LoadError::Interrupted
        }
        COREWEBVIEW2_WEB_ERROR_STATUS_REDIRECT_FAILED => LoadError::TooManyRedirects,
        COREWEBVIEW2_WEB_ERROR_STATUS_VALID_AUTHENTICATION_CREDENTIALS_REQUIRED => {
            LoadError::SignIn
        }
        COREWEBVIEW2_WEB_ERROR_STATUS_VALID_PROXY_AUTHENTICATION_REQUIRED => LoadError::ProxySignIn,
        _ => LoadError::Other,
    }
}
