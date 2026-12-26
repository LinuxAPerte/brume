# Feasibility study: Servo 0.9.0

> Archived on 2026-12-23. The project now uses WebView2, see [the specification](../spec.md).

Date: 2026-12-23. Engine under test: `servo = "=0.9.0"` from crates.io, released
2026-12-10, MPL-2.0. Source read at tag `v0.9.0` (`d3c09dc`).

Tests ran on Windows 11 with Rust 1.99.1 and small throwaway programs that are not part of this
repository. A local HTTP server counted every connection it received. **Nothing was tested on
Linux**, and the real Mullvad endpoint was not contacted.

"Tested" means a program was run and its result observed. "Read" means the conclusion comes from
the source code only.

## Verdict

Servo can support v0.1, under five conditions:

1. A one-line change to the `servo-net` crate, or an accepted hole for redirected requests in the
   blocker, link cleaning and the per-site exceptions of HTTPS-only mode.
2. WebSockets are blocked in Mullvad mode.
3. Certificates are checked against the roots bundled with Servo, not by Windows.
4. v0.1 ships without audio or video, or GStreamer is added.
5. Stopping a page that has not answered yet replaces the tab's internal view.

| Topic | Result | Main limit |
| --- | --- | --- |
| egui integration | works | dialogs and menus must be drawn by the browser |
| Request interception | works | the URL is wrong after a redirect |
| Per-site erasure | partial | Servo's own API leaves site names on disk |
| Proxy | works with a local relay | WebSockets and Windows certificate checks bypass it |
| Navigation | partial | no stop command, a new load is ignored during a pending one |

## 1. egui integration

Tested, with a real window, two tabs in a side panel and an address field:

- The page is drawn inside the egui layout with `OffscreenRenderingContext` and
  `render_to_parent_callback`, the method used by servoshell.
- An egui panel can be drawn above the page, as the command palette requires.
- Switching tabs, resizing the window and doubling the scale factor in the program all give correct
  sizes. Moving the window to a screen with another scale was not tested.
- Text with accents can be typed in a page field, and text can be typed in an egui field. Events
  were injected by the program, not typed on a keyboard.
- `https://duckduckgo.com` loads and renders, with a slightly clipped button label.

Limits:

- egui, egui_glow, glow and winit must match the versions Servo uses (0.34.3, 0.34.3, 0.17.0 and
  0.30.13), because both share the same OpenGL context type.
- Servo draws no native controls. Select menus, colour and file pickers, context menus, dialogs,
  tooltips and permission prompts arrive through `EmbedderControl` and delegate callbacks.
- Keyboard focus, input methods and accessibility were not tested.

## 2. Navigation

- `WebView` has methods to load, reload, go back and go forward, but none to stop (read).
- While a page is waiting for its server, `load()` is ignored without any error
  (`components/constellation/constellation.rs:4429`). In the test, the second address was never
  requested and the slow page appeared 4 seconds later. `window.stop()` did not help.
- Creating a new `WebView` works at once (tested). The back and forward history of the tab is then
  lost unless the browser keeps its own copy.

## 3. Request interception

`load_web_resource` is called before each request and can cancel or replace it.

Tested by comparing the number of requests received by the server with the number announced:

- Documents, iframes, styles, imports, scripts, modules, workers, requests from a worker, images,
  fonts, favicons, fetch, XHR, keepalive, beacons and WebSockets are all announced.
- CORS preflight requests are not announced. Cancelling the main request also prevents its
  preflight.
- 500 intercepted requests to a local server completed in 33 to 62 ms.
- A request left unanswered does not delay the others.

Limits:

- **Redirects.** After a redirect, the delegate receives the original URL, not the new one
  (`components/net/request_interceptor.rs:35` uses `request.url()`, the first URL of the list).
  In the test, a request redirected to a blocked host reached that host. With
  `request.current_url()` instead, the same request was blocked. The line is unchanged on the main
  branch, and a search found no matching issue.
- `request_navigation` is not called for server redirects, nor for loads started by the browser.
- **Cancelling a document can freeze its tab.** After cancelling a redirected document, a call to
  `load()` made at once or half a second later was ignored (tested with the one-line change). A
  document must be replaced by a page of ours instead.
- A 307 returned by the delegate is not followed.
- Beacons arrive through `ServoDelegate`, without the page they belong to, so they cannot be
  counted per page.
- WebSockets are announced with an `http` or `https` URL (`components/net/resource_thread.rs:928`).
  They are recognised by their `Upgrade` header.

Consequences:

- For a navigation started by a page, link cleaning denies the navigation and loads the cleaned URL
  (tested). URLs typed by the user must be cleaned before loading.
- For a redirected document, with the one-line change, the request is replaced by a small page that
  opens the cleaned URL. The original URL never reached the server (tested). This page probably runs
  with the rights of the target site, so the URL must be escaped before it is written in the page.
- Except for localhost and `.onion`, Servo can upgrade every request to HTTPS, redirects included, with
  the `network_enforce_tls_enabled` preference (read, `components/net/hsts.rs:224`). It has no per-site
  exception and shows no warning, so exceptions still depend on the interception above.
- The `adblock` crate (0.14.0, MPL-2.0) was not built or tested with Servo.

## 4. Erasure per site

Tested by writing unique markers from two sites, then searching every byte of the profile.

`SiteDataManager::clear_site_data`, applied to one of the two sites and followed by a normal exit:

| Data | Result |
| --- | --- |
| Cookies | removed |
| localStorage content | removed |
| Site name in `localstorage.json` | **still on disk** |
| IndexedDB content | **still on disk**, not covered by the API |
| Site name in `clientstorage/reg.sqlite` | **still on disk** |

Also observed or read:

