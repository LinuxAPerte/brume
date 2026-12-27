# Roadmap

Status values: done, in progress, blocked, to do.

## To help

Known, open, and not started: tell in an issue that you take one.

| Where | What is seen |
| --- | --- |
| `behind::loading::a_tab_opened_behind_loads_before_it_is_chosen` | This test fails about every other time, in both styles: a page opened behind is sometimes about 50 pixels taller than the one that is shown |
| `names::a_page_does_not_hold_back_the_one_that_the_user_opens` | This test fails about once in 35, and nobody knows why |
| `blocker::what_a_page_asked_for_does_not_count_for_the_next_one` | This test fails about once in 60, and nobody knows why |
| `handover::tests::the_keyboard_leaves_an_engine_that_waits` | This test often fails among the others, and never alone. It opens a window on the desktop: another window that takes the keyboard may be the reason |
| `sleeping::shortage::the_heaviest_tab_goes_first_and_a_text_stays` | This test failed once in a full series on 2026-12-27, then never again: 18 times out of 18 with the same version, alone and under load |
| Tests with the fast bars | With `BRUME_OPTIONS="--native --style simple"`, 35 tests of `browser` fail, and 0.4.2 fails the same ones at the same lines. `sealed::closing::a_text_does_not_leave_with_the_window` also fails about one time in four with a development build, never with a released one (18 times out of 18, with 0.4.2 and 0.4.3): a new page is sometimes hidden for a moment as it opens and says so, with an empty text |
| `sleeping::arrivals::a_page_that_nothing_would_give_again_is_never_closed` | This test failed once on a busy computer on 2026-12-27, then never again: 18 times out of 18 alone, and 3 times out of 3 in the same conditions |
| `names::a_page_does_not_read_an_address_typed_before_the_interface_is_there` | This test fails about once in 50 on a busy computer, in version 0.4.0 too: the Ctrl key that it imitates is lost, so the letters go to the page. With real keys, no letter went to the page in 652 words of version 0.4.0 |
| Fast bars | The preview of a tab, the closed tabs, the groups in the menu of a tab and "All tabs" in the main menu are missing. Three comparisons that `cargo test` leaves out stay red until then: `same_menus::the_main_menu_is_the_same`, `same_menus::the_menu_of_a_tab_is_the_same` and `same_palette::the_palette_is_the_same` |
| Memory in the Pixel style | Its drawings take about 50 MB more in the process that draws |

## Version 0.4.5

| Step | Content | Status |
| --- | --- | --- |
| Opening | A brush of mist writes the B of Brume, then the page appears through a torn hole and the B becomes its logo | done |

## Version 0.4.4

| Step | Content | Status |
| --- | --- | --- |
| Card of a group | Everything holds in it, its changes show at once, and a menu waits for the mouse to reach its other lines | done |
| Shortcut of the groups | `Alt+Shift+G` makes a group or folds it, and `Ctrl+K` finds the groups | done |
| Protections | Block, hold, isolate and forget each have a switch | done |
| Movements | The star, the button to load again, the downloads and the labels answer what has just happened | done |
| New version | The mist of the first opening shows once after each update | done |
| Installer | One question, the style, with a real picture of each. Brume comes out of the hills while it is installed, and the hills move | done on Windows |
| Trial of a style | It opens the start page of Brume and a short guide, instead of invented sites | done on Windows |
| Pictures | Those of the installer, of the settings and of the styles in the README show Brume on real public sites | done |
| Icon of a bookmark | It follows the one of its site, which can be dark by day and light by night | done |
| Blue screen of Windows | The README has a drawing of it: no program could take its picture | to do |
| Fast bars | They have neither this mist nor the groups in `Ctrl+K` | to do |
| First opening of the settings | In the Simple style, one stop of about 190 ms, whose cause is unknown | to do |

## Version 0.4.3

| Step | Content | Status |
| --- | --- | --- |
| Groups of tabs | Coloured labels in the strip, eight colours, and at the top, the tab in use stays next to a folded label | done |
| Height of the tabs | It counts at the top and in the narrow column too | done |
| Arrows in the settings | They go through the pages of the settings, then back to the tab that they came from | done |
| Movements | No more jerks, 100 to 260 ms, and what closes fades | done |
| First opening | Mist, the logo and a word of welcome, once | done |
| First change to the Pixel style | The graphics card prepares the drawings: one stop of about 110 ms, once in a session | to do |
| Pictures of the README | They still show the page of the demonstration | to do |
| Brume's own screens in Rust | The fast bars exist for the Simple style only | to do |

