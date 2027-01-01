# Development

## Build

You need Windows 10 or 11 (only Windows 11 has been tested), the [WebView2 runtime](https://developer.microsoft.com/microsoft-edge/webview2/)
(already part of Windows 11), [Rust](https://rustup.rs) 1.92 or later with the MSVC toolchain, and
the C++ build tools of Visual Studio.

```
cargo build --release
target\release\brume.exe
```

The interface is embedded in the binary. There is no other build step.

## Checks

```
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --no-fail-fast
cargo deny check
```

Without `--workspace`, the installer is left out. `cargo test` also starts the real browser, with a new
data folder and on a hidden desktop: the tests in `tests/browser` control it through the developer tools of
the engine. Their sites and their proxy are local. They need the WebView2 runtime.

On Linux, only `cargo test --bin brume` and `cargo test --test linux` can run. The second one starts the real browser
on a hidden screen and needs `Xvfb`, `openbox`, `xdotool`, `dbus-run-session` and `gnome-keyring-daemon`.

`cargo test -p brume-native -- --include-ignored` also compares each menu, question, panel and form of the web interface with
those that Brume draws. `cargo test --test interface -- --include-ignored` tries the button that gives something to a page, with the
time and the order of the gestures chosen by the test. Both need `node`, so `cargo test` alone leaves them out.

A few of them follow the clock: the notice of the full screen lasts 4 seconds, the graphics process waits for
20 seconds without a new page, and the first limit of VirusTotal lasts one minute. They fail when the machine is so busy that they come too late: run them again alone.

Two variables change the tests of the browser. With `BRUME_USED_PROFILE=1`, every profile was already used once. With
`BRUME_FALSE_DEVICES=1`, the engine imitates a camera and a microphone: only for a machine that has none.

The new versions of Brume need a key that everybody knows, in `tests/updates`, and that the program given to people refuses:

```
cargo test --features update-tests --test browser updates::
```

Without the option, only the tests of what the real program refuses run. Both write the same `brume.exe`: do not run them at the
same time in one folder of builds.

Before each commit, `cargo fmt`, `cargo clippy` and `cargo deny` pass, with the tests that concern the change: `cargo test --test browser downloads::` runs
one part of them. The whole series passes once, before a version is published, except those of
[the list of what is open to help](roadmap.md#to-help). `cargo-deny` checks the licences, the sources and the known
vulnerabilities of the dependencies, with the rules of `deny.toml`.

## Speed

```
cargo bench --bench speed
```

It compares Brume with the Edge of this PC and takes about fifteen minutes, during which the PC must do
nothing else. The two browsers take turns, twelve times each, on a desktop that is not shown:

- they open the same small page, served by the program itself, which tells when it is drawn;
- both have a new profile, used once before the measure. Your own profile of Edge is not touched;
- the memory is the private memory of all the processes of the browser, ten seconds after the last page;
- Edge starts with `--disable-sync --allow-browser-signin=false` and without its first run pages.

The result is the median, with the lowest and the highest figures. Every single figure is printed too.

- `--rounds <number>` changes the number of turns, and `--no-edge` leaves Edge out;
- `--before <program>` adds another build of Brume;
- `--timelines <number>` makes this many starts more, and prints when each step of them ends;
- `--engine "<options>"` adds the same build of Brume with these options of the engine;
- two figures only exist for Brume: an address typed in a new tab, counted from the last key, and the return to a page
  that the memory saver closed, sooner than it really does, without the mouse on its tab before;
- the processor at rest is the work of all the processes for ten seconds, while nobody touches the browser.

## Memory

```
cargo bench --bench memory -- --rounds 3 --minutes 1,7
```

It compares Brume with Edge, Brave and Firefox, when they are installed, on real sites. The figure is the
private memory of all the processes of the browser, and the result is the median of the rounds:

- every browser has a new profile and its own desktop, which is not shown. Yours are not touched;
- they go through the same steps at the same time, so the pages and the network are the same;
- `--case video` measures the browser when it is empty, then a film of twenty seconds shown and hidden. Edge
  records this film once, and every browser plays the same file from this machine;
- `--case youtube` does the same with a real film of YouTube. The site sometimes asks for an account: this is
  written, never worked around, and not asked again;
- `--case tabs` opens ten known sites, one every four seconds, and reads the memory after `--minutes`, counted
  from the last one. This is the case that compares the browsers;
- `--consent`, with this case, presses the button that accepts the cookies on each site that shows one while it is
  in front. Every site then stays in front for eight seconds more, in every browser, Firefox is left out, and the
  figure has its own name. The number of banners is written with it;
- `--brume <program>` measures this version of Brume instead of the one of the folder, `--before <program>` adds
  another one, and `--only <names>` keeps some browsers;
- `--at-once <number>` makes several rounds at the same time, each with its own profiles. It needs about 1.5 GB
  of free memory for each browser: with less, Windows takes memory back from them and the figures are wrong. The
  free memory is written with each figure.

Each figure comes with the resident memory, which is what the processes really occupy but counts several times
what they share, and with the number of pages alive in the engine, without their frames and their workers. Brume
closes the hidden pages and the others keep them: the memory that it gives back is paid when the user returns,
and the case `return` measures that price.

### Tabs opened behind

`--case background` opens the same ten sites from a local page with ten links, which stays in front. It has its
own table, because it is not the same work: a browser can wait for the first click before it loads such a tab,
and a tab that was never loaded is not an open page. The lines printed during the measure say how many sites were
loaded just after the last tab was opened, and how many tabs really stayed behind. The page with the links counts among the pages alive.

Edge and Brave receive a press of the middle button. Brume receives the command that its interface sends for a tab
behind: Windows says that no button is held on a desktop that is not shown, so Brume would show the tab.
What Brume does with a middle press is therefore not measured here, and it is not the same path in its code: such a
tab is linked to the page that opened it.

### Return to a hidden page

`--case return` opens five pages, moves 800 pixels down in each one, hides them for `--hidden` seconds (150 if
nothing is said), then returns to each of them with Ctrl and a digit. One browser returns at a time. The pages are a
local one, one light site, one of middle size and one heavy, then a local page whose server was stopped. Two
times are measured from the key:

- the image: the window, read from outside with `PrintWindow`, has the most common colour of the page and at least
  half of its texts and images. A picture put above the window counts, a waiting screen does not;
- the usable page: it is loaded and drawn, a press reaches it, and it is at the same place. That means as many
  pixels above the window, or the same words in the middle of it, less than 50 pixels away in both cases: a site
  can remove an advertisement above while its page is hidden.

Each cell says how many times this came within twenty seconds, and how many pages were still alive before the
key. When the usable page never came, the page is lost for the user, even if its image was shown. The reason is
printed.

What these times do not say:

- reading the window takes 20 to 40 ms, so two images closer than that are equal. The usable page can come before
  its image for this reason;
- the key is sent to the window as a message, and nothing is drawn on a real screen;
- the press goes to the engine through the developer tools, not through the window. A picture that still covers the
  page would stop a real one: this favours a browser that shows such a picture;
- the other browsers are open meanwhile, with their pages hidden;
- a site can change between two loads. The heavy site is the one of the BBC, because the wall for cookies of The
  Guardian takes the press and stops the page from moving;
- the server says nothing about the cache, like many sites. A page that allows it could come back without the
  network.

`--sleep-after <seconds>,<seconds>` is given to Brume, and not to the version of `--before`. It closes the pages
sooner, to try the measure. Figures that count are made without it.

On a desktop that is not shown, Firefox never puts a second tab in front. It is started on the film itself, its
film is not measured hidden, and its ten tabs are measured with the first one in front.

## Start options

| Option | Effect |
| --- | --- |
| `<address>` | Opens this address. If Brume is already running with the same data, the running window opens it |
| `--data-dir <folder>` | Uses this folder instead of `%LOCALAPPDATA%\Brume`, with its own window |
| `--browsers-dir <folder>` | Looks for the other browsers in the folders `Local` and `Roaming` of this one, instead of those of the user |
| `--scale <number>` | Draws the interface at this scale, from 0.5 to 4, whatever the screen is |
| `--sleep-after <seconds>,<seconds>[,<seconds>]` | Times after which a hidden tab stops if it cannot be closed, and is closed if it can, instead of those of the settings. The third one is for the last tab that was left. For tests only |
| `--link <address>` | An address given by another program. All that follows is part of it, and never an option. Written by the installer |
| `--default-browser <file>` | Stands for the system: Brume is known there, and is the default browser once the file holds `chosen`. Opening the page of the system writes `asked` in it. For tests only |
| `--forget-after <seconds>` | Time after which a forgotten tab is closed, instead of the one of the settings, if they ask for it. For tests only |
| `--memory-file <file>` | Reads the part of free memory in this file, as a percentage, instead of asking the system. For tests only |
| `--engine-options <text>` | Adds options to the command line of the engine, under Windows and without the Mullvad mode. The last `--enable-features` replaces the others. For measures only |
| `--native` | Brume draws its bars itself instead of asking the engine for a page. Unfinished, and off by default: see decision 65. The settings have it too, for the simple style, and `--web` wins over them |
| `--web` | The interface is a page of the engine. It is so without this option, unless the settings ask for the other; the last one of the two wins |
| `--style <simple or pixel>` | Shows this style, whatever the settings say |
| `--choose-styles <first>[,<second>]` | Writes in the settings the styles that the user chose, the first one being shown, then ends without a window. For the installer |
| `--demo` | A short guide that is in the program, without the network, the other browsers and the vault. Needs `--data-dir`, with a new folder. Under Windows only: see [network.md](network.md) |
| `--steered` | Reads commands on the standard input and answers on the standard output, one line of JSON each. Whoever started the program can then control it: for tests only |
| `--timeline <file>` | Writes when each step of the start ends, after what the file already holds: milliseconds since 1970, milliseconds since the program started, and the step. For measures only |
| `--finish-update <program> [<address>...]` | Brume gives it to its own copy, to install a version already downloaded in `updates`, then to open the addresses. Not made to be typed |
| `--remote-debugging-port <port>` | Lets the developer tools of another browser connect to the engine. Anyone on this machine can then control the browser: use it for tests only |

## Layout

| Folder | Content |
| --- | --- |
| `src/app` | State of the browser and reactions to events. No `unsafe`, no Win32 |
| `src/engine` | What Brume asks of a web engine. `webview2` is the one of Windows |
| `src/platform` | What Brume asks of the system: window, dialogs and others. `windows` holds what is specific to it |
| `src/privacy` | Blocker, HTTPS rules, link cleaning, erasure. Plain code with unit tests |
| `src/network` | Check of the SOCKS5 proxy |
| `src/import` | Data of the other browsers, read from copies |
| `src/updates` | Search, checks and installation of the new versions |
| `src/storage` | Settings, bookmarks, imported history, vault and account of VirusTotal |
| `src/ui` | Embedded files of the interface and its icons |
| `ui` | The interface: HTML, CSS and JavaScript without a framework |
| `native` | The bars that Brume draws itself, with `--native`: from the same state, to the same commands. No `unsafe`, no engine, no system |
| `installer` | The installer and the uninstaller, a program of its own |
| `scripts/release` | The key of the versions, their signature and their draft on GitHub. Never given to users |

`unsafe` code is refused by the compiler outside `engine` and `platform`, and in the installer outside
its own `platform`.

### How it works

Everything runs on one thread. The engine and the interface push events in a queue, `app` handles
them, then sends the parts of the state that changed to the interface, as JSON. The interface sends
commands back. Work that takes time, such as preparing the filters, runs on another thread and comes
back through the same queue.

The interface is a transparent view that fills the window. The page view sits above it, over the
content area. When a menu opens, the interface moves above the page.

At exit, the engine stops first, then its folder is cleaned. If the browser was killed, the cleaning
happens at the next start, before the engine is started.

## Data

Everything is in `%LOCALAPPDATA%\Brume`:

| Name | Content | Erased on exit |
| --- | --- | --- |
| `settings.json` | Settings, and the sites with an exception or a permission | No |
| `bookmarks.json`, `icons` | Bookmarks and their icons | No |
| `blocker` | Filter lists and the rules made from them | No |
| `engine` | Data of the sites and of WebView2 | Yes, except for the allowed sites |
| `vault.bin` | Saved passwords, encrypted | No |
| `session.bin` | Addresses of the open tabs, encrypted, for the start after a sudden stop | Yes, and as soon as the user answers |
| `virustotal.bin` | The key for VirusTotal and the count of the requests, encrypted | No |
| `history.bin`, `imports.bin` | History brought from another browser, and what each import added, encrypted | No |
| `import` | Copies of the files of another browser, while they are read | Yes, at the next start, or when the reading ends |
| `updates` | The installer of a new version, its description and its signature | Yes, at the next start |
| `waiting` | Files that can harm, until the user keeps or deletes them | Yes |
| `sandbox` | Copy of the file opened in Windows Sandbox, and its configuration | Yes, or when the sandbox closes |

## Installer

```
powershell -File scripts\package.ps1
```

This makes `target\dist\brume-<version>-windows-x64.zip` and `target\dist\brume-<version>-setup.exe` from
the same files, and prints their SHA-256. The installer is then tried in a folder of its own.

`installer` is one small program, `brume-setup`. The script writes the files to install after its last
byte, in the format described in `installer/src/package.rs`. Without them, the program is the
uninstaller: the installer copies itself without its files as `uninstall.exe`. Under Windows, its only dependencies are
the `windows` and `png` crates, and it makes no connection. It is not signed: a signature is added at the end of
the file, where the format does not accept it yet.

To publish a version, put its installer in `dist\<version>`, with what changes in one to three lines in `nouveautes.fr.txt` and
`nouveautes.en.txt`. `scripts\release\publier.ps1 -Version <version> -SansEnvoyer` signs it and checks that Brume would accept it.
`scripts\release\cle-de-secours.ps1` copies the key that signs, behind a phrase, and gives it back with `-Rendre`.
Without `-SansEnvoyer`, `publier.ps1` also prepares a draft on GitHub, and only publishes it after a sentence typed by hand.

| Place | Content |
| --- | --- |
| `%LOCALAPPDATA%\Programs\Brume` | The program, `uninstall.exe`, and `installed-files.txt`, the list of what the uninstaller removes |
| Start menu and desktop of the user | `Brume.lnk` |
| `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Brume` | The entry of the installed applications |
| `%TEMP%\brume-demo-<number>` | Only while the user tries a style: the files of Brume, and its data. It is started there with `--demo`. The buttons are absent without WebView2 |
| `%LOCALAPPDATA%\Brume-setup.lock` | Only while it works, to keep a second installer away |

Both programs have the same options:

| Option | Effect |
| --- | --- |
| `--quiet` | Shows nothing and asks nothing. No shortcut on the desktop, the data is kept. The exit code is 0 only if it worked. The uninstaller ends just before its own file and its folder are deleted |
| `--places <folder>` | Puts everything under this folder, the shortcuts and a private registry file included. Brume is then opened with its data there too |
| `--language <en or fr>` | Replaces the language of Windows |
| `--style <simple, pixel or both>` | The style that Brume shows at its first start. With `both`, it is the simple one. Without this option, an update keeps the style as it is. The installer does not write the settings: it starts the installed `brume.exe --choose-styles` |
| `--copy` | Only used by the uninstaller, to start the copy that deletes it |

**Always use `--places` to try it by hand**, or it installs Brume for real. The tests of
`installer/tests/setup` start the program with this option on a hidden desktop, with its own temporary
folder, and press its buttons.

With `BRUME_PICTURES`, a folder, they also write a picture of each page there. The life of the version that people have,
from its own installer to the end, is an ignored test, which needs the path of this installer:

```
$env:BRUME_FORMER_SETUP = "dist\0.3.0\brume-0.3.0-setup.exe"
cargo test -p brume-setup --test setup -- --include-ignored
```

Another one installs several versions one over the other, then opens every page of the settings of the last one, and changes its theme
and its style:

```
$env:BRUME_SETUPS = "dist\0.4.0\brume-0.4.0-setup.exe;dist\0.4.2\brume-0.4.2-setup.exe"
cargo test -p brume --test browser upgrade:: -- --ignored
```

A new installation shows the page of the styles, and so does an update of a version older than 0.4 when the user asks for it.
Its pictures, in `installer/images`, and those of the appearance, in `ui/art/look`, are those of the real program. After a change of
the interface, make them again, then write them in both folders: 1584 × 992 in PNG for the first one, where `cells` is named `pixel`,
and 800 × 500 in WebP for the second one. The two pictures of the styles in the README, `docs/images/readme/style-*`, come from
the same test: they are those whose name has `site`. It opens public sites without an account, in a new profile, and makes the
other language with `the_real_sites_in_english`.

```
$env:BRUME_PICTURES = "a folder"
cargo test -p brume --test browser the_real_sites_in_french -- --ignored
```

### With `--native`

`native` receives the same JSON as the interface, and gives pixels. `src/app/bars.rs` puts them in the window, `src/app/helper.rs`
opens the page of the interface when something is needed that is not drawn yet, and closes it five seconds after. That
page costs a process: what is used often must not need it.

`native/examples/shot.rs` draws a state in a file, without a window. With `--steered`, `{"id":1,"ask":"state"}` gives the state
and `{"id":2,"ask":"parts"}` what can be used and where. `{"id":3,"press":"Menu"}` uses one of these parts, and
`{"id":4,"run":{…}}` runs a command of the interface.

## Interface

The colours, sizes and durations are in `ui/css/theme.css`. Then come `ui/css/simple/theme.css` for the simple style, `ui/css/shared`
for the parts of both, and `ui/css/pixel`. Texts are in `ui/texts`, with the same
keys in each language: a test checks it. A script is found by the `import` of another one, and a style sheet by its line in
`ui/index.html`. A new picture or font must be added to the table in `src/ui/mod.rs`.
