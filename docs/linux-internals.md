# Brume on Linux, for the developers

How to install Brume is in [linux.md](linux.md). This page says how it works, what was tried, and what was learned.

WebView2 does not exist on Linux, so another engine is needed there. Everything above the engine and the
platform (`src/app`, `src/storage`, `src/privacy`, `ui`) is the same program.

A Flatpak is among the files to download too. What it cannot do, read in its permissions:

- it only sees the folder of the downloads, so the bookmarks of another browser cannot be imported from its folder;
- its engine is the one of the runtime of GNOME: `flatpak update` brings its security fixes, not the system;
- it is not on Flathub: a new version of Brume is a new file to install. Only the runtime comes from Flathub;
- its data are in `~/.var/app/local.brume.Brume`, apart from those of the other packages.

## Choice of the engine

Compared on 24 December 2026, from the documents of each project. No engine is written from scratch.

| | WebKitGTK 2.54 | CEF 150 (Chromium) | Servo 0.9 |
|---|---|---|---|
| Size to ship | Nothing: a package of the distribution, 38 MB on Arch | 246 MB, compressed, in the "minimal" build | Built into the program |
| Memory | One process per page, replaced when the site changes. Libraries of the system. A limit can be set | One process per site instance, its own copy of every library | Not published |
| Sites | A full engine, the one of GNOME Web. Close to Safari | The same as Chrome | "Please don't log into your bank with Servo just yet!" |
| Isolation of pages | `bubblewrap`, always on in the API 6.0 | Sandbox of Chromium | Not found in its documentation |
| Security fixes | 8 advisories in 2026. The distribution installs them | Every version must be shipped again by Brume, a new branch every 4 weeks | A new version each month |
| Licence | LGPL 2.1 and BSD, linked dynamically | BSD | MPL 2.0 |
| Protected media (Spotify) | Off, except in experimental builds | Not found in its documentation | Not found in its documentation |

None of the three projects publishes figures of memory that can be compared. The column says how they
work, not how much they use: this must be measured.

**WebKitGTK is used**, in its API 6.0, with GTK 4.

- The security fixes arrive with the updates of the system. With CEF, a tester who does not update Brume
  keeps the known holes of an old Chromium.
- The isolation of the pages is always on: the API 6.0 has no function to turn it off.
- Its content filters are compiled once and run in the engine, so the blocker does not need an extension.
- Ubuntu 22.04 and 24.04, Fedora 44 and 45, and Arch have the package.

What this costs: Spotify and Apple Music do not play, and a site written only for Chrome can fail. CEF stays
the fallback if these sites matter more on Linux than the size and the updates.

Servo was already put aside on Windows (`archive/servo-feasibility.md`). Its own site still advises against
serious use.

## Building

On Ubuntu 22.04 or later, with Rust and these packages: `build-essential pkg-config libgtk-4-dev
libwebkitgtk-6.0-dev bubblewrap xdg-dbus-proxy`.

```
cargo build --locked --bin brume
```

## Packages

```
scripts/linux/program.sh   # builds target/linux/brume in a container of Ubuntu 22.04 (needs docker)
scripts/linux/package.sh   # makes target/linux/dist and its SHA256SUMS
```

A program needs a C library at least as recent as the one of the system that built it: the container keeps it at
glibc 2.35, and `package.sh` refuses a program that asks for more, that uses a library unknown to the packages, or
that names a folder of the computer that built it. None of the packages holds the engine: the system keeps it up to
date.

| File | For | What it asks for |
| --- | --- | --- |
| `.deb` | Ubuntu 22.04 and later, Debian 12 and later, Kali | The engine and the tools of its boxes. Adds the rule of AppArmor, and takes it away when it is removed |
| `.rpm` | Fedora, openSUSE | The same, by the names of the libraries, which are the same in both |
| `arch/PKGBUILD` | Arch | The archive `.tar.gz` in the same folder, then `makepkg -si` |
| `gentoo/` | Gentoo | The archive in `DISTDIR`, and the folder in a local repository |
| `.flatpak` | Every system with Flatpak and Flathub | The runtime of GNOME. `package.sh flatpak` is only made on demand, with `flatpak-builder` |
| `.AppImage`, `.run` | The others, without a password | Nothing: they say what is missing and give the command to type |
| `-setup.run` | The same, with the window of the Windows installer | GTK 4 for its window. In `~/.local/share/brume-app`, with an entry in the menu that can uninstall |