- After a crash, localStorage and IndexedDB data stay on disk. Cookies are written only on a normal
  exit, so an allowed site loses the cookies of the session (tested).
- Passwords for HTTP authentication and the list of HSTS hosts are written at exit to
  `auth_cache.json` and `hsts_list.json`, and the API does not cover them (read,
  `components/net/resource_thread.rs:653`).
- The HTTP cache is in memory by default. The disk cache is an option left off (read).
- IndexedDB and service workers are disabled by default (tested). They stay disabled in v0.1, at the
  cost of breaking some sites.

Two approaches were tested and work:

- **No allowed site: no profile folder.** With IndexedDB disabled, no marker was found on disk, even
  after a crash. Servo still creates a temporary `clientstorage` folder, normally removed at once.
  Two were left behind during the tests, without any site name in them.
- **Allowed sites: rebuild the profile.** After Servo stops, copy only the cookies and localStorage
  of allowed sites to a new folder. After a restart, a page of the allowed site read its cookie and
  its localStorage, and the other site found nothing. Subdomains were not tested.

Plan for step 6: use the first approach when no site is allowed, the second otherwise. Delete the old
profile after the copy, and any session or temporary folder left by a crash at the next start. The
second approach reads Servo's private file formats, so it must be tested again at each engine
update. Deleting a file does not guarantee that its content cannot be recovered from the drive.

## 5. Proxy and Mullvad mode

Servo only supports HTTP `CONNECT` proxies (`components/net/connector.rs:620`). SOCKS5 needs a local
relay.

Tested with a relay on the loopback interface and a fake SOCKS5 server:

- Pages, images and fetches go through the relay. A public HTTPS site loaded through it, with a
  complete TLS connection.
- The SOCKS5 server receives host names, never IP addresses. A host name unknown to the machine
  loaded correctly, so the proxy resolves DNS. Local DNS traffic was not captured.
- With the SOCKS5 server or the relay unreachable from the start, the page failed and there were
  zero direct connections.
- With the SOCKS5 server cut while a page was open, the page made 37 more attempts and there were
  zero direct connections.
- `RTCPeerConnection` does not exist in pages, so there is no WebRTC leak in this configuration.

| Leak found | Fix | Fix tested |
| --- | --- | --- |
| WebSockets connect directly and ignore the proxy (`components/net/websocket_loader.rs:341`) | cancel requests with an `Upgrade` header, for `ws`, `wss` and workers | yes, zero direct connections |
| Windows downloads certificate revocation lists by itself, in clear text | `network_use_webpki_roots = true` | yes, no download observed |
| `NO_PROXY` in the environment creates direct connections | set the three proxy preferences explicitly | yes |
| An invalid proxy address is ignored and traffic goes direct | validate the address before starting Servo | no, not written yet |

Limits:

- Changing the proxy preferences while Servo runs has no effect (tested with a second server, so no
  open connection could be reused). Turning Mullvad mode on or off requires a browser restart.
- Sites that depend on WebSockets, such as live chats, will not work in Mullvad mode.

Bundled certificate roots: expired, self-signed and wrong-host certificates were still rejected. In
return, revocation is not checked (a revoked test certificate was accepted), and certificates added
to the system by the user or a company are not recognised. The Windows downloads also happen outside
Mullvad mode and reveal information about visited sites, so the bundled roots are recommended in
every mode.

## 6. Other findings

- **Audio and video.** Without the `media-gstreamer` feature, Servo uses an empty media backend
  (`components/servo/servo.rs:179`), and pages report that MP4 and WebM are not supported (tested).
  Adding GStreamer means shipping its libraries and checking the licence of each plugin.
- **Isolation.** Pages run in the browser process by default, without a sandbox
  (`components/config/opts.rs:249` and `:254`). The sandbox is not available on Windows
  (`components/servo/servo.rs:1532`). Both were read, not tested. This supports the planned warning
  against using the browser for sensitive accounts.
- **Licences.** The 677 packages resolved for Windows declare licences compatible with MPL-2.0.
  `cargo-deny` has not been run yet.
- **Filter lists.** EasyList is dual licensed under GPL v3 or later and CC BY-SA 3.0 or later. The
  uBlock Origin lists are under GPL v3. They must be downloaded, not embedded.

## 7. Building

Windows:

- Visual Studio Build Tools 2022 with C++, and LLVM 19 or later for `libclang`. The tests used
  `libclang` 18 with Microsoft's version check turned off; LLVM 19 or later was not tried.
- `libEGL.dll` and `libGLESv2.dll`, produced by the build, must be placed next to the executable.
- The build folder uses about 5 GB of disk space.

Linux: package lists are in Servo's `python/servo/platform/linux_packages`. Not tested.

## 8. Decisions needed

1. **Redirects**: keep a copy of `servo-net` with one changed line in the project (recommended), or
   accept the hole and document it. The copy contains files longer than 500 lines and must be
   updated with each engine version.
2. **WebSockets in Mullvad mode**: block them (recommended), or change Servo to send them through
   the relay, which is a larger change to maintain.
3. **Certificates**: use the bundled roots in every mode (recommended), without revocation checks, or
   keep the Windows checks outside Mullvad mode, with their direct downloads.
4. **Audio and video**: leave them out of v0.1 (recommended), or add GStreamer.
5. **Linux**: test with CI only, or also on a local Linux system.

## Sources

- Servo source: <https://github.com/servo/servo/tree/v0.9.0>
- Interception cost, open issue: <https://github.com/servo/servo/issues/44460>
- Certificate verifier: <https://crates.io/crates/rustls-platform-verifier/0.7.1>
- adblock crate: <https://crates.io/crates/adblock>
- EasyList licence: <https://easylist.to/pages/licence.html>
- uBlock Origin lists: <https://github.com/uBlockOrigin/uAssets>
