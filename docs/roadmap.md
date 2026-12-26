# Roadmap

Status values: done, in progress, blocked, to do.

## Version 0.4.1

| Step | Content | Status |
| --- | --- | --- |
| Letters typed at the opening | On Windows, 21 words out of 652 lost letters on an overloaded computer. None went to the page | to do |
| Two sudden stops in a row | The data of the session before stay in `engine.gone-…` when the start that erases them is stopped too | to do |
| Slow start after an update | Once in 15 trials, Brume took more than a minute to come back | to do |

## Version 0.4

| Step | Content | Status |
| --- | --- | --- |
| Simple style | Tabs in groups on the side, pinned sites, all the tabs at once, a colour to choose, settings by pages | done |
| Pixel style | The former one stays, in the same program, and changes at once in the settings | done |
| Installer | The choice of the style with real pictures, and a trial with example pages and without the network | done on Windows |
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
| 1 | Project base, CI file for Windows (not pushed), window showing a page, visual base (colours, font, icons, themes) | done |
| 2 | Address bar and navigation | done |
| 3 | Tabs, vertical and horizontal layouts | done |
| 4 | Command palette, shortcuts, bookmarks, new tab page, settings | done |
| 5 | Downloads, find in page, zoom, full screen, context menu, permissions | done |
| 6 | HTTPS-only mode, link cleaning, blocker | done |
| 7 | Data erasure and allowed sites | done |
| 8 | Mullvad mode and leak tests | done |
| 9 | Binary inspection, full review, steps for the Spotify and Apple Music tests | done, except the listening tests |
| 10 | README, LICENSE, CONTRIBUTING, SECURITY, screenshots and binaries | done |
