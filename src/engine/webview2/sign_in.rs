//! Passwords asked by the servers, with the answers 401 and 407. Dropping a request without answering
//! cancels it.

use webview2_com::Microsoft::Web::WebView2::Win32::*;
use windows::core::{HSTRING, Result};

use crate::engine::sign_in::Credentials;

pub struct SignInRequest {
    /// What needs a password. For a proxy, this is the address of the proxy.
    pub address: String,
    args: ICoreWebView2BasicAuthenticationRequestedEventArgs,
    deferral: ICoreWebView2Deferral,
}

impl SignInRequest {
    pub(super) fn new(args: &ICoreWebView2BasicAuthenticationRequestedEventArgs) -> Result<Self> {
        // SAFETY: plain setter on a live object.
        unsafe { args.SetCancel(true)? };
        Ok(Self {
            address: text!(args, Uri)?,
            args: args.clone(),
            // SAFETY: completed when the request is dropped.
            deferral: unsafe { args.GetDeferral()? },
        })
    }

    pub fn answer(self, credentials: &Credentials) {
        let Credentials { user, password } = credentials;
        // The engine does not take two empty texts as an answer: the page would stay empty.
        if user.is_empty() && password.is_empty() {
            return;
        }
        // SAFETY: plain setters on objects kept alive by the deferral.
        let _ = unsafe {
            self.args.Response().and_then(|response| {
                response.SetUserName(&HSTRING::from(user))?;
                response.SetPassword(&HSTRING::from(password))?;
                self.args.SetCancel(false)
            })
        };
    }
}

impl Drop for SignInRequest {
    fn drop(&mut self) {
        // SAFETY: the deferral is completed once.
        let _ = unsafe { self.deferral.Complete() };
    }
}
