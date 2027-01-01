//! Starts the engine with the options chosen by the user.

use std::{os::windows::ffi::OsStrExt, path::Path};

use webview2_com::{
    BrowserProcessExitedEventHandler, CoreWebView2EnvironmentOptions,
    CreateCoreWebView2EnvironmentCompletedHandler,
    Microsoft::Web::WebView2::Win32::{
        CreateCoreWebView2EnvironmentWithOptions, ICoreWebView2Environment,
        ICoreWebView2Environment5, ICoreWebView2EnvironmentOptions,
    },
    NewBrowserVersionAvailableEventHandler,
};
use windows::{
    Win32::Foundation::E_ACCESSDENIED,
    core::{Error, Interface, PCWSTR, Result},
};

use super::{content::HOST, overrides};
use crate::{
    engine::environment::{Options, Proxy},
    platform::text::wide,
};

#[derive(Clone)]
pub struct Environment(pub(super) ICoreWebView2Environment);

impl Environment {
    /// Starts the engine, then calls `created`. `exited` is called when the engine process ends.
    pub fn create(
        options: &Options,
        exited: impl Fn() + 'static,
        created: impl FnOnce(Result<Environment>) + 'static,
    ) -> Result<()> {
        if options.proxy.is_some() && overrides::replace_arguments() {
            return Err(Error::new(
                E_ACCESSDENIED,
                "a Windows policy (Edge\\WebView2\\AdditionalBrowserArguments) replaces its options, \
                 so the proxy of the Mullvad mode would not be used.",
            ));
        }
        let settings = CoreWebView2EnvironmentOptions::default();
        // SAFETY: the options object is only used on this thread.
        unsafe {
            settings.set_additional_browser_arguments(arguments(options));
            settings.set_are_browser_extensions_enabled(true);
            // Crash reports stay on the machine.
            settings.set_is_custom_crash_reporting_enabled(true);
            // The blocker replaces it, and turning the blocker off for a site must be enough.
            settings.set_enable_tracking_prevention(false);
            if let Some(language) = &options.language {
                settings.set_language(language.clone());
            }
        }
        let settings: ICoreWebView2EnvironmentOptions = settings.into();
        let folder = wide(&options.folder.to_string_lossy());
        let handler = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(
            move |status, environment| {
                let environment = status.and_then(|()| {
                    let environment = environment.ok_or(windows::core::Error::empty())?;
                    let exited = BrowserProcessExitedEventHandler::create(Box::new(move |_, _| {
                        exited();
                        Ok(())
                    }));
                    let mut token = 0;
                    // SAFETY: the handler is kept alive by the environment.
                    unsafe {
                        environment
                            .cast::<ICoreWebView2Environment5>()?
                            .add_BrowserProcessExited(&exited, &mut token)?;
                    }
                    Ok(Environment(environment))
                });
                created(environment);
                Ok(())
            },
        ));
        // SAFETY: `folder` is zero-terminated and copied by the call.
        unsafe {
            CreateCoreWebView2EnvironmentWithOptions(
                PCWSTR::null(),
                PCWSTR(folder.as_ptr()),
                &settings,
                &handler,
            )
        }
    }

    /// The rules of the blocker live in one engine: another one would open pages without them.
    pub fn bubble(&self, _proxy: &Proxy) -> Result<Environment> {
        Err(windows::core::Error::empty())
    }

    /// Calls `found` when Windows has installed a newer engine. Without it, nobody would propose to use it.
    pub fn on_newer_version(&self, found: impl Fn() + 'static) {
        let handler = NewBrowserVersionAvailableEventHandler::create(Box::new(move |_, _| {
            found();
            Ok(())
        }));
        let mut token = 0;
        // SAFETY: the handler is kept alive by the environment.
        let _ = unsafe { self.0.add_NewBrowserVersionAvailable(&handler, &mut token) };
    }

    pub fn version(&self) -> String {
        text!(self.0, BrowserVersionString).unwrap_or_default()
    }
}

/// Holds `<link rel=prerender>` back: it loads a page of another site around the blocker, and ignores the setting
/// about what is prepared in advance. This is `[{"preloading_type":"NoStatePrefetch",
/// "preloading_predictor":"LinkRel","holdback":true}]`, written as the engine wants it.
const NO_PRERENDER: &str = "%5B%7B%22preloading_type%22%3A%22NoStatePrefetch%22%2C\
                            %22preloading_predictor%22%3A%22LinkRel%22%2C%22holdback%22%3Atrue%7D%5D";

