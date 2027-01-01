# Brume v0.1 specification

Brume is a provisional name. This document replaces the original brief. Parts of the brief that are
still valid are included here.

## 1. Goal

A simple, fast and pleasant desktop browser that reduces tracking by default.

- Platform: Windows only for v0.1.
- Language: Rust.
- Licence of our code: MPL-2.0. All our code, icons, fonts and other embedded resources are under
  free licences.
- No account and no telemetry in our code.
- Anyone can build the project from the repository.

## 2. Engine

- The engine is Microsoft WebView2. Servo is dropped, and LLVM is not needed. The earlier study is
  kept in [archive/servo-feasibility.md](archive/servo-feasibility.md).
- YouTube, Spotify and Apple Music must work, including DRM-protected playback. No protection is
  bypassed.
- If InPrivate mode blocks DRM, the browser uses a normal profile that is erased on exit, except for
  allowed sites.
- The README states that WebView2 and the DRM module are proprietary.
- WebView2 stays behind the `engine` module.

Starting layout, to be adapted:

```
src/
  main.rs
  app/        state and life cycle
  engine/     WebView2 integration
  ui/         bars, tabs, palette, settings
  privacy/    blocker, HTTPS, links, site data
  network/    proxy and Mullvad mode
  storage/    bookmarks and settings
tests/
docs/
```

## 3. Features

### Browsing

1. **Navigation**: address bar for URLs and DuckDuckGo searches, back, forward, reload, stop.
2. **Tabs**: vertical layout by default, or classic layout at the top. The setting applies without a
   restart.
3. **Command palette**: Ctrl+K, searches tabs, bookmarks and actions.
4. **Shortcuts**: Ctrl+T, Ctrl+W, Ctrl+L, Ctrl+R, Ctrl+Tab, Ctrl+Shift+T, and the usual shortcuts for
   the features below. A reopened tab comes from memory, not from disk.
5. **Bookmarks**: stored locally, HTML import and export.
6. **Downloads**.
7. **Find in page**.
8. **Zoom**.
9. **Full screen**.
10. **Context menu**.
11. **New tab page**: search and bookmarks.
12. **Settings page**.

### Privacy

1. **Blocker**: ads and trackers, counter per page, can be turned off per site. It uses Brave's
   `adblock` crate.
2. **HTTPS only**: clear warning, exception possible per site.
3. **Link cleaning**: `utm_*`, `fbclid`, `gclid` and equivalents.
4. **Erasure on exit**: cookies, cache, history and site storage are erased, except for allowed
   sites. Bookmarks and settings are kept.
5. **Permissions per site**: camera, microphone, location, notifications.
6. **Mullvad mode**, off by default: web traffic goes through SOCKS5 at `10.64.0.1:1080`, reachable
   only when the Mullvad VPN is connected.
   - If the proxy is unreachable, everything is blocked. There is never a direct connection.
   - DNS is resolved by the proxy.
   - The state is always visible in the interface.
   - If the engine cannot meet these rules by itself, use a local relay reachable only from the
     machine.

Out of scope for v0.1: extensions, synchronisation, password manager, mobile, Linux and macOS.

## 4. Design

- Original identity, calm and careful. It does not copy an existing browser.
- One accent colour, one free font, free icons from a single family, regular spacing.
- Light and dark themes, following the system.
- Animations last 120 to 200 ms. They are turned off when Windows reduces animations.
- Hover, focus, loading, error and empty states are designed everywhere.
- The new tab page is polished.
- Sharp at 100, 150 and 200 % scaling. Usable from 800x600.
- Everything can be done with the keyboard, with a visible focus.
- Error messages say what happened and what to do.
- No purple gradient, no frosted glass everywhere, no emoji.

## 5. Privacy and security

- `docs/network.md` lists every connection made by the browser itself, including filter updates and
  the connections WebView2 makes to Microsoft.
- Everything WebView2 sends that can be turned off is turned off, as long as DRM playback and the
  security updates of WebView2 keep working. The rest is listed in `docs/network.md` and in the
  README.
- Certificate verification is never disabled.
- Visited URLs are not logged by default.
- The words "anonymous", "untraceable" and "as safe as Mullvad Browser" are never used.
- The README says that the software is experimental and not recommended for banking or sensitive
  accounts.

## 6. Code quality

- 500 lines at most per file, except generated files. Any exception is recorded.
- One file, one responsibility. No catch-all module.
- Comments only say what the code cannot: a reason, a limit, a workaround. `SAFETY` comments, public
  API documentation and licence notices are kept.
- No abstraction made in advance, no dead code, no dependency for three lines.
- No `unwrap()` or `expect()` on an error a user can meet.
- `unsafe` is forbidden unless justified and isolated.
- `cargo fmt --check`, `cargo clippy -- -D warnings` and the tests that concern the change pass before each commit. The whole series of tests
  passes once, before a version is published.
- Small commits in the Conventional Commits format. No secret, token or personal path.
- Code, commits and technical documents are in English. The README also has a French version.

## 7. Licences

- The licence is checked before any code is reused, and original notices are kept. No GPL or AGPL
  code.
- Dependencies are checked with `cargo-deny`.
- Filter lists have their own licences. EasyList is under GPL v3 or later and CC BY-SA 3.0 or later,
  the uBlock Origin lists are under GPL v3. They are downloaded, never embedded.

## 8. Tests

- Unit tests: URL parsing, link cleaning, HTTPS rules, bookmarks, settings.
- Integration tests with a local server, without depending on external sites.
- Erasure: check on disk that nothing remains after exit.
- Mullvad: cut the proxy and prove that no request goes out directly. Test DNS and WebRTC leaks.
- All tests run locally. The CI file is prepared, but nothing is pushed and no GitHub repository
  exists yet. This does not block the work.
- Playback on Spotify and Apple Music is checked by the owner at the end, because it needs accounts.
  The exact steps are written in `docs/manual-tests.md`.
- Our own binary is inspected before release: network connections, files written, personal paths,
  forgotten strings.

## 9. Release files

README in English and French, LICENSE, CONTRIBUTING, SECURITY, screenshots and binaries.

## 10. Decisions

- Routine decisions are made during the work and recorded in `docs/decisions.md`.
- The owner's agreement is required to install software, delete anything outside the project, create
  the GitHub repository, push or publish.
- When one point is blocked, work continues on the others.

## 11. Checked first

These questions were answered before the rest was built. The reasons are in
[decisions.md](decisions.md).

1. **DRM**: protected playback works in a normal profile and in InPrivate mode.
2. **Erasure**: a normal profile can be erased while keeping allowed sites, on exit or at the next
   start after a crash.
3. **Interception**: an internal extension sees pages, frames, scripts, workers and WebSockets.
4. **Mullvad mode**: the engine sends pages, names and downloads through SOCKS5 and stops when the
   proxy does. Calls through WebRTC are limited to the proxy.
5. **Interface**: HTML and CSS in a second view above the page, instead of egui.
6. **Connections to Microsoft**: the ones that remain are listed in [network.md](network.md).
