# Roadmap

Status values: done, in progress, blocked, to do.

## To help

Known, open, and not started: tell in an issue that you take one.

| Where | What is seen |
| --- | --- |
| `names::a_page_does_not_hold_back_the_one_that_the_user_opens` | This test fails about once in 35, and nobody knows why |
| `blocker::what_a_page_asked_for_does_not_count_for_the_next_one` | This test fails about once in 60, and nobody knows why |
| `at_work::writing::a_wrong_word_is_put_right_with_a_right_click` | This test fails about once in five: no word is proposed during the whole test, and nobody knows why |
| `phishing::a_fake_page_is_stopped_and_its_site_stays_open` | On a very busy computer, this test fails about once in thirty: the engine asks for the page before it hears the refusal. Nothing of the page is shown |
| `same_menus::the_menu_of_a_page_is_the_same` in `native` | The menu of a right click has a row of buttons since the glass, and the one of the fast bars, which are off by default, does not |
| `crowd::everything_stays_in_a_small_window`, `simple::bars::the_choice_of_the_fast_bars_counts_from_the_next_start`, `simple::reading::what_is_written_on_the_glass_can_be_read_above_any_page` | Red with `--style pixel` only: they are made for the Simple style, and this option wins over the one that they ask for |
| `handover::tests::the_keyboard_leaves_an_engine_that_waits` | This test often fails among the others, and never alone. It opens a window on the desktop: another window that takes the keyboard may be the reason |
| `sleeping::shortage::the_heaviest_tab_goes_first_and_a_text_stays` | This test failed once in a full series on 2026-12-27, then never again: 18 times out of 18 with the same version, alone and under load |
| Five tests of `browser`, on a busy computer | On 2026-12-28 they failed once, in one of the two full series, while the tests for Linux ran too, then passed 6 times out of 6: `keyboard::the_palette_takes_the_keys…`, `sleeping::a_hidden_tab_comes_back…`, `downloads::a_file_that_ends_before_its_size…`, `tag_menus::the_mouse_reaches_every_group…` and `erasure::a_killed_browser_is_cleaned…`. The last one stops Brume a second time while it erases: see "Two sudden stops in a row". The start after that ends the work |
| Tests with the fast bars | With `BRUME_OPTIONS="--native --style simple"`, 36 tests of `browser` out of 321 fail. 31 look for a part of the page of the interface, which these bars do not have: they say nothing about the bars, good or bad. One checks the setting that this option overrides. Two expect the words or the spaces of the page, one reads the error page before it is written, and `traces::visited_addresses_are_not_written` finds the address in what the test itself asked, once the disk was found clean. `sealed::closing::a_text_does_not_leave_with_the_window` also fails about one time in four with a development build, never with a released one (18 times out of 18, with 0.4.2 and 0.4.3): a new page is sometimes hidden for a moment as it opens and says so, with an empty text |
| `simple::bars::the_drawn_search_takes_the_keys_that_the_page_had` | This test failed once in 24 runs on 2026-12-28, just after the program was copied. The reason was not read |
| 4 tests of `tests/linux` on Ubuntu 22.04 | Three need a page in full screen, which is off on this system: two of `keyboard` and `native::the_whole_screen…`. `passwords::the_proxy…` counts requests that this older engine makes in another way. They also fail with 0.4.5 |
| `a_question_only_takes_the_keyboard_from_a_field_that_the_user_has_left`, in `tests/interface` | Red since 0.4.6, and `cargo test` alone skips it. It imitates only the first half of a press, and the letters are now kept from the second one (`keypress`). In a copy that imitates the whole press, everything in it passes. The test was left as it is |
| The button that stops a page, in `tests/linux/leaving.rs` | The test that presses it passed since 0.4.0 with a click beside the button: it does not prove that the button works. `withheld::a_page_that_stays…` does, now that it clicks on it |
| Full screen in the private trials of each system | `scripts/linux/seen.py` misses it now and then: three systems, then two, then none, out of 14 on 2026-12-28. On a very slow computer it clicks before the page is back, and the click goes to the new tab that is still there. Tried 104 times each at the same load: 8 misses with 0.4.6 and 6 with 0.4.5. In the ten that were followed, the page filled the screen a few seconds later or at the next click |
| `questions::an_address_typed_before_the_interface_listens_is_not_for_the_page` | The page still reads nothing. The last step expects the letters typed too early to be lost, and 0.4.6 keeps them: they come before the address |
| `sleeping::arrivals::a_page_that_nothing_would_give_again_is_never_closed` | This test failed once on a busy computer on 2026-12-27, then never again: 18 times out of 18 alone, and 3 times out of 3 in the same conditions |
| `names::a_page_does_not_read_an_address_typed_before_the_interface_is_there` | This test fails about once in 50 on a busy computer, in version 0.4.0 too: the Ctrl key that it imitates is lost, so the letters go to the page. With real keys, no letter went to the page in 652 words of version 0.4.0 |
| `uninstall::tests::nothing_changes_while_the_data_is_in_use`, on Linux | This test of the installer often fails among the others (17 times in 40), in 0.4.5 too, and never alone or one after the other: a program that another test starts holds the lock for a moment, and this test does not wait. The installer waits three seconds or more |
| Full screen on Ubuntu 22.04 | The engine of the system (WebKitGTK 2.50.4, with GTK 4.6) stops as soon as a page fills the screen; a window of 15 lines without Brume stops as well. Brume stopped with it until 0.4.5. Since 0.4.6 a page learns there that it cannot, and Brume stays open; F11 still works. The thirteen other systems of the private tests fill the screen. `a_page_fills_the_screen_after_a_click`, `a_page_does_not_fill_the_screen_under_what_is_typed` and the try of `ubuntu-22.04` stay red |
| Fast bars | Only in the simple style. The card where a group gets its name, the view of every tab, the bookmarks, the settings and the error pages are the page of the interface, opened when they are needed |
| Memory in the Pixel style | On a new tab, 231 MB instead of 212 in the Simple style (medians of 3 starts, December 27, 2026). The difference is in the process that draws. Readable letters, original icons or large cells give back 6 MB at most |