/// Command line of the engine. Each switch is explained in `docs/network.md`.
fn arguments(options: &Options) -> String {
    let mut disabled_features = vec![
        // They would silently go back to HTTP when HTTPS fails.
        "HttpsUpgrades",
        "HttpsFirstBalancedModeAutoEnable",
        // It contacts Microsoft at each start, even when no view uses it.
        "msSmartScreenProtection",
        // A page can ask the engine to question a sign-in service, without a click and around the blocker.
        "FedCm",
        // It prepares its drawings again in each session, as nothing of the engine is kept on the disk: the first picture
        // came 200 ms later, and the first settings stood still for as long. See `docs/speed.md`.
        "SkiaGraphite",
    ];
    let mut arguments = vec![
        "--disable-background-networking".to_owned(),
        "--disable-domain-reliability".to_owned(),
        "--disable-breakpad".to_owned(),
        "--no-pings".to_owned(),
        format!("--enable-features=PreloadingConfig:preloading_config/{NO_PRERENDER}"),
    ];
    if let Some(Proxy { host, port }) = &options.proxy {
        arguments.extend([
            format!("--proxy-server=socks5://{host}:{port}"),
            // Local addresses use the proxy too. The interface is not on the network: without the
            // proxy, its name is not found.
            format!("--proxy-bypass-list={HOST};<-loopback>"),
            // The proxy resolves the names. Any attempt to do it here fails.
            format!("--host-resolver-rules=\"MAP * ~NOTFOUND , EXCLUDE {host}\""),
            "--webrtc-ip-handling-policy=disable_non_proxied_udp".to_owned(),
            "--disable-quic".to_owned(),
        ]);
        // The PlayReady module belongs to Windows and connects to Microsoft without the proxy.
        disabled_features.extend(["msPlayReadyWin10", "msEdgeLegacyPlayReadyCdm"]);
    } else {
        // Windows can ask to look for a proxy by itself: the first page then waits for a machine
        // named "wpad", and any machine of the network can answer to this name.
        arguments.push(format!(
            "--host-resolver-rules=\"MAP {HOST} ~NOTFOUND , MAP wpad ~NOTFOUND\""
        ));
    }
    arguments.push(format!(
        "--disable-features={}",
        disabled_features.join(",")
    ));
    if let Some(port) = options.debugging_port {
        arguments.push(format!("--remote-debugging-port={port}"));
    }
    // One of them could bring back a way around the proxy.
    if let (Some(more), None) = (&options.more, &options.proxy) {
        arguments.push(more.clone());
    }
    arguments.join(" ")
}

/// Longest path of the data folder, in UTF-16 units. The engine adds about 70 to it, and does not start
/// beyond the 260 of Windows.
const MAX_DATA_DIR: usize = 180;

/// Tells whether the engine can keep its data below this folder.
pub fn accepts_folder(folder: &Path) -> bool {
    folder.as_os_str().encode_wide().count() <= MAX_DATA_DIR
}

/// Version of the installed runtime, or `None` if it is missing.
pub fn installed_version() -> Option<String> {
    let mut version = windows::core::PWSTR::null();
    // SAFETY: the returned string is copied and freed by `take`.
    unsafe {
        webview2_com::Microsoft::Web::WebView2::Win32::GetAvailableCoreWebView2BrowserVersionString(
            PCWSTR::null(),
            &mut version,
        )
        .ok()?;
    }
    let version = crate::platform::text::take(version);
    (!version.is_empty()).then_some(version)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn options(proxy: Option<Proxy>) -> Options {
        Options {
            folder: PathBuf::new(),
            proxy,
            language: None,
            debugging_port: None,
            more: Some("--added".into()),
        }
    }

    #[test]
    fn the_proxy_carries_everything() {
        let proxy = Proxy {
            host: "10.64.0.1".into(),
            port: 1080,
        };
        let arguments = arguments(&options(Some(proxy)));
        assert!(arguments.contains("--proxy-server=socks5://10.64.0.1:1080 "));
        assert!(arguments.contains("--proxy-bypass-list=brume.invalid;<-loopback> "));
        assert!(arguments.contains("\"MAP * ~NOTFOUND , EXCLUDE 10.64.0.1\""));
        assert!(arguments.contains("disable_non_proxied_udp"));
        assert!(arguments.contains("PlayReady"));
        assert!(!arguments.contains("direct"));
        assert!(!arguments.contains("--added"));
    }

    #[test]
    fn no_proxy_and_no_debugging_by_default() {
        let arguments = arguments(&options(None));
        assert!(!arguments.contains("proxy"));
        assert!(!arguments.contains("debugging"));
        assert!(arguments.contains("MAP wpad ~NOTFOUND\""));
        assert!(arguments.contains(",FedCm"));
        assert_eq!(arguments.matches("--disable-features=").count(), 1);
        assert!(arguments.ends_with(" --added"));
    }
}
