# Brume 0.2

This document adds to the [specification of version 0.1](spec.md), which stays valid except for its
design section (4) and its icons. The reasons behind the choices are in [decisions.md](decisions.md).

## 1. Goal

An open source browser for Windows, very private and very fast, ready to be published with a very
simple installer.

Order of the work: design, installer and speed, downloads and sandbox, import and vault, VirusTotal. Each
part is finished and merged before the next one is.

## 2. Import

An assistant brings the data of Chrome, Edge, Brave and Firefox.

- It only reads copies: the files of the other browsers are never opened for writing.
- **Bookmarks and history** come from the profile. Brume keeps no history of its own: the imported
  one is a closed list, only used for the suggestions of the address bar. No visit is added to it,
  and one button deletes it.
- **Passwords** come from the CSV file that the other browser exports. They go to the vault.
- **Cookies** come from Firefox only. The other browsers protect theirs: Brume does not work around
  this protection and offers to sign in again instead.
- A preview lists the sites with a box to tick. Known trackers are left out. Duplicates are merged.
- The chosen sites are kept when Brume is closed: they join the list of the kept sites.
- A summary says what was imported and what was not. The import can be undone.

## 3. Vault

- Passwords are encrypted on the disk. The key is protected by Windows for the current user.
- Windows Hello is asked before a password is shown. Without Windows Hello, nothing is shown, but the
  forms can still be filled.
- A form is filled only after a click, on the exact origin that the password was saved for, over HTTPS.
- Nothing of the vault is written in a log or in an error message.
- After an import, Brume offers to delete the CSV file.

## 4. Design

Squared paper and a stroke of mist, in pixel art: see the [charter](identite/CHARTE.en.md), which came later. Every screen changes;
the pages of the web do not.

- **One grid.** The pixel of the drawings, called a cell, is 2 CSS pixels wide: 2, 3 and 4 real
  pixels at 100, 150 and 200 %. At other scales it is rounded to a whole number of real pixels.
  Borders, corners, icons and strokes use whole cells, at whole cells.
- **Icons**: one family drawn for Brume, 12 by 12 cells, and 8 by 8 for the small ones.
- **Titles** use a free pixel font at a size that falls on the cells. All other text keeps a font
  made to be easy to read.
- **Colours**: a short palette, the same for the interface and the drawings, in light and dark.
- **The stroke** says what happens, frame by frame: resting, loading, searching, downloading, error,
  nothing detected, danger. "Nothing detected" never looks like a promise: no tick, no shield, no
  green.
- **Other strokes** are on the empty pages: a tray, a ribbon, a key. An error page has only one.
- **Motion**: changes of state still last 120 to 200 ms. The drawings loop at their own pace, about 2
  to 10 frames per second, and stop when they cannot be seen. Nothing moves when Windows reduces the
  animations: each drawing then shows its most readable frame.
- Hover, focus, waiting, error and empty states are drawn on every screen. Usable from 800x600.

## 5. Downloads

- `.exe`, `.msi`, `.bat`, `.cmd`, `.ps1` and `.scr` files are never started automatically, nor by a
  single click on the finished download.
- Their panel shows the name, size, origin, signature and SHA-256, with four actions: analyse, open in
  the sandbox, keep, delete.
- The "comes from the Internet" mark of Windows is kept.

## 6. VirusTotal

- Off by default. It needs the personal key of the user, encrypted by Windows and never logged.
- A file is looked up by its SHA-256. Sending the file itself is asked every time, saying that it will
  be shared with others.
- 4 requests per minute and 500 per day at most. An unknown file, no connection and a used up quota
  each have their own message. An analysis without any answer of an antivirus is not a result.
- No result is ever described as "safe".
- In Mullvad mode the requests go through the proxy, or do not leave.

## 7. Sandbox

- A file can be opened in Windows Sandbox, with a configuration written for this file.
- Network, graphics card, clipboard, microphone, camera and printers are off, and the protected client
  is on. Every option is written in the configuration: nothing relies on a default value.
- Only a copy of the file is shared, read-only. The copy is deleted afterwards.
- The user starts the program inside the sandbox. The network can be allowed for one session, after a
  warning.
- If Windows Sandbox is missing, Brume says so and starts nothing. It never turns it on by itself.

## 8. Installer and speed

- An open source installer in English and French, without administrator rights and with few clicks.
- The uninstaller removes everything it installed and asks what to do with the data.
- No telemetry.
- Start, memory and the opening of a tab are measured against Edge on the same machine. The README
  gives the real figures, good or bad.

## 9. Tests

- Import and vault are only tested with made-up profiles. The folder where profiles are looked for can
  be replaced, and the tests always replace it.
- A harmless program checks the sandbox from the inside: no network, the files of the user cannot be
  seen, the shared folder cannot be changed.
- VirusTotal is tested against a local server, with the known SHA-256 of the EICAR test file. The file
  itself is never written and no real malware is used.
- File names with quotes, `&`, Unicode controls and double extensions, and CSV files made to do harm,
  have their own tests.
- Everything that version 0.1 tested still passes.