`packaging/linux/checks.sh` is the only place that knows what a system has to bring. It is copied in the launcher of the
packages (`launch.sh`), in the `.run` and in the AppImage (`start.sh`). `brume --check` says what is missing with one command
to copy, and nothing else in the script changes the system. An AppImage unpacks its program in the folder of the
user, like the `.run`: the rule of AppArmor needs a path that stays, and Brume has to start again after an AppImage was
unmounted.

`scripts/linux/try.sh` installs a file in a container of any system, opens a page with an ordinary account, and looks for
its color on the screen. `scripts/ci/linux.sh` does it for all of them on a machine of GitHub.

## What differs from Windows

| | On Linux |
| --- | --- |
| Blocker | The lists become filters of the engine, compiled once. Two things are lost: the number of blocked items, and the rules that no filter of WebKit can express (about 5,500 of 141,700) |
| Data of the sites | Only in memory: the session of the engine is always ephemeral. Brume writes itself the cookies of the sites that the user keeps (`src/app/kept_cookies.rs`), half a second after they change, and adds them to the new session before its first page. Cookies without a date and `HttpOnly` ones come back too. The other storages of a site are lost: the engine gives no way to read them |
| Key of what is written | 32 random bytes in the Secret Service of the session (`src/platform/linux/seal.rs`), asked once, never with a question to the user. AES-256-GCM, a new nonce for each file, the use of the file as associated data. Only `cookies.bin` and `session.bin` are written with it: the passwords, the history and the groups stay unavailable. The key crosses the bus of the session in clear, and any program of the user can ask for it, as for every secret of the keyring |
| Sleeping tabs | The engine slows a hidden page down but cannot pause it. Brume closes it after the same time as on Windows, unless it holds the work of the user. The connection that a page keeps open with its site is not seen |
| Downloads | No pause. The address that the engine writes next to each file (`user.xdg.origin.url`) is emptied |
| Menu of a page | An image cannot be copied, only its address: the engine offers no way to do it |
| Import | The bookmarks stay. The history and the cookies are forgotten when Brume closes |
| Proxy | A proxy that asks for a password cannot be used |
| Password of a site reached by a link | **Not settled**, rare: the question can come before WebKit says that the page starts. Brume then takes it for the one of a stranger and refuses it: the user sees the page for those who have no password, and was asked nothing. No password leaves. A reload asks again (read, not tried). 0 times out of 20 on a quiet machine, once out of 75 when Brume was held for a few milliseconds again and again, once in a whole series (`passwords::another_site_asks_when_a_page_leads_to_it`). The place is `asked` in `src/engine/webkit/navigation.rs`, for both interfaces. A question kept until the page starts needs a time limit: the frame of another site never starts one |
| Password of a site named by an IPv6 address | **Not settled**: never asked, as WebKit does not say which server wants it. |
| Page that leads elsewhere all the time by a script, or that stops everything | It can stay about a second under the address that was typed. An empty page then takes its place, and the address is opened again, once. Towards another site, the button Back has one step too many afterwards |
| Bubble | Only here for now, see [decision 55](decisions.md#55-the-bubble-a-page-that-stops-talking-when-the-user-starts) |

Off, with a message, because nothing on Linux protects them the way Windows does: the vault, the key of
VirusTotal, the sandbox for files, the veil. The texts that wait until the user sends them are held on Windows
only: WebKit gives no request to the browser before it leaves.

At the very first start, the pages opened before the lists arrive are not filtered. If the lists cannot be
compiled, Brume says it, but HTTPS-only mode loses its second barrier.

The engine says nothing when a connection closes before the end of a file. Brume compares the bytes with the size
that the server announced, and the relay of a bubble breaks its side when the site broke the other one. A file cut
short is shown as interrupted and removed from the folder. Without a size, or with a packed file
(`Content-Encoding`), the end cannot be checked: the file stays, with a warning instead of a tick. libsoup 3.0.7
(Ubuntu 22.04) also needs this for a file sent in pieces; 3.6.6 (Gentoo) sees that the last piece is missing.

Brume does not start when `bubblewrap` cannot isolate the pages. Ubuntu forbids it to unknown programs since
version 23.10: the launcher shows the rule to add and never works around it. The rule names the folder of Brume, in
which another program of the same account could put itself.

## Gentoo

| | |
| --- | --- |
| Package | `net-libs/webkit-gtk`, slot `6`. The slots `4` and `4.1` have another interface |
| Options | `wayland`, `gstreamer` (sound and videos), `seccomp`. The last one is what gives the engine its sandbox (`ENABLE_BUBBLEWRAP_SANDBOX`); the base profile forces it, so only a deliberate change takes it away. The launcher refuses to start then |
| Package already built | Only given for the same options. The profiles for desktops lack `keyring`, and Gentoo then builds the engine for hours |
| Codecs | The engine asks for none of `gst-plugins-good`, `-libav`, `-vpx` and `-pulse`. Without them, WebKitGTK 2.54.3 stops the process of a page that holds a video |
| `systemd` | Only the journal of the engine. Brume needs neither systemd, nor elogind, nor a session bus |
| musl | Not possible: the program is made for glibc 2.35 or newer |

Tried on 2026-12-24 with the official stage 3 (OpenRC, profile `desktop`, WebKitGTK 2.54.3) in WSL: X11, Wayland in
Weston, the sandbox of the pages, H.264 with AAC, VP9 with Opus, the sound up to a silent output, HTTPS only, the
bubble, files cut short. OpenRC and D-Bus were running, but elogind does not start in WSL. The launcher named a
library that was taken away on purpose, and its command brought it back. A musl system, an engine without its
options and a kernel without namespaces were only simulated.

## What was tried

On 25 December 2026, with version 0.3.0, on the machine of GitHub (`scripts/ci/linux.sh`). Each package goes in a new container of its
system, first in a former version, then in this one, and is then removed: nothing of it stays but the data of the user. The
program opens a page of the machine on a hidden screen (`scripts/linux/seen.py`), and the colour of the page has to cover the
picture.

| System | Engine | Files |
| --- | --- | --- |
| Ubuntu 22.04.5 | WebKitGTK 2.50.4 | `.deb` |
| Ubuntu 24.04.5, with AppArmor | WebKitGTK 2.52.6 | `.deb`, `.run`, AppImage, `-setup.run`, Flatpak |
| Debian 12 | WebKitGTK 2.50.6 | `.deb` |
| Debian 13 | WebKitGTK 2.54.5 | `.deb`, `-setup.run` |
| Kali rolling | WebKitGTK 2.54.5 | `.deb` |
| Linux Mint 22 | WebKitGTK 2.52.6 | `.deb` |
| Fedora 45 | WebKitGTK 2.54.5 | `.rpm`, `.run`, AppImage, `-setup.run` |
| openSUSE Tumbleweed | WebKitGTK 2.54.5 | `.rpm` |
| Arch | WebKitGTK 2.54.6 | `PKGBUILD` with the archive, `.run` |
| Gentoo | WebKitGTK 2.54.3 | `www-client/brume-bin` with the archive; the `.run` was installed in the menu, not opened |

In a container, the AppImage unpacks itself instead of mounting itself; on Ubuntu 24.04 it mounts itself, as for a user.
`--install`, `--uninstall`, `--software`, `--check` and `--report` were run on Ubuntu 24.04 with the `.run`, and the first two with the
AppImage. Nobody clicked on "Uninstall" in the menu of a desktop: the command behind it was run.

Under Wayland (25 December 2026, test build, WebKitGTK 2.52.6), Brume was driven with a mouse and a keyboard in Sway
1.9, without a real screen, and each picture was looked at: the start in French, the menu of a page, a text typed, copied and
pasted, a file saved, a password given to a site, a bubble, the full screen and the palette. It showed one more defect: after
Ctrl+L, when the window lost the keyboard and got it back, what was typed went to the page. It now goes to the address bar.

`scripts/linux/wayland.sh PROGRAM` does the most useful part of it again, and checks each step by the colors of the screen, the
requests received by its own site or the file that was saved: the page, its menu, a text typed with accents, copied and
pasted, an address typed after Ctrl+L, a file, a password. With the program of before the correction, it says that the page
received the address.

Older trials, in WSL: Ubuntu 22.04 (systemd) and Gentoo (OpenRC). No real computer has started Brume on Linux yet.
Never tried:

- a real graphics card, AMD included: the pages were drawn by the processor;
- a real desktop, GNOME or KDE for example: Weston, Sway and Openbox only;
- a real sound card, and the videos of YouTube (the site asked for an account);
- Gentoo with systemd.

## What was learned

- WebKit refuses a whole list for one word that it does not know. `csp_report` had to become `csp-report`.
- The property `uri` of a view changes when an address is asked for, long before a page arrives. Taken for a
  move, it made Brume forget that it had asked for HTTPS.
- A port that is not for pages (9, 25) gives an empty page without any error.
- The script of a page being left can stop the address that the user has just typed: WebKit gives it up as soon as the
  script says `location =`, `stop()` or answers `beforeunload`, and only says so when the page had started. Brume then puts an
  empty page in the place of the old one, whose scripts no longer run, and opens the address again, only once.
  While this was written, the test `a_site_asks_again_after_a_wrong_password_and_after_a_cancel` failed once: its page was asked
  for twice in 0.7 seconds. **Not explained**; it did not come back in the 20 runs that followed.
  When `stop()` comes between the answer of the browser and the start of the page, WebKit says nothing at all: seen in a trace.
  Brume asks the page something trivial right after its answer. The messages keep their order, so the reply comes after all that the page was doing:
  towards the same site, the start always came before it, even from a page that worked for 2.5 seconds in `beforeunload`. Another site needs
  another process, and its start came 0.1 to 0.2 second after the reply, 0.74 at worst on a loaded machine. Hence one second, counted from the reply.
  A page can also cut the load when the site answers: WebKit then says « Frame load interrupted », as it does for a file and for an empty answer.
- A listener that holds its own view keeps the process of a closed page alive.
- A hidden view can have the keyboard of its window, and GTK then gives the keys to nobody but the window. When Brume starts, that lasts
  until the page arrives or the interface is ready.
- The C library keeps the memory that a program frees. After the lists were read, 420 MB stayed in the process
  of the interface until Brume asked for them to be given back (`malloc_trim`): 633 MB became 212.
- WebKit keeps the processes of the sites that were closed for five minutes, up to thirty of them, to open them
  again faster. Tests on a single site never showed it. The model `DocumentBrowser` keeps none, but a context only
  reads it when it is made: Brume sets it on a first context, thrown away. With five sites open, then four closed,
  6 processes and 1,623 MB became 2 processes and 880 MB (Ubuntu 22.04 in WSL, test build).
- A page that WebKit takes back from memory (`enable-page-cache`) comes without the rules of its content filters:
  after "Back", the hidden ads were shown again. Brume has the page opened again instead.
- A page can leave for a plain address before the browser is asked. The rule of "HTTPS only" was taken away for the
  sites that may do without encryption: from there, a script could open any other site in clear. It now stays on
  every page and names these sites.
- The commands of the menu of the engine only work once it has shown this menu itself. Brume draws its own: "Copy" did
  nothing, without an error. It now asks the view for the same thing.
- The engine names the server that wants a password, and not the page. Its port is 0 for port 80, but 443 for port 443.
  Taken for another page, the question was never asked, and the page waited for ever.
- When a page leads to another one, the property `uri` still gives the first one when the load starts. Brume chose its
  rules from it: a site without blocker freed the next one from it, by a link, a script or a form. The address now comes
  from the first request of the page.
- The engine takes its language from the locale of the system, which may not be installed, and forgets `LANGUAGE`: the installer
  spoke French and Brume English. Brume now gives it the language of the desktop.
- The interface says a little late that a field is used. A page that arrived in between took the keyboard: out of 20 tries on
  a loaded machine, 7 letters typed after Ctrl+L went to the page.
- A question for a password comes from the process of the network, and the first request of the page from the process of the
  page: in any order. When the question came first, Brume took it for the one of the page before, and the new page opened for
  ever (seen once, in a whole series of tests). Made to come first each time, 20 questions out of 20 are now shown.
- The names of the links are looked up in advance (`LinkDNSPrefetch`), even through a proxy. In a bubble, this
  told the resolver where the page wanted to go.

Sources:
[WebKitGTK advisories](https://webkitgtk.org/security.html),
[mandatory sandbox](https://webkitgtk.org/reference/webkitgtk/stable/migrating-to-webkitgtk-6.0.html),
[content filters](https://webkitgtk.org/reference/webkitgtk/stable/class.UserContentFilterStore.html),
[build options](https://github.com/WebKit/WebKit/blob/webkitglib/2.54/Source/cmake/OptionsGTK.cmake),
[supported distributions](https://docs.webkit.org/Ports/WebKitGTK%20and%20WPE%20WebKit/DependenciesPolicy.html),
[Gentoo package](https://packages.gentoo.org/packages/net-libs/webkit-gtk),
[forced options of Gentoo](https://gitweb.gentoo.org/repo/gentoo.git/tree/profiles/base/package.use.force),
[packages built by Gentoo](https://wiki.gentoo.org/wiki/Gentoo_Binary_Host_Quickstart),
[Arch package](https://archlinux.org/packages/extra/x86_64/webkitgtk-6.0/),
[CEF builds](https://cef-builds.spotifycdn.com/index.html),
[CEF branches](https://chromiumembedded.github.io/cef/branches_and_building),
[CEF sandbox](https://chromiumembedded.github.io/cef/sandbox_setup),
[Chromium processes](https://chromium.googlesource.com/chromium/src/+/main/docs/process_model_and_site_isolation.md),
[Servo downloads](https://servo.org/download/).