## Version 0.5

| Subject | What changes | State |
| --- | --- | --- |
| Sudden stop | The data of the sites is erased before the engine starts, and Brume offers to open the tabs again | done |
| Correction of the engine | Brume says when Windows corrected it, and starts it again without closing | done |
| Fake sites | Known ones are stopped with a list compared on this computer. Frames inside a page are not checked | done |
| A text that was started | A question comes before it is lost by closing Brume | done |
| Staying signed in | Brume asks when the user signs in | done |
| Mouse | The pages of a tab are listed on its two buttons, the side buttons work after a sleep, a link can be dropped on the tabs. The fast bars do not have the list nor the drop | done |
| Wrong words | A right click on a word underlined in red gives the words of the dictionary of Windows. Nothing leaves the computer. Not under Linux yet | done |
| Glass style | The Simple style, redrawn | done |
| Feeling at home | The bookmarks bar, the choice of the search engine, and a fuller import from the other browser | done |
| Extensions | Added from a file, `.crx` or `.zip`. Nothing is asked of the stores: their terms are for their own browsers. A trial on Linux. The fast bars do not have their button. Tampermonkey runs no script | done |
| Banners about cookies | Hidden, not answered | done |
| Easy reading | The words and the pictures of an article, with F8 | done |
| Refusal of tracking | The signal Global Privacy Control, under Windows | done |
| Capture | What is on the screen, a part of it or the whole page, to copy or to keep | done |

## Version 0.4.6

| Step | Content | Status |
| --- | --- | --- |
| Installer on Linux | The one of Windows: both styles in real pictures, and Brume comes out of the mist while it works | done, tried with X11 and Wayland |
| Linux with each version | `publier.ps1` refuses a version without its files for Linux: 0.4.3 to 0.4.5 came out for Windows alone, and Brume on Linux still announced them | done |
| Slow start | A page that waits for the blocker says why after five seconds, and still opens only with it. The wait of more than a minute seen in 0.4.2 did not come back in about 1,000 starts: its cause is unknown | done |
| Letters typed at the opening | They wait in the window until the interface has drawn something: 81 words out of 81 are whole at the moment that lost one in five, with imitated keys: the count with real keys (21 words out of 652) was not made again. On a new tab, no shortcut is needed. The same on Linux. With `Ctrl+K` there, 180 words out of 180 are whole, but 183 out of 183 were in 0.4.5 too: this count does not show the loss that the README warns about | done |
| Memory | Measured, nothing gained: see "Memory in the Pixel style" above. The fast bars are what saves memory | measured |
| Fast bars | In the simple style: the menu of a tab with its groups, the card of the tab under the mouse, the list of a folded group, the groups and the closed tabs in the search. The comparisons with the page are all green | done |
| Fast bars in the Pixel style | They are the former drawing of this style | to do, after 0.4.6 |
| Bar of a bubble | The shadow of the page hid its lower half, with the button that cuts the wire, since the two styles | done, on Linux |
| Button of the downloads | It is red again when a file did not arrive or waits for an answer. The colour of each style hid it | done |

## Later

| Step | Content | Status |
| --- | --- | --- |
| Two pages side by side | By dropping a tab on the edge of the page. Not in 0.5 | to do |
| Several windows | Not in 0.5 | to do |
| Synchronisation | Not in 0.5 | to do |
| Translation | Not in 0.5 | to do |
| Tor | Not in 0.5 | to do |
| AI assistant | Not in 0.5 | to do |
| Currencies in the search | Not in 0.5 | to do |
| A sandbox for files | A downloaded file runs locked up, without a window, a sound or the graphics card, and Brume looks at what it does: the files that it writes, what it starts, where it wants to connect. Today, Windows Sandbox opens it with a whole desktop | to do |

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
| Pictures of the README | They show Brume itself since 0.4.4 | done |
| Brume's own screens in Rust | The fast bars exist for the Simple style only | to do |

## Version 0.4.2

| Step | Content | Status |
| --- | --- | --- |
| Pixel style | One structure for both styles, new icons, menus, settings and page of all the tabs | done |
| Movements | The held tab follows the mouse, the pages and choices of the settings move, another theme opens in a circle | done |
| Logo in the taskbar | After an update, Windows still showed the former one | done on Windows |
| Letters typed at the opening | On Windows, 21 words out of 652 lost letters on an overloaded computer. None went to the page | done in 0.4.6 |
| Slow start after an update | Once in 15 trials, Brume took more than a minute to come back | never seen again: see version 0.4.6 |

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