## Version 0.4.2

| Step | Content | Status |
| --- | --- | --- |
| Pixel style | One structure for both styles, new icons, menus, settings and page of all the tabs | done |
| Movements | The held tab follows the mouse, the pages and choices of the settings move, another theme opens in a circle | done |
| Logo in the taskbar | After an update, Windows still showed the former one | done on Windows |
| Letters typed at the opening | On Windows, 21 words out of 652 lost letters on an overloaded computer. None went to the page | to do |
| Two sudden stops in a row | The data of the session before stay in `engine.gone-…` when the start that erases them is stopped too | to do |
| Slow start after an update | Once in 15 trials, Brume took more than a minute to come back | to do |

## Version 0.4

| Step | Content | Status |
| --- | --- | --- |
| Simple style | Tabs in groups on the side, pinned sites, all the tabs at once, a colour to choose, settings by pages | done |
| Pixel style | The same parts as the simple one with its own look, and its size, letters and icons to choose | done |
| Installer | The choice of the style with real pictures, and a trial with a short guide and without the network | done on Windows |
| New versions | Announced by Brume, checked with a signature, installed after a click | done on Windows; on Linux, the page of the version opens |
| Bars drawn in Rust | The bar and the column of the Simple style | in progress, behind an option |

## Version 0.2

The content of each step is described in its [specification](spec-v0.2.md).

| Step | Content | Status |
| --- | --- | --- |
| Design | Squared paper and the [stroke of mist](identite/CHARTE.en.md), icons on one grid, light and dark | done |
| Installer | Small installer in English and French, without administrator rights | done, except a [real installation](manual-tests.md#7-installer) |
| Speed | Start, memory and opening of a tab measured against Edge | [done](speed.md) |
| Downloads | Files that can harm are set aside, described, then kept or deleted by the user | done |
| Sandbox | A file opened in Windows Sandbox, with everything cut | done, except the [test in a real sandbox](manual-tests.md#8-sandbox) |
| Import | Bookmarks, history, passwords and Firefox cookies | done, except the [choice of a real file](manual-tests.md#9-import-and-passwords) |
| Vault | Encrypted passwords, Windows Hello, filling after a click | done, except the [test of Windows Hello](manual-tests.md#9-import-and-passwords) |
| VirusTotal | Search by fingerprint, turned off by default | done, except the [test with a real key](manual-tests.md#10-virustotal) |
| Hidden tabs | They close after a minute or two, and come back at the same place behind their picture. Those that cannot close stop | done |
| Tabs opened behind | They load at once, or once the user chooses them in the economical mode | done |
| Turbo mode | For chosen sites: no script of the other sites, no film before a press | done on Windows |
| Veil | The window leaves the shared screens, by hand or for chosen sites | done |
| Sealed texts | What is typed waits for the user before it leaves for another site | done on Windows, with [written limits](decisions.md#53-what-is-typed-stays-in-the-page-until-it-is-sent) |
| Graphics memory | The process that draws is replaced when it keeps too much | done |
| Memory | Measured against Edge, Brave and Firefox on real sites | in progress |
| Security | Attempts to break the import, the vault, the downloads and the sandbox | done |
| Linux | [First version](linux.md) with WebKitGTK, in packages for each system | done, tried on one real PC |

## Version 0.1

The content of each step is described in the [specification](spec.md).

| Step | Content | Status |
| --- | --- | --- |
| - | [Feasibility study of Servo](archive/servo-feasibility.md) | archived, engine dropped |
| 0 | WebView2 checks: DRM, erasure, interception, proxy, interface | done |
| 1 | Project base, CI file for Windows, window showing a page, visual base (colours, font, icons, themes) | done |
| 2 | Address bar and navigation | done |
| 3 | Tabs, vertical and horizontal layouts | done |
| 4 | Command palette, shortcuts, bookmarks, new tab page, settings | done |
| 5 | Downloads, find in page, zoom, full screen, context menu, permissions | done |
| 6 | HTTPS-only mode, link cleaning, blocker | done |
| 7 | Data erasure and allowed sites | done |
| 8 | Mullvad mode and leak tests | done |
| 9 | Binary inspection, full review, steps for the Spotify and Apple Music tests | done, except the listening tests |
| 10 | README, LICENSE, CONTRIBUTING, SECURITY, screenshots and binaries | done |
