# Decisions

Newest last. Measurements were made on Windows 11 with the WebView2 runtime 159.0.4402.78.

## 1. The interface is HTML and CSS inside WebView2, not egui

The runtime is already loaded, so this adds no dependency. It gives sharp text at any scaling,
keyboard focus, screen reader support, system themes and reduced motion without extra work. The
interface is embedded in the binary, without a package manager. Since decision 63, `build.rs` puts its files together.

The interface fills the window and the page view sits above it, over the content area. When a menu
or the palette opens, the interface view moves above the page. Both views are children of windows
we own, and the transparent areas of the interface show the page.

New tab, settings, error and warning screens are drawn by the interface, never by a page view, so
no web page ever has special rights.

## 2. One normal profile, cleaned offline

DRM playback works in a normal profile and in InPrivate mode. InPrivate mode cannot keep the data of
allowed sites, so the browser uses a normal profile. It is cleaned after the engine has exited, and
again at the next start in case of a crash:

- without allowed sites, the whole folder is deleted;
- with allowed sites, a new folder receives only their cookies, local storage and IndexedDB
  databases, and the key that decrypts the cookies;
- anything unknown is deleted.

During a session, site data is on the disk. Deleting a file does not overwrite it, so this does not
protect against a forensic analysis of the disk.

## 3. Blocking uses an internal extension

`WebResourceRequested` misses WebSockets and the resources of nested frames, and it doubles the time
of large uploads. An internal extension using `declarativeNetRequest` blocked every request of the
same test page, workers and redirects included.

The filter lists are downloaded, converted to rules on the machine and loaded with the extension.
About 141,000 filters become 25,000 rules, loaded in 0.2 s. The `adblock` crate selects the page
elements to hide. This extension is part of the browser. Since 0.5, the user can add others under Windows: see 86.

## 4. Mullvad mode uses the SOCKS5 support of the engine

With `--proxy-server=socks5://...` every request went through the proxy, names were resolved by the
proxy, and nothing was sent once the proxy was cut. No local relay is needed. WebRTC needs
`--webrtc-ip-handling-policy=disable_non_proxied_udp`: without it the public address leaked, with it
no candidate was produced.

The proxy is a start option of the engine, so changing the mode restarts the engine and reloads the
tabs.

## 5. No HTTP client in our code

Filter lists are downloaded by the engine. They follow the proxy like everything else, and there is
no second network stack to protect.

## 6. PlayReady and location are off in Mullvad mode

With the proxy cut, the PlayReady module of Windows still connected to Microsoft. The location
service of Windows is outside the browser too. Neither can use the proxy, so both are turned off in
this mode. Widevine goes through the proxy and stays available.

## 7. SmartScreen is off

It sends addresses and downloads to Microsoft. The badware list of uBlock Origin and a list of fake sites, both compared on the
computer, replace a part of it. The README and [network.md](network.md) say so.

The fake sites are compared by Brume when a page is about to open, and not only by rules of the engine. A rule cannot tell the letters of
two short links that only differ by their case, its exceptions are for a whole site, and thousands of pages of `docs.google.com` are
named: one mistake would close it for everybody. The warning puts "Go back" first, and opening the page takes a second gesture, for
this page only and until Brume is closed. When the list comes after the page, what the user wrote there stays under the warning, and the page cannot go elsewhere by itself.

The engine starts some requests while it asks Brume: with six browsers at once, up to two addresses of the list out of a hundred were
asked, though nothing of them was shown. For the sites that are fake as a whole, about 129,000, one rule of the engine now stops the
request too. It comes after the first page of a start, so as not to delay it, and changes with each new list. Since 2027-01-01 the list
only names whole sites. A list can also name single pages of shared services: their request can still leave, to the service and not to
the thief, and
`phishing::a_fake_page_is_stopped_and_its_site_stays_open` can still fail for that when the computer is very busy.

## 8. Dialogs of the pages are drawn by Brume

`alert`, `confirm`, `prompt` and the question asked when leaving a page appear in the interface, with
the name of the site. From its second dialog, a page can be silenced. Closing a tab asks the page
first, and gives it one second to answer. Asking twice closes the tab at once, but a key that stays
down only asks once.

Closing the window does not ask the pages: it only warns when a download is running.

## 9. Links to other applications always ask

A `mailto:` link, or any address the engine does not show, opens another application only after the
user agrees. Without a click, a page may ask once. Addresses that read files or start Windows tools,
such as `file:` or `search-ms:`, are refused.

## 10. Permissions

An answer is valid until the browser is closed, unless the user asks to remember it. Both kinds are
listed in the panel of the site. Closing the question without answering refuses once. The third time,
the answer is no until the browser is closed: a page could ask again without end.

## 11. Nothing is restored after closing, but a sudden stop loses nothing

The browser forgets on exit, so it does not reopen the tabs of the last session. Closed tabs come back during a session
only, from memory. If the engine stops by itself, its tabs are loaded again.

A person who works all day must not lose thirty tabs with the battery. While Brume is open, `session.bin` holds the addresses
of the open tabs, encrypted by Windows for this account, and nothing else: no title, no text, no place in the page. It never
has the veiled pages, those opened under the veil of the window, or the bubble. A normal end erases it. The next start after a
sudden stop asks « Open your 12 tabs again? », and erases the list with the answer; without an answer, a second stop does not
lose it. The tabs come back asleep. A switch turns all this off.

Another switch, off at the start, opens the tabs again at each start: the same file then stays after a normal end, and the
setting says so. The groups come back too if they are kept. After a sudden stop Brume still asks, even then: the page that
stopped it may be one of them, and it would stop again each time.

When Windows corrects the engine while Brume is open, a card proposes to start the engine again, never by itself. Brume stays
open meanwhile, so the addresses stay in memory. The veiled pages and the bubble do not come back.

There is one window per data folder. A second start hands its address to the first one.

## 12. A page blocked by the lists can be opened

When a list blocks the page itself, a screen explains it and lets the user open the site until the
browser is closed.

## 13. Cookies stay when the Mullvad mode changes

Erasing them would log the user out without a warning. A site can then link both visits, which is
said in [network.md](network.md).

## 14. The reason of a failed page is sometimes unknown

The engine reports a refused connection as an unknown error, in the event, in its error page and in
its log. The message gives the likely reasons instead of claiming one.

## 15. The file size limit

500 lines at most per source file. There is no exception.

## 16. The C runtime is inside the program

`.cargo/config.toml` links it statically. Windows does not always have the one of Visual Studio, and
the program would then refuse to start with a message about a missing file.

## 17. The address bar names the page on screen

A page can ask for an address that never answers and stay on screen meanwhile. The address bar only
shows an address that is still being opened when the user asked for it, or when there is no page to
see, and never with a padlock. When the site of the page sends the user elsewhere, the address asked for
stays until the next page arrives: the other site may never answer.

## 18. The questions of a page only cover the page

A page that asks again and again must not keep the user from closing its tab or the window, so its
questions leave the tabs, the toolbar and the buttons of the window free. A page that loads itself
again keeps its count of questions.

## 19. No start without the settings

When `settings.json` cannot be read, because another program holds it or because its content is not
understood, Brume says why and does not start. With the default settings, it would connect without
the proxy of the Mullvad mode and forget the sites to keep. The file is not renamed either: the next
start would find nothing and use the default settings. Only a missing file gives them.

The bookmarks follow the same rule when they cannot be opened, as the next change would replace them
with an empty list. A list that is not understood is set aside as `bookmarks.bad`.

## 20. An engine that keeps stopping

After four crashes less than ten minutes apart, Brume stops as if its window had been closed: the
data is erased, then a message explains it. An engine that cannot work fails again as soon as the
tabs are loaded. Crashes further apart are not counted together, as the browser can stay open for
days.

## 21. Closing during the start

A step of the start that is under way ends before the browser leaves, even if its window is already
hidden. The engine would otherwise appear after the browser, with nobody to stop it, and two
erasures would work on the same folder.

## 22. Passwords asked by the sites themselves

When a site answers 401, Brume asks for the name and the password in its own interface. The question
shows the address given by the engine, and never the text that the site adds to its answer.

- Only the origin of the page may ask. A frame of another site could imitate the page to receive its
  password, so its request fails without a word. So does the one of a proxy, which gives its own
  address: Brume cannot send a password to a proxy.
- After a cancel, the tab asks nothing more until the user opens, reloads or follows something. A page
  that loads itself again would trap them.
- Brume hands the password to the engine and forgets it. The engine keeps it in memory, for the same
  site, until the browser is closed.

## 23. Full screen is always announced

A page that fills the screen could draw a false address bar. For four seconds, the interface goes
above the page with a notice: the site and the key that leaves, or F11 when the user asked for it.

- The interface is a view of its own, so the page can neither cover the notice nor remove it. Its
  window is disabled meanwhile, and Windows gives the mouse to the page below, even on the notice.
- The notice names the page on the screen, not an address that is still being opened.
- Escape always leaves. The engine lets a page keep this key for itself, and then only obeys a long
  press; Brume leaves at once anyway. A game that uses Escape loses the full screen with it.

## 24. The user decides for the files that the engine holds back

For the types of files that can harm the computer, the engine waits for an answer in a window that
Brume does not show, and does not report it: the download stays "running" for ever. It happens with
every `.exe` opened from a link, because the engine only trusts a site already visited on an earlier
day, and Brume forgets its history.

The engine accepts an answer in advance (`SaveFileSecurityCheckStarting`), but does not say which
files it is about to hold. `src/privacy/file_types.rs` lists the types that it held in a test of 409
known types. For these, the panel of the downloads asks whether to keep the file, which stays under a
temporary name until then. The engine applies its own rules to the others. If it still holds one of
them, the list says so in less than half a minute, and downloading the file again asks the question.
This needs the size announced by the server: without it, nothing tells such a file from a slow one.

Windows still marks the files that are kept as coming from the Internet. The engine also writes the
address of the file and of its page in this mark, where they would stay after the end of the session:
Brume removes them once the file is complete. This does not cover the pages saved from their menu, which
are not downloads for the engine: they can keep their address.

## 25. A closed tab keeps its view until the end of its downloads

The engine stops reporting a download when the view that asked for it is closed, and never saves it if
it has just started. The hidden view of a closed tab stays until then, on an empty page.

After a lost connection, the engine announces the resumed download as a new one, and the first stays
"running" for ever. The list keeps a single entry, which follows the last one.

## 26. A setting that restarts the engine waits for the downloads

The language, Mullvad mode and the address of the proxy are only read when the engine starts, and
restarting it loses the downloads in progress. Brume asks first. The setting keeps its value until the
answer: Mullvad mode is never shown as on while the pages do not go through the proxy. If the downloads
end before the answer, the setting is applied.

## 27. The page asked for by the user comes first

The engine drops what the scripts of a page open while the user goes elsewhere, but only until the
next page answers. A page that loads itself again every few milliseconds could then come back in its
place. From the moment an address is opened in the interface until its page arrives, Brume refuses the
navigations that the previous page starts by itself. A click in this page still counts. A navigation
that Brume stopped to open its encrypted version is dropped too when the user asked for something else
in the meantime.

Each encrypted version is a new navigation for the engine, whose limit of redirections does not apply.
Brume stops at the first address that comes back, and after twenty of them in ten seconds.

After a declined password, the engine opens the page again to show what the site says without it. This
could also replace the page asked for in the meantime: a question that arrives from a page being left
is neither shown nor answered, and Brume opens the address again if the engine gave it up.

## 28. A page does not take the keyboard from the interface

When the user is typing in the interface, a page that arrives, a question or a download leaves the
keyboard where it is. A question of the page waits until the suggestions are closed, then shows above
the page without taking the keyboard: the next key could otherwise answer it.

A quick typist does not wait for the field. When a shortcut leads to one, the page loses the keyboard before anything else that
waits, and the field gets it afterwards. On Windows, the engine gives the keyboard to a page in two steps, and what was asked
earlier could end after the shortcut: such a page is out of reach for one second, for the mouse too. The window of Brume listens
from its first moment, whoever draws the bars. The letters that arrive there before the field has the keyboard are put in it in
their order, on Linux too. On a new tab, they are for the address, even before anybody asked for it. Enter is not kept.

The interface can listen before it can hear: the engine of Windows throws away the keys of a page that has drawn nothing yet. Brume
gave it the keyboard as soon as it listened, and one word in five was lost at that moment. The window now keeps the keyboard until
the interface says that it has drawn something. The option of the engine that lets these keys through, `--allow-pre-commit-input`,
also proves the cause, but it would open the pages of the sites to clicks that the user means for the page before.

When a page has the keyboard, the engine asks Brume about the shortcut and waits for the answer: whatever has the keyboard then gets
the next key. The keyboard therefore leaves the page before Brume answers, and not in its turn with the other work. The main
thread cannot take it from a window of the engine, which waits for the main thread: another thread does it.

The interface tells when nobody types in it any more, and this news can cross a shortcut on its way. It would let a page that
arrives take the keyboard. Every request for a field has a number, and older news does not count.

A key can overtake the request for a field on its way to the interface, because an engine treats the keyboard first. Such a letter
finds no field: the interface keeps it for two seconds, and puts it in the field that was asked for. A shortcut, a click or
another window makes it forget.

## 29. The address shown is the one of the site

`https://bank.test@other.test/` belongs to `other.test`. The interface never shows what comes before
the `@`, which can imitate another site, and which can be a real password.

The engine would send this password again and again, even once the user typed another one. Brume takes
it out of the addresses that the user opens and gives it once, to this site only. In a link, the engine
uses it first: Brume opens the page again without it when the user answers the question. Doing it for
every navigation would lose the content of the forms and turn a redirection into an endless loop.

`name:password@site` typed without `http://` is an address, never a search: the password must not reach
the search engine. When such a text cannot be opened, because of its protocol or its port, it is refused
with a message. Two texts are still searched: `site:a.test bob@b.test`, since an address has no spaces,
and `npm:react@18`, where a number alone is a version.

The bookmarks are kept without the name and the password.

## 30. A file goes to the chosen folder or nowhere

When the chosen folder is missing, for example on a disk that was removed, Brume refuses the download
and says it. Saving to the Downloads folder of Windows would hide the file from the user.

## 31. The page on screen stays until another one arrives

A file, an empty answer or the Stop button brings nothing to show. The page that was there comes back,
even from behind a warning, with its address, its blocked requests and its questions. The engine says
nothing when it is asked for a part of the page on screen, or for the address that it is already
opening: Brume does not wait for it in the first case, and starts again in the second.

## 32. One grid for the whole interface

A cell is two CSS pixels at its normal size, which decision 71 lets the user change, so 2, 3 or 4 pixels of the screen at 100, 150 and 200 %. At other scales the
interface rounds the cell to whole pixels of the screen. Icons, frames, corners and spaces are whole
numbers of cells. The characters use cells twice as large, or the same cells when they are small. No
colour is mixed at the edges, so the drawings stay sharp at every scale.

## 33. The pixel font is for titles, and for the rest only if the user asks

Departure Mono is sharp only at multiples of 11 cells and hard to read in long texts. Everything else
uses Atkinson Hyperlegible Next, made for readers with low vision. The user can choose pixel letters everywhere in the Pixel
style: they are then only drawn at the sizes where they are sharp. Both fonts are under the OFL and are part of
Brume: nothing is downloaded.

## 34. Drawings made for Brume

The first versions had a mascot, a small mist that carried a lantern, and other characters. Decision 69 replaced them. The icons,
the strokes and the hills were drawn for Brume and share its licence. No logo or picture of another product was used.
The icons are text grids that become shapes; the strokes are animated PNG files. The engine plays
these files alone: no script runs while nothing changes. The stroke of the tabs stops after 15 seconds, and
all the drawings do after 15 seconds without a gesture: they start again with the mouse, a key or another tab.
Nothing is drawn while the window is minimized: the page then knows that it is hidden, as in the other
browsers.

## 35. The drawings never promise safety

When nothing was detected, the drawing is an open circle, and says nothing more. There is no tick, no shield and no green
next to it, because a file that nobody knows is not a safe file. A program that was kept has no tick in the
list of the downloads either.

## 36. The installer is a program of the project

The usual tools for making installers would add a large program that we did not write to what the user
must trust, and MSIX packages must be signed. This one is about 900 KB of Rust that uses the same crates
and follows the same checks as Brume. It downloads nothing.

Its window has the drawings, the fonts and the colours of Brume, but it is not a web page: the engine may
not be there yet, and an installer has to stay small. The drawings are turned into plain numbers at build
time, so that the installer reads no image file. The buttons, the boxes and the texts are controls of
Windows that Brume only paints: the keyboard and the screen readers use them as in any other program. The
window follows the light or dark choice of Windows, its high contrast colours and its scale, and shows still
drawings when the user has turned the animations off. A key that stays down never answers to the next
question.

An installation takes less than half a second, and nobody would see what it does. Each of its four steps
is therefore shown for 0.7 seconds, after the work has reached it and never before. A failure is told at
once.

The files are written after the program, without compression: 10 MB instead of about 4, but nothing to
decompress and no other library. A SHA-256 covers every byte before it, the program included. It is
checked before anything is written. It finds damage, not an attacker, who would also change the hash:
only the SHA-256 published with the version, or a signature, can do that.

An installer that was cut has lost its files, and then looks like the uninstaller. The program only
uninstalls when it is started from the folder of Brume. Anywhere else it says that it is damaged.

## 37. Installed for one user, far from the data

The program goes in `%LOCALAPPDATA%\Programs\Brume`, where no administrator rights are needed. The data
stays in `%LOCALAPPDATA%\Brume`: removing one never touches the other. Brume does not make itself the
default browser.

The shortcuts do not start Brume in its own folder. The applications that it opens would inherit this
folder, and Windows would refuse to delete it while one of them is running.

## 38. An installation succeeds or changes nothing

The new files are written to a folder next to the old ones, then each one takes the place of the old
one, which is set aside. The shortcuts and the registry come last. When a step fails, everything already
done is undone in the reverse order, and the previous version works as before. Only a power cut during
the exchange, which takes a few milliseconds, can leave a mix: installing again repairs it.

Windows lets a running program be renamed, so an update could seem to work while the old version is
open. The installer opens `brume.exe` for writing first, which fails while it runs, and keeps it open so
that it cannot start meanwhile. Brume is never stopped by force: the user is asked to close it.

## 39. The uninstaller is deleted by a copy, and the copy by Windows

Windows does not delete a running program, and only an administrator can ask for it at the next start of
the computer. So a copy in the temporary folder deletes the uninstaller and its folder. The copy is
opened with a flag that deletes it when it is closed for the last time. The flag alone does not work: a
program that ends is still in use when its files are closed. The copy gives the open file to `sort`, a
small program of Windows, which ends just after it. No script and no command line is involved.

This relies on `sort` taking longer to start than the copy to stop: 10 ms against 2 on the computer used
for the tests, when it was idle. Nothing was left after 600 uninstallations, half of them with twice as
many busy programs as processors.

Two things can remain. If `sort` ever ends too early, one file of 600 KB named
`brume-uninstall-<number>.exe` stays in the temporary folder. The copy also waits for the last dialog to
be closed: if Windows stops before that, this file stays, and so do `uninstall.exe`,
`installed-files.txt` and their folder, while Brume is no longer in the installed applications. All of
them can be deleted by hand, and installing Brume again replaces the last three.

## 40. The data is renamed before it is deleted

Windows refuses to rename a folder when one of its files is open. So either Brume and the engine have
let go of the data and all of it is deleted, or nothing is. The new name, `Brume-deleted-<number>`, only
exists during the deletion. If a file cannot be deleted, the last dialog names this folder.

A link inside the data is deleted, never what it leads to. When the folder is itself a link, because the
user moved the data elsewhere, only the link is deleted and the dialog says where the data still is. The
quiet mode never deletes the data.

## 41. A file that can harm waits under another name

Programs, scripts, installers, shortcuts and disk images are received as `<number>.brume` in a folder of
Brume, never in the downloads. This name opens nothing, for the user, for another program that watches
the downloads, or for the preview of a folder. The file only takes its name in the downloads once the user
chooses "Keep", with the "comes from the Internet" mark of Windows, added if the engine did not write it.
Brume never opens such a file itself, even after that: the user does it from the folder, where Windows
gives its own warning.

- The list of the types starts with what the engine holds back, and goes on with what it lets through
  although Windows mounts, installs or runs it: `.iso`, `.vhdx`, `.appinstaller`, the documents that can hold
  macros, those of the old Office (`.doc`, `.xls`) included, and the files that install something
  (`.winget`, `.mlc`, `.msstyles`). `.rtf` is not in the list: it holds no macro.
  Files taken out of a disk image do not always carry the mark of Windows.
- The kind of a file comes from its last extension, once the spaces and the dots that Windows ignores
  are removed. The name on screen has no hidden or reversed character and no long space.
- The panel tells what can be read without opening the file: size, origin, signature and SHA-256.
  It never says that a file is safe. A signature says who signed, not what the program does.
- A file that waits is never written again: the same address asked twice gives two files. "Keep" also
  computes the fingerprint again, and a file that another program changed is described again first. "Keep"
  is refused while a file is being described.
- The signature is checked without network. A certificate that was revoked is not noticed.
- A file without an answer is deleted when Brume closes, like the list of the downloads.

## 42. The sandbox of Windows, not ours

Opening a file with less rights needs a barrier made by people who do only that. Windows Sandbox is a
disposable virtual machine, already part of the Pro edition. Brume writes its configuration for each
session, with every option written, even those that are the default: network, graphics card, clipboard,
microphone, camera and printers off, protected client on.

- The sandbox sees one folder, read-only, that holds a copy of the file and nothing else. The
  configuration is next to this folder, not in it. The copy is deleted when the sandbox closes.
- Nothing starts by itself: the user opens the file inside. There is no logon command.
- The network can be turned on for one session, after a warning. It stays off in Mullvad mode, because
  the sandbox would not use the proxy.
- Without Windows Sandbox, Brume says so and opens nothing. It never falls back on another way.

The names of the processes of the sandbox are not documented. If none of the known names is seen, Brume
keeps the copy until its next start rather than deleting a file in use.

## 43. The other browsers are only read, and their secrets left alone

The files are copied, and the copies are read. The copy is made again if the browser wrote meanwhile, and
deleted at the end. Bookmarks, history and names of the profiles are the only files opened in Chrome,
Edge and Brave: the files of their passwords and cookies are never opened, not even to look. These
browsers protect them on purpose, with a key that only they can use, and working around it is what
malware does. The passwords come from the file that these browsers export themselves, and the user signs
in again to the sites.

The cookies of Firefox are not encrypted. Those of its containers, and those that a site only had inside
of another one, are left out: they would mean something else here.

The tests give another place than the folders of the user with `--browsers-dir`, always. No test reads a
real profile.

## 44. An import adds, never replaces, and can be undone

What Brume already has always wins: a bookmark, a cookie, a password. So undoing an import only has to
remove what it added, and a list of it is written before anything else. This list has the names of the
cookies and the numbers of the passwords, never their values. A bookmark that was changed since stays.
The last ten imports can be undone.

The imported history is a closed list: Brume never adds a visit to it, and it only feeds the suggestions.
Addresses lose their fragment, their user name and their password. Sites that the filter lists block
everywhere are trackers: they are apart and not ticked.

A file of Firefox can be written by anyone. A cookie is only taken if the engine will keep it exactly as
it is written: a host with a strange character could show one site in the preview and reach another one,
and then neither the check of what is already there nor the undoing would find it. The cookies for a
whole suffix, like `.co.uk`, are left out too: every site below it would receive them.

## 45. The vault relies on Windows

Each time the vault is written, a new AES-256-GCM key encrypts it, and Windows protects this key for the
current account (DPAPI). The same goes for the imported history and the list of the imports. We did not
add a master password: people reuse them, and a program that runs under the same account could wait for it
to be typed. So the vault protects a stolen disk or a copied file, not a computer that is already
infected. The documents say so.

Windows Hello is a check that somebody is there before a password is shown. It does not hold the key: a
program running under the same account does not need it. Without Windows Hello, nothing is shown.

A vault that cannot be decrypted is set aside under another name, never replaced by an empty one.

## 46. A form is filled by a click, for the exact origin

The interface shows a key when a password was saved for the scheme, the host and the port of the page.
Nothing is filled before a click in the interface, which a page can neither make nor cover. The engine
tells the origin of the page at that moment, and the script checks it again. It runs in a world of its
own, which disappears with the page: a page that replaces the first one receives nothing. A subdomain,
another port, a frame and a page without encryption get nothing either, and neither does a form that
sends what it holds without encryption, through its own address or the one of a button. The fields that
nobody sees stay empty: hidden, cut, covered, nearly transparent or out of the page. The form is not
sent. This check has a limit: a site that wants to hide one of its own fields still can, for example with
colours that are all the same, or under an element that lets the clicks through. It can also read what is
typed in it.

So a site that signs in through a frame, or from another name than the one of the saved password, has to
be filled by hand.

## 47. The requests to VirusTotal leave like those of the pages

They are sent by the hidden page of our extension, which already downloads the filter lists. So the proxy
of the Mullvad mode, the check of the certificates and the policies of the engine apply without a second
network library. The HTTP library of Windows does not know the kind of proxy that Mullvad uses.

The key is only read from its encrypted file when a request leaves. The page forgets it at once, and
redirections are refused: another site would receive it. The interface only knows that there is a key.

The address of VirusTotal cannot be changed by an option, not even for the tests, since the key would go
there. The tests use the Mullvad mode and a proxy of their own, which leads this name to a local server.

## 48. What an analysis says, and what it does not

Brume only asks when the user clicks. It counts the requests itself, and the count is written before the
request leaves: 4 per minute and 500 per day, the limits of a free account. A clock that is set back does
not give new ones. Brume does not try again by itself, except when its own hidden page had to start again.

The words "safe" and "clean" are never used. Without detection, Brume says how many antiviruses found
nothing, and that a recent file can escape them. When none of them answered, it says that the analysis is
not finished: showing "no detection" there would be a false good news.

A file can only be sent after VirusTotal said that it does not know it, and after a question that says that
it will be shared. The bytes that leave are those whose fingerprint was shown. Files over 32 MB need
another way of sending: they are only searched.

## 49. No proxy is looked for through the name "wpad"

Windows can ask the programs to detect a proxy by themselves. The engine then looks for a machine named
"wpad" before the first page. Any machine of the network can answer to this name and receive the traffic,
and on the PC of the measure the first page waited more than half a second for an answer that never came.

So this name is never resolved. The rest is left as it is: the proxy or the address of a script written in
the settings of Windows, and the question to the DHCP server. A network that only announces its proxy
through the name "wpad" needs its address to be written in the settings of Windows.

## 50. The engine and the system are chosen when Brume is built

`src/engine` and `src/platform` hold what is the same everywhere: the events, the keys, the options, the
questions of the pages. What belongs to one engine or to one system is in a folder of its own, `webview2`
and `windows`, that the compiler picks with `#[cfg]`. Another engine gives the same modules with the same
functions, and the compiler refuses to build it if one is missing.

There is no trait: Brume never has two engines at once, so nothing has to choose between them while it
runs. The errors are those of the system, of which the rest of the browser only reads the message. The
address of the interface comes from the engine, since not all of them can answer for an `https` address.

## 51. Hidden tabs sleep in three steps, and keep the work of the user

A tab that is not shown first asks the engine to keep less memory, then its view is closed after 1 minute, or 2
for the last tab that was left, since the user often comes back to it. A page that cannot be closed keeps running,
because it may still be working for the user, and its scripts stop after 5 minutes. The economical mode does both
after 1 minute, for all the tabs. The user can also turn the sleep off, or name sites that never sleep.

The time starts again when a page is found in use. No page is closed before a full minute out of sight: closing
one that the user comes back to at once would cost more than it gives.

Closing the view is the only step that gives most of the memory back, and the only one that could lose
something. So Brume keeps the address, the place in the page, the pages before and after, and what the site
stores for this tab only (`sessionStorage`), all of it in memory. The sound that was cut and the zoom come back
too. A page that was only read and scrolled is closed. In doubt, a page is stopped but never closed:

- after one press or one key, even if nothing seems to change: what changed can be in the scripts only. This
  includes the banners about cookies, and the links that a page keeps for itself. Moving the page with the
  wheel, the scroll bar or the keyboard does not count, nor does a link opened in another tab;
- a page where the user wrote something, even in a search, unless they erased it themselves, or pasted or
  dropped something: an editor can keep in its scripts a text that nothing shows any more;
- a page that shows a field for a password or a code, even an empty one;
- every page of a site where the user wrote something in this tab, except in a search: the code of a login is
  often in another tab. It counts again if the tab leaves the site and comes back, as a payment does. The page
  that comes just after a text or a password counts too, even on another site: it can be the one of a bank;
- the answer to a form, even behind a redirection, a page that its own site redirected from an address that says
  something else, and an address with a token or a code: a site can accept them only once;
- a film or a sound stopped in the middle, unless it is a film without sound;
- a page that became longer after the user went down, when they are below its first height, and a page that
  moved inside a large block or a frame: the same place could not be found again;
- a page that opened a permanent connection with its site (WebSocket, EventSource), or that changed its title
  while it was hidden;
- a page opened behind another one that the user has not looked at yet;
- a page that still talks to the one that opened it, a page that stores more than one megabyte for its tab, a
  PDF, and a page with a frame that the extension cannot read.

The browser itself remembers what the scripts of the extension forget with each page. Each look at a page has a
number: an answer that comes after the user came back, or after another page arrived, is ignored. After a key or a
turn of the wheel, the extension leaves the page a moment to use it. Until it knows, the page counts as in use: stopped
in between, it would never say that it kept the key.

A page that the mouse opened again, and that the user did not choose, keeps the place where the user left it. The
scripts of a page are stopped while its picture is taken: the engine tells the page that it is shown, and it
could mark a message as read or start a film.

What can still be lost with a closed page: what its scripts changed by themselves, or because of the mouse that
passed over them; a link that works once, when nothing in its address nor a redirection shows it; the texts of
a page that was left before, when the user goes back to it; a connection of a worker shared by several pages;
and the `sessionStorage` of another site visited before in the same tab or shown in a frame. A page that is
stopped is not lost, but what it was sending may be cut by its site. A timer that ends during the few hundredths of a
second when the picture is taken may be lost, and leave the page still: this is supposed, not tried. The view of a
hidden tab is closed without the filter that a tab closed by hand keeps while its page speaks: a text typed then erased
could leave at that moment. One trial, with a beacon sent as the page leaves, did not show it.

A setting that starts the engine again (the language, the Mullvad mode, its proxy) opens every page again from its
address: what the user wrote there and did not send is lost, without a question. This is older than the sleep.

Nothing at all is done to a page that plays, shows a call or shares the screen, downloads, asks something, waits
for an answer of its site, received a file or holds what the user typed. The extension of the blocker looks at the page before each step, in all its frames: it runs apart from
the scripts of the page, which can neither see it nor answer in its place. Without an answer, the page stays
awake. The words of a search let it stop. Mail and messages, and the sites that may send
notifications, only do the first step: they would miss what arrives.

A tab opened behind the page on screen loads at once, as in the other browsers, and so does a link to a file. Until
its title arrives, its name is the text of the link, or the title in the imported history, or the address. As long
as the user has not looked at it, it can be stopped like a page that cannot be closed, but it is never closed: its
address may only have worked once, and nobody has read the page yet. A film does not start in it on Windows; this was
not tried on Linux.

In the economical mode, this tab has no view at all until the user chooses it, and asks nothing to any site: even a
question about its title could use up an address that only works once. Its icon is the one of another tab of the same
site, or of its bookmark, until the page arrives. A link to a file waits too, but a download that is asked again
starts at once, since the user waits for the file. All modes waited at first: the user preferred to find the page
ready, and keeps the wait for the mode that is about memory.

The engine does not say whether a new window comes from a link, a form or a script, and a form must keep what it
sends, as a window of a script must keep the page that opened it. So the extension listens after the scripts of the
page, and only takes a real press with Ctrl or the middle button on a link to the web that they left alone. Links
in a frame, links that save a file, and all the rest are opened at once by the engine. On Linux, the engine follows
these presses in the same tab: the ones that the script leaves are opened in a tab too, in front with Shift. A link
that saves a file saves it. What the others ask for is not known, so the new page never holds the one it comes from,
nor sees its address. There, a bubble speaks to the same blocker as the other tabs, so a link that it asks to open
in a tab is refused, and Brume says so.

The site then receives the visit without the page that it comes from (`Referer`). When the link was in a page of
another site, the visit starts from an empty page that belongs to no site: the engine keeps the cookies that the
site reserves for its own links (`SameSite=Strict`), as with an ordinary click. So do the lines of the menu of Brume,
for a link or an image. What counts is the site of the frame that holds the link. On Linux, the engine does not name
it: a script of Brume tells it at each press. When it is not known, the visit counts as the one of another site. On
Windows, the menu gives the address of the frame: written from its documentation, not tried yet.
A page that is opened again after its view was closed still receives them, like an address that the user types.

## 52. The veil: a window that the user sees and that shared screens do not

F9 takes the window out of the shared screens, the recordings and the screenshots: Windows leaves it out of
what it gives to the other programs, and they see what is behind. The user can also choose sites that are
always veiled. The veil is there before the page arrives, and goes half a second after another one has taken
its place. The names of these pages leave the title of the window, which the taskbar shows, and the list of
the tabs when another page is in front.

The list of a `<select>` is a window of the engine, and Windows only lets a program hide its own. Under the
veil, Brume therefore gives these lists the style `appearance: base-select`, which makes the engine draw them
in the page. They look a little different until the veil goes.

This is not a protection against a program that attacks the user, nor against a photograph of the screen. The
other windows of the engine, such as the calendar of a date, the choice of a colour or the suggestions of a
field, can still be seen for as long as they are open.

## 53. What is typed stays in the page until it is sent

Many sites give an address or a password to other companies while it is being typed, before any button is
used. Researchers saw it on thousands of sites in 2022 ("Leaky Forms", USENIX Security). Brume holds such a
request back and says who was about to receive it.

- A script of the internal extension hears the fields before the page does. As soon as a page has a field for
  an address, a password, a phone or a card number, or the pointer reaches another field, the engine shows
  Brume each request of this tab. The other pages lose no time. Waiting for the user to enter the field was
  too late on a slow computer: a text pasted at once left 26 ms before the engine held anything.
- A request to another site then waits until the frames have said what their fields hold at this moment. It
  is not enough that they announce it: a page can send a letter in the very event that types it. One
  question serves all the requests that wait. Without an answer, they wait, and are refused after ten
  seconds: what the frame had said before can be older than the text.
- Another thread reads the messages: a page that sends huge ones, encoded several times, only slows itself.
- This costs about 5 ms for a request to another site that leaves alone, and 0.2 ms for each one when a
  hundred leave together, only in a page where a field was entered. Measured on December 24, 2026, with a
  test build.
- The text is looked for as it is, in a percent-encoded address, in base64, compressed (gzip, zlib,
  deflate), and as an MD5, SHA-1, SHA-256 or SHA-512 hash, which is how advertisers compare people. Several
  of these can be combined.
- The engine does not show what a shared worker sends, unless it is asked before the page opens. A watch that
  is always on was tried: limited to the workers, it hides the requests of the frames of other sites, which
  are far more common; complete, it doubles the time of a hundred requests on every page (95 to 188 ms).
- Only addresses, passwords, phone numbers and card numbers are looked for, from 6 characters. A search or a
  name leaves as usual: many sites give their search to another company, and would stop working.
- Each letter makes another text, and any of them can leave. An address or a number is like no other text:
  it counts until the user sends it. The start of a password or of an address can be a word that the page
  uses elsewhere, such as "google": it only counts for one second once the field holds something else.
- A click on a button or the Enter key means that the user sends the form. From then on the page does what it
  wants with the text. Any button counts, even one that only shows the password or closes a message, unless
  it belongs to another form.
- A field can always speak to its own site, even in a frame: this is how a bank is paid in a shop.
- A page speaks as it closes, and the engine does not show the requests of a view that is being closed. When
  something is typed, the view of a closed tab stays hidden on an empty page for ten seconds, and the last
  requests are judged like the others. When the window closes, the engine stops once each page is gone and has
  been silent for 0.3 seconds, because closing a view lets go the requests that it still holds. After three
  seconds, its process is ended instead: nothing leaves, but what a site has just written may be lost. A
  setting that starts the engine again (the language, the Mullvad mode, its proxy) waits in the same way.
- The texts stay in memory, are never written, and never reach the interface. The notice keeps the same site
  until the user answers. It names the most serious kind of text, and only this kind is let through, to this site
  only, for one tab: a password never leaves behind an address. The switch of the blocker for a site also turns
  this off. The switch of the blocker for every site does not: this one has its own (decision 75).

What it does not see: a message that the engine does not show to Brume, a text that the page hides well enough, for example
by encrypting it, the first five characters, and what is typed in the very instant when a page opens a window or when its tab
closes. A `textarea`, an editable area and a search field are left alone on purpose. So is a site that receives the text itself,
then gives it to another one: nothing in the browser can see it.

A page whose "button" is an ordinary area that hears clicks does not count as sending. If it logs in through
another site, the user has to let this site through.

## 54. The graphics process is started again when it keeps too much

One process of the engine draws every page. It grows with them and gives almost nothing back: with ten real
sites it holds about 350 MB, and a new one that draws the same screen holds 170 to 210 MB. Closing the pages,
asking the engine for its memory and emptying its caches gave back less than 10 MB. The options of the engine
that were tried changed the total by less than 2%: Skia Graphite, spare processes, memory of the tiles, cache of
the shaders, smoothing and number of threads. The JavaScript option for a smaller size gave 3%, no more than the
difference between two rounds, and was not kept.

So Brume ends this process, and the engine starts another one within a fifth of a second. This happens above
220 MB, twenty seconds after the last page arrived, and when the user has not touched the page for five seconds, nor the
interface for seven:
at most every minute once half of the pages have left, and otherwise at most every ten minutes, when no page is
about to leave. With as many pages as after the last time, the process must also hold a third more. It never
happens when the user turned the memory saver off. The end is a normal one: after several failures, the engine
would draw without the graphics card. Eight ends in a row left the acceleration, the decoding of films and WebGL
turned on.

What this breaks, and what is done about it:

- The window went dark for 170 ms. A still picture of the window covers it for 700 ms.
- A film decoded by the graphics card stopped with an error. Nothing is renewed while a page has a film with
  sound that plays, a film that the page makes piece by piece, such as those of YouTube, a call or a canvas.
  A film without sound that comes from a file goes on from the same place at the same speed. The page
  sees it load again, but no error.
- Nothing is renewed under the veil, because the picture would show what the veil hides. When the veil is
  drawn over a picture, the picture goes at once.

The canvas that a page keeps out of its document cannot be seen, and is lost.

## 55. The bubble: a page that stops talking when the user starts

A calculator of taxes, a converter of files, a formatter of code: these pages need the network to arrive, and
nothing after that. Yet everything that is typed there can leave. In a bubble (Ctrl Shift B), the page loads as
usual, then its wire is cut just before the first key, paste, drop or file reaches it. The page goes on working
with what it already has.

The tab has its own session in memory and goes through a relay inside Brume (`src/network/relay.rs`). Cutting
closes the relay and every connection that it carries. It happens on the thread that receives the key, before
the engine does: there is no moment when a page knows what was typed and can still send it. Asking the page to
stop, or blocking addresses, would leave ways out. A connection that was being opened at that moment may still
end its first exchange with the site: it carries nothing of the page.

Some things reach a page without any key. The wire is also cut before the text of a question asked by the page
(`prompt`) is given to it, and before it receives anything that it needs a permission for, like the clipboard,
even when the permission was given long ago. A search in the page
cuts it too, as the page sees what is selected. A site that asks for a name and a password gets no answer. When the
engine starts again, to turn the Mullvad mode on or off, a bubble gets a new way out and its page starts again
from its address. That address is the one from before the cut: the page could have written the text in the next
ones. A bubble whose wire is cut does not go to sleep, as it could not come back. A file that a
bubble did not receive cannot be asked again: the tab that asks is an ordinary one, and the page chose the address. `tests/linux` checks four of
these cases with the real program.

Measured on a page made to leak, which tries 28 ways after each key (requests, beacons, sockets, workers,
frames, images, styles, links, forms, names): in a normal tab, 41 requests and 2 names left the computer. In
the bubble, none.

What it does not do: hide from the site that the page was opened, stop a page from keeping what was typed until
the user leaves the bubble with it (a copied text, a saved file), or protect from an extension of the desktop
that reads the keyboard. Clicks do not cut the wire: a page knows which box was ticked. The relay does not know the proxy of the system: when
there is one, no bubble is made. Brume asks once, for one address: a system that chooses the proxy for each site
can mislead it.
The texts of an input method (Chinese, Japanese, a keyboard on the screen) should cut the wire like a key does, but
this was not tested. A page that needs its server to answer does not work in a bubble. It only exists on
Linux: on Windows, one engine serves all the tabs, and cutting one of them is a different work.

## 56. What Linux cannot protect is off

Windows encrypts the vault and the keys for one user, asks for a face or a finger, and hides a window from the
shared screens. Linux has no equivalent that is present everywhere. These functions are off there, and the
interface says so where the user looks for them. Nothing is written in clear instead, and no button pretends.
The history and the list of an import are the exception: they live in memory until Brume closes, which their
texts say.

## 57. A closed page leaves its picture

Since hidden tabs are closed after a minute or two, coming back to one is a daily gesture. Before the view goes,
the engine draws the page once more: 32 ms on the test page, for a file of a few dozen kilobytes. It only draws a page that it
believes to be shown, so the view is declared shown without its window. This picture is on the screen at the press
on the tab, and gives its place to the page once that is drawn where the user was, a second and a half after its
arrival at the latest, or as soon as the user presses it or turns the wheel.

The page is opened again when the mouse rests on its tab, before the press: the site is then asked for the page
even if the press never comes. This only concerns a page that had already loaded: a tab that waits in the economical
mode waits for its press.

While the computer is offline, no page is closed. If the site cannot be reached when the user returns, the picture
stays under a line that says that it does not answer. The place and the storage of the tab are kept for the next try,
but the rest of the page cannot be read until then: this is the price of a closed page when the network leaves after it.

The picture stays in the memory of Brume and is served to the interface alone, never written on the disk. It is
drawn in the window, so the veil hides it like the page.

## 58. Turbo mode is chosen for one site

It blocks the scripts that come from other sites, and pauses the films that start by themselves until the user
presses the page. Many pages need such scripts to work, to pay or to prove that the visitor is human: so it is
off everywhere until the user turns it on for a site, in its panel, where a line tells what to do if the page
misbehaves. The exceptions of the blocker win over it. The scripts that a site serves itself are not touched.

## 59. Servo stays out until it has a sandbox

Servo was tried as a second engine, in a program of its own, on the branch `servo`. It showed real pages in a tab, but
nothing encloses it: a page that takes hold of it would have the rights of the account of the user. The question asked
before it opened did not change that. It is not in Brume, nor in what is given to users, before a test shows that the
enclosed program can neither read the files of the user, nor write among them, nor start a program. To bring it back,
the commits `f944d90` and `ab7043e` are reverted first: merging the branch alone would not bring its code.

## 60. The view of a page is made before the page may be opened

Creating a view takes the engine about a tenth of a second. The first page used to wait for the blocker, then for its view.
Its view is now made while the blocker starts, and only its address waits: no request leaves before the rules are
active. A test compares the time of the first request with the one of the blocker, with 40,000 rules.

The same view is made at the first letter typed in a new tab. A view that was always ready was tried on December 24:
47 ms instead of 134, but 55 MB more all the time, and an engine that kept crashing left files behind. So this one belongs to
its tab, it is closed after ten seconds without a letter, and none is made in the minute that follows a crash.

An engine that is asked for a view as it dies can start again, with nobody to wait for its end. So each view that was
asked for is counted, and the data is only erased once the engine has answered about all of them, or after the delay that
stops it by force.

## 61. What the filter lists became is kept

At each start, Brume read eight lists again and wrote the same rules. It now keeps the rules and the filters of the
elements, with a record: the SHA-256 of the lists, of the rules and of the filters, and the size and date of the
program. Anything that does not match is made again as before, so a damaged file still cannot leave the user
without protection. A test damages each file, by one byte, by half, then entirely.

The lists are only read as text when something changed, and a file of the blocker is only written when its bytes are not the ones
wanted: an antivirus looks again at each file that is written.

## 62. The engine waits until the last session is erased

After a sudden stop, the old folder of the engine was moved, then deleted while the engine started in a new one. A second stop
in these seconds left two sessions on the disk. The engine now waits: the folder still changes its name first, so that a stop
in the middle is found again by the next start, but nothing opens before it is gone. After a normal end there is nothing to
delete, and nothing to wait for. If it cannot be deleted, Brume says so and stops, as before.

## 63. The interface is one document

The interface asked the browser for sixty files before it could show itself, one level of imports after the other, and
each of them went through the thread of the window. `build/interface.rs` now puts the scripts and the style sheets in the
page when Brume is built, with nothing from outside. The sources stay in separate files, and each script keeps its own
names: two of them can both have a `row`. What this could change in silence stops the build: a value that is
exported and can change, a name that does not exist, or a value used before it is there.

The content security policy became stricter: it no longer accepts any script of the interface, but only the one whose
SHA-256 was computed by the build, and the same for the style sheet. The drawings and the fonts stay apart: with them in the
page, the policy would have to accept `data:` addresses.

Over 15 starts of each on a Windows machine without a graphics card, the interface is ready 43 ms after its first request (39
to 51) instead of 190 (177 to 859). The start as a whole is not proved shorter: 4171 ms instead of 4353, better 11 times out of
15. Almost all of it is spent in the engine, before its first request.

## 64. The caret stops blinking after ten seconds on Linux

A new tab holds a field that waits for a word, and WebKit draws the window again at each blink: 13 % of a processor
for a window that nobody touches, without a graphics card. GTK stops its own carets after the delay of the system, ten seconds
by default. Brume now does the same for every field, in the interface and in the pages. The next key, or the next press,
makes it blink again.

Measured three times each, on a quiet machine, with the new tab in front: 13.1, 12.9 and 13.1 % of a processor before, 0.1, 0.1
and 0.2 % after.

## 65. The bars can be drawn by Brume, behind an option

The interface is a page: it takes a process of the engine, and nothing is drawn before the engine is ready. With `--native`,
Brume draws the tabs, the toolbar, the page of a new tab, the list of addresses, the menus and the notices itself, on the
processor, without a graphics library. The letters come from the same font, and only what changed is drawn again. The place
where the user writes belongs to the system, for the input methods, the clipboard and the screen readers. When a page
asks for a text or a password, and in the form of a bookmark, this field is seen through a hole in the panel. On Windows it is
then a small window above the page, owned by the one of Brume: the graphics card draws the page over all that the window of
Brume holds. A password that was not sent is forgotten as soon as
something hides the question; the name stays.

What is not drawn yet, such as the settings and the error pages, is still the page of the interface, opened when it is needed
and closed after. The option stays off until it does everything that the page does.

The bars have both styles, but the Pixel one is the former one: the option is only offered, and only counts, in the simple style.
There they take the font of the system, read from its files, and a test compares their colours and lengths with the sheets of
`ui/css`. The card where a group gets its name and its colour, the view of every tab and the bookmarks are still the page.
The menu of a tab, the card of the tab under the mouse and the list of a folded group are drawn since 0.4.6. These two leave
the keyboard to the page. The first one lets the mouse through, and the tests of Windows only imitate a mouse, which the system
sees elsewhere at once: `tests/linux/native_menu.rs` tries them with a real one.

The option is also in the settings, as a trial, "Fast bars": it counts from the next start, and `--native` or `--web` wins over
it.

Five starts of each, by turns, on a Windows machine without a graphics card. The bars: 110 to 147 ms after the start instead of
1311 to 2728; one of the five is left out, 30 ms, because the measure had seen the window of the start before. The page: 980 to
1786 ms instead of 1259 to 2336, later once out of five. Private memory: 118 to 119 MB instead of 159 to 169. The processor of a
window that nobody touches is not better: 0.10 to 0.83 % instead of 0.21 to 0.62.

Version 0.4.0, five starts of each on a computer with a graphics card, the median. Bars: 71 ms instead of 789 in the simple
style, 70 instead of 697 in the other one. Page: 750 ms instead of 884, and 746 instead of 865. Private memory with one page:
98 MB instead of 137, and 96 instead of 136. With the page for its bars, version 0.3.0 took 666 ms, 844 ms and 130 MB.

## 66. A button that gives something waits for the hand

A page chooses when it asks for the camera, so it can make its user click quickly and ask between two clicks: the second one
fell on "Allow". With the native bars, the buttons that give something to a page (its question, its blocked window, what was
typed for another site) only answer:

- 500 ms after they are drawn, at the same place and saying the same thing;
- to a mouse that has moved by 8 pixels over them since, however long the button has been there;
- 1500 ms after a press that came too early, to a finger, which the systems show as a mouse that does not move, and to the
  keyboard: a key that is held down repeats itself, and each repetition starts the wait again;
- once: the end of a double click is not another yes;
- while the window is in front, and all this starts again when it comes back.

The time that counts is the one of the gesture, as the system gives it. A program that is late reads the clicks before it draws
the button. What refuses answers at once, and so do the messages of a page (`alert`, `confirm`, leaving it): their answer gives
nothing that the page does not already have.

## 67. Pages prepare nothing in advance on Windows, and six ways to a blocked tracker stay open

The engine of Windows makes some requests without showing them to the blocker. Three choices close seven of these ways, seen on
Windows: the setting `networkPredictionEnabled` of the internal extension, `PreloadingConfig` against `<link rel=prerender>`, and a rule
that removes the header `Reporting-Endpoints`. `FedCm` is turned off too: it reached a tracker with Chromium 159 on Linux, never in
our tests on Windows. The price: a page prepares nothing before a click, and a site cannot open the sign-in window of the engine. 13 tests
of the blocker, of HTTPS and of the start take as long as before (42 seconds with these choices, 44 without, one run of each).

Refused:

- **`NetworkErrorLogging` turned off.** The same 13 tests were not over after 245 seconds. `Reporting` turned off alone closes the same reports
  with Chromium 159 on Linux, and has not been tried on Windows.
- **A proxy script (PAC) that sends the trackers nowhere.** With Chromium 159 on Linux it closed everything but the STUN server of
  the calls. It also replaces the proxy that the user has set in Windows, and takes 28 to 75 MB of memory.
- **A security policy (CSP) added to the scripts of the workers.** Closed on every script, it also cuts the socket that a site opens to its
  own server. Limited to the requests that belong to no tab, it closes only one of the two ways, and still cuts the same socket.
- **The payment request of a page turned off.** It did not reach the tracker in our tests on Windows, and shops use it.
- **HTTP/2 turned off, against the announces made before a page.** Every site would pay for it.

The six ways that stay open are in [network.md](network.md) and in `tests/browser/leaks.rs`, under the same names. The calls (WebRTC) wait
for the choice of the user.

## 68. The heaviest hidden tabs go first when the computer has almost no memory left

Under 10 % of free memory, Windows writes more and more of it on the disk, and every program waits. The hidden tabs that Brume may
close are then closed without their minute: three at a time, the heaviest first, then the memory is looked at again. It ends above
15 %. A tab that was left less than ten seconds ago stays, and the last one that was left keeps its minute: a user who goes from
one to the other would only make things worse.

Nothing changes in what protects the work of the user (decision 51): a text, a sound, a call, a download or a question keeps its
page. A page that cannot be closed may still work for the user, and is not stopped sooner either. A bubble keeps its usual delays. With the memory saver turned off, or for a site that never sleeps, nothing is closed either.
Nothing appears on the screen: the text that comes over the tab, under the mouse, says why it was put away.

Windows can send a signal by itself, `CreateMemoryResourceNotification`, but it is made for a computer that has only some tens of
megabytes left. Brume reads the free memory when it already looks at its tabs, every five seconds, and only if one of them could
go: no thread and no timer were added. It counts what is free, and what Windows can still promise: when the second one is missing,
programs stop even with free memory.

The engine says which process holds which page on Windows. The question makes all of them work, so it is asked once a minute at
most, and only when there is a choice to make. WebKit does not say it: on Linux, the tab that was left the longest ago goes first.

## 69. A stroke of mist takes the place of the mascot

The mascot and its animals were pleasant, but they said nothing about what Brume does, and they spoke like characters: "It is
stuck" does not tell anybody what to do. The new identity is a sheet of squared paper and a stroke of mist over it. The logo is a B
drawn in a single gesture. One gesture for each idea: strike out, scribble, circle, rub out, go up. The rules are in the
[charter](identite/CHARTE.en.md).

In the program, the same stroke says the state of the page, next to a plain word: "Ready", "Opening the page", "Problem", "Warning".
Yellow has left the buttons: it only means "look twice", for a file. The colours of the texts were measured on every ground where
they are used, in light and in dark: 4.5 at least.

Each small size of the icon has its own drawing, and none is computed from another one. Three strokes are drawn little by little,
and their first image is almost empty: when nothing moves, a file of its own shows the whole stroke. The images of the README files
are drawn by `scripts/readme`, with the same brush. The font of their titles, Instrument Sans, is not in the program.

## 70. Brume looks for its new versions, and installs one only after a click

A browser that stays old is dangerous, and nobody comes back to a page to see whether a file has changed. Brume now reads the list of
its versions on GitHub at each start, then once a day at a random hour, and shows a small card. The requests leave from the engine
like those of the filter lists (decision 5), so they follow the Mullvad mode. The setting "Look for new versions" turns them off.
Nothing is downloaded nor installed before a click on "Install".

GitHub is not trusted. Each version has a description signed with a key that stays outside it, in the format of minisign, read by the
small library `minisign-verify`. The number that counts is the signed one, and it must be newer: an old version with a hole cannot be
offered again. The whole list is read, since `releases/latest` leaves out the trial versions. A list that does not exist says nothing to
the user: the project may still be private.

- **An address is checked before it is asked for.** The engine does not follow a redirection by itself: it gives the next address, and
  Rust only accepts four names of GitHub. WebKit cannot do this for a download, so on Linux the last address is checked afterwards.
- **The installer cannot replace a program that runs.** A copy of Brume, started as its last act with `--finish-update`, checks the
  signature and the file again, keeps the file open so that nobody can write in it, runs the installer without any question, then opens
  Brume again if the user asked for it. When a step fails, the former version is still there. The next start erases what is left.
- **Only a program that the installer put there replaces itself.** For another one, and on Linux, where the system installs programs,
  the card opens the page of the version.
- **The tests have a key that everybody knows.** Only the option of compilation `update-tests` accepts it. It does not compile in a
  release build, and a program built with it refuses to replace the Brume of the user.

The key is made once by `scripts/release/nouvelle-cle.ps1` and encrypted by Windows for one account. If this account is lost, the
copies of Brume already installed refuse every later version: their users must download it by hand. `cle-de-secours.ps1` makes a copy
for that day. It is a key file of minisign, that only a phrase opens, so it needs neither Windows nor Brume. The phrase is typed in a
window, twice, and goes straight to the tool: it is not in the command, in a file nor in a message.

## 71. The two styles have one structure and two dresses

Pixel had its own column, menus and settings, with less in them than the simple style. Every new part had to be written twice, or
was missing in Pixel. Both styles now have the same elements, in the same order: only the sheets change. `ui/css/shared` places
the parts of both, `ui/css/simple` and `ui/css/pixel` give their colours, corners and icons, and `isSimple()` stays for the few
things that only one of them has.

Three settings only change Pixel: the size of the cells, the letters and the icons of the sites. They change at once. Brume reads the icon of a site as it did before, and makes its cells itself: a page receives nothing that says which choice
was made.

Hidden tabs can close by themselves after one, seven or thirty days. It is off until the user asks. A pinned tab, one that makes a
sound, has a text that was started, is on a site always kept awake, or was never looked at, never closes that way. The time only
counts while Brume is open, and a tab that closed is found again in the search.

## 72. The movements belong to the interface, and nothing waits for them

A movement only changes how things look: the order of the tabs, the settings and the place of the page change at once, and what is
typed never waits. Under the mouse, a tab is moved by the interface, and Rust still decides the order each time that it passes the
half of another one. The mouse is held by the list, since the line of a tab is drawn again when it changes its group.

Another theme uses the view transitions of the engine. The colours come from Rust, after the click, while the engine draws no frame:
the wait reads the theme with a clock and stops after 300 ms. Where the engine has no such transition, the theme changes at once.
Nothing moves when Windows asks for fewer animations.

The engine gives no click to a page that it draws twice, and no rule of a style sheet changes this: version 0.4.1 lost them for half a
second. So the circle ends as soon as the mouse leaves the choice, and what the mouse did before that is given again in the same order, to
what is under it: `ui/presses.js`.

## 73. A page of the settings is drawn once before it is asked for

The page of the appearance stood still for 183 to 229 ms the first time that it opened in a session: the graphics card prepares
each kind of drawing when it first meets it. Keeping the caches of the engine from one session to the next changed nothing, so they
are still erased. Once the settings are open and quiet, this page is drawn a first time at an opacity of 1 %: the longest stop is
then 17 ms in the Pixel style and 54 ms in the Simple one. That first drawing itself stopped the movements of the page on
screen for 246 and 300 ms. Since version 0.4.4 it goes piece after piece, and the longest stop is about 100 ms. The circle of a new style waits for regular frames for the same reason.

The movements of the Pixel style went by steps, on purpose. Seen next to each other at 60 frames a second, they looked like a slow
program: only the drawn sprites keep their steps. `everything_glides_without_jerks` reads each movement and refuses a step, or more
than 260 ms.

## 74. The first opening, and the one of each version, are in the settings

`welcomed` is false only when Brume writes its settings for the first time. A file of an older version does not have the field:
its user is not told "welcome" again. `arrived` is the version that was welcomed last. Another one, or none, shows the same
opening with the number of the new version: until 0.4.3 an update came without a word, and the user asked for it. The installer
writes the file before the first opening, so its absence proves nothing. The mist never takes a click or a letter: any gesture
ends it and still reaches what is under it. It waits for the first page of Brume that the user looks at: after a first opening by
a link, this is their first new tab.

## 75. Each protection has its own switch

"Block", "hold", "isolate" and "forget" are four switches, all on for everybody, and for the settings of an older version too. Until
0.4.3, only the first one was a switch, and it also turned off the second one while its card said "always".

- Without "hold", a page can send what is typed before the user does, like in another browser.
- Without "isolate", a program goes to the downloads without a question. It still waits under another name until it is received and
  described, since the engine never finishes such a file under its own name. Windows still knows that it comes from the internet,
  and Brume still never starts it. A file that already waits for an answer keeps waiting. What cannot be described is asked about.
- Without "forget", every site counts as a site that the user chose to keep: its cookies and its data stay, by the same copy as the
  others. The cache, the history of the engine and what belongs to a site inside another one still go away. Turned on again, it
  erases from the next close.

On Linux, the engine cannot hold a request, so the card "hold" is not shown, and "forget" stays on.

## 76. The installer asks one question

A new installation only asks for the style: two cards with a real picture, one already chosen, and one button to install. The
folder, the page with large pictures and the choice of both styles at once are gone. "Try it first" shows a style in its real size,
and the settings add the other style later. `--style both` still works on the command line.

The trial used to open invented sites. It now opens the start page of Brume and three pages of a guide, still without the network.
The pictures of the guide are those of the settings, so that nothing is drawn twice.

Linux has the same installer since 0.4.6: the cards, the pictures and the movements are drawn by the same code, and only the window
belongs to each system. The trial is not there: Brume cannot cut its demonstration from the network with that engine, so the button
would lie.

## 77. The opening is a real fluid

The first opening of 0.4.3 slid soft blue spots behind the logo, and the user found it ugly. The film that they had given as a model
owes its strength to one thing: matter that moves, and a figure made of it. The figure of Brume is its letter, which is a stroke of a brush.

- A small fluid is computed on the graphics card: speed, pressure and mist in one picture, and one step for each sixtieth of a second.
  A brush crosses it from right to left and writes the letter on its way. No two openings are the same.
- The Pixel style shows the same fluid with the cells, the dots and the four colours of the hills.
- The page appears through a hole whose edge burns, and the letter flies to the logo of the page: nothing has to fade at the end.
- It lasts less than four seconds, gives its memory back at once, and any gesture ends it. Without a graphics card, the letter and the
  text appear on the colour of the page.
- One clock moves the mist, and starts the text and the flight of the letter. A computer that stops for a moment makes the opening longer and does not cut it,
  up to eight seconds: a new version often opens while the computer is still busy with it.
- A window that has just appeared may say its size twice when the computer is busy: the opening goes on. If the size really changes
  before the brush writes, it starts again around the new middle.
- The first time, the graphics card needs about half a second to prepare. The page is there meanwhile and answers: a key or a click
  at that moment also ends the opening.

## 78. Brume proposes to stay signed in when the user signs in

Brume forgets every site when it closes, and the switch to keep one is in the panel of the site: a new user finds it after the
second time that they typed their password. A card now asks when a form with a password is sent, for the site of the address
bar. A refusal counts until Brume closes. Nothing is asked for a veiled site, for the bubble, for a site that is kept, or when
every site is. Reading that a password field is not empty is all it takes: what is in it stays in the page.

## 79. The pages of a tab are listed with a right click on its buttons

The two buttons show the twelve nearest pages, those of the engine and those that Brume kept when it closed the view to save
memory. The addresses are only read when the user asks for the list. The buttons on the side of the mouse were handled by the
engine alone, which knows nothing of a view that was closed: after a sleep they did nothing. The extension now tells Brume,
which does the same as with its own buttons, unless the page took the press for itself.

A link dropped on the tabs is a link of the page that is shown, not an address typed by the user: a page can write what it
gives to the mouse. It opens in front, only for `http` and `https`, and leaves a bubble no more than its other links do.

## 80. The Simple style is made of glass

The user drew ten pictures of it: bars in capsules over a pale sky, sheets of tinted glass, and a page with round corners.

- Nothing is blurred while the window is used. Behind the bars there is one still picture: the hills of the new tab, which were
  blurred once and only take the colour of the user (`art/mist-day.webp`). It is painted around the page and never behind it,
  because the page is a window of its own, seen through the interface when a menu is open.
- That is also why a menu cannot blur the page. Its sheet is full: at 94 %, a large black title could still be read through it. A test
  computes that what is written on it keeps a contrast of 4.5, in the light and in the dark, at both ends of the setting.
- « Glass », in the page about the look, goes from clear to tinted, and starts tinted. It is for the bars and the column only.
- The mist of the new tab is alive: a near veil and a far one blow at two speeds, rise and fade, thirty times per second. The first
  version moved so little that the user did not see it. The same mist lies under the bars, the column and the page: two pictures side
  by side showed a cut where they met. Each veil is painted once and begins again without a seam (`art/mist-near.webp` and
  `art/mist-far.webp`, made by a program from noise). It costs 7 to 9 % of one core and 0.3 % of the graphics card of this PC, so it
  stops after a minute without a gesture, in another window, when Windows wants no movement or saves the battery. The Pixel style
  keeps a still picture.
- By night no dark line goes around the glass or the page: a thin black stroke is what was seen, not a shadow.
- The same shapes are full when Windows shows no transparency, has a contrast theme or saves the battery.
- The corners of the page are plain arcs, cut by the window itself with the size that the interface draws.
- The fast bars, drawn in Rust, take the new colours and keep their former shapes.

## 81. Closing never loses a text without a question

When the window closes, Brume asks the pages where the user wrote something whether it is still there, and the user whether
to leave it. Only its place is known, never the text.

The page on the screen is asked too, even when nothing is known to be written there: on a busy computer, the window could
close before this word came, and the text was lost without a question. It happened in 3 trials out of 39 with 12 busy cores.
Without an answer, such a page gets 2 more seconds, then counts as empty: a menu, a message or a script can keep it silent, and
a question without a reason would teach the user to ignore them all.

Many editors refuse the change that the engine would make, and write the text themselves: the field is then looked at when
the window closes. A text pasted outside of any field, and kept by the page, counts until the page is left.

What can still be lost without a question: a text in a page that stays silent for 2.7 s before it could say that something
was typed, the one typed during the second when the lists are replaced, the one that a page reads key by key without any
field, the one written in the settings of an extension, and all of them when Windows itself is shut down.

A page that does not answer in 700 ms may hold a text: Brume asks. The scripts of the extension that watch the pages are cut
when it starts again with new lists, which happens a few seconds after the very first start and once a day. It now joins the
pages that are already open, which are then never closed to save memory. What was written there before counts as a text.

## 82. The bar of the bookmarks shows the list as it is

The bar has no list of its own: it shows the bookmarks that are in no folder, and each folder as a menu, in the order of
the list. It is hidden for everybody at the start, and somebody who had Brume before sees no change. On a new tab, the
tiles leave when the bar holds the same.

What the mouse moves there is known by a number that Brume drew itself. A page can imitate the rest of what a drag
holds, so a page only adds a link of the Web, at the place where it is dropped.

The first import that brings the bar of another browser proposes to show it, once, on its last page.

The fast bars do not draw this bar, and its settings are hidden while they are on.

## 83. Only the person chooses the default browser

The installer declares Brume to Windows for its account only, and the uninstaller removes all that it wrote. Windows lets
no program choose for the person: a button opens its page. Brume proposes it once, the fourth day when it is opened, and
only when an installer declared this copy. The settings count these four days, and nothing after them.

Another program can give any text as an address. The installer writes `--link` before it, and what follows is one address
whatever it holds: it can never become an option of the program.

## 84. The banners about cookies are hidden, not answered

EasyList has a list for them, on a server that Brume already asks for its other lists. Nothing answers in the place of
the user: a site that needs the answer has not received one. On 2026-12-30, 43 large sites were opened with the list and
without it, then a page inside 15 of them. None was worse with it. Several could be scrolled again, because the list also
gives back a page that its banner had locked. The banners that a video waits for stay: Brume does not run the scripts of
this list. The players behind a sign-in were not tried.

It is on for a new user. Somebody who had Brume before this choice finds it off. The switch removes the file of the list,
and the shield of the address brings the banners of one site back, with everything else that the blocker does.

## 85. Easy reading draws words, not the page

Readability, of Mozilla, finds the article: it runs on a copy of the page, in the process of the page, apart from its
scripts. What comes out is a list of paragraphs, links and pictures, checked again in Rust, and the interface writes them
as texts. No line of HTML crosses, so a page can put words there, and nothing else. A link that is not of the Web is only
words.

The pictures are the ones that the engine already holds. The hidden page of the blocker draws each one again: the interface
never opens the file of a site. Asking the site again was tried first, and let out what a page had written in the address
of a picture that it drew itself. A picture that does not come leaves no hole. On Linux, only the words come.

The page stays behind, as it was. Any new address closes the reading, and nothing of it is kept. The fast bars do not draw
the button; the key F8 works everywhere.

Brume asks each page whether it has an article, and an engine can take a script of the browser for a click. Under Windows, what
the user presses in Brume is now lost before any page is asked: a page could believe that it had been clicked, for five
seconds. On Linux, WebKitGTK 2.50 tells the page that it was pressed once (`hasBeenActive`), but no window opens and
`isActive` stays false: `tests/linux/popups.rs` watches both.

## 86. Extensions come from a file, and Brume checks them itself

WebView2 can load the folder of an extension, and nothing more: no store, no card of permissions, no update. The user gives a file,
`.crx` or `.zip`. The signature of a `.crx` proves that the file goes with the key that it holds, not who made it. No store answers for it: the card says
so. Another file never takes the place of an extension that is there: it has to be removed first.

Brume can also read the file from the store of Chrome or Edge, with the link that the user gives, and look for newer versions. The
terms of the Chrome store are for Google Chrome, and refuse automated requests. This code is left out of the programs that are given to
people: it needs the option `extension-stores` when Brume is compiled. It then wants two signatures, the one of the author, whose key gives the
identifier of the link, and the one of the store.

The card tells in plain words what the extension can do, from the strongest right to the weakest. An update that asks for
more waits for an answer. With `debugger` or `proxy`, an extension could read everything or leave the Mullvad mode: it is refused. With
`management`, `privacy`, `nativeMessaging` or `downloads`, it could turn off the blocker, start a program or save a file without any check.
Refusing them turned away too many honest extensions. The engine never hears of these permissions: they are taken out of the manifest, the
shim answers no in their place, and the card says what will not work. A file to save goes through a page, and so through the checks of Brume.

An extension that waits for its button (`activeTab`) gets every page, because the engine has no button that could give it one. This is more
than it asked for, and its card says it before the user accepts.

The engine shows every view of the profile to an extension as a tab, the hidden page of the blocker too. So this page opens nothing
but itself, and Brume makes it again when an extension destroys it. An extension that insists is turned off. The interface has
another profile, which no extension can reach. While the blocker is being made again, an address chosen by the user waits for it, in a
new tab as in one that is open. A link pressed in a page does not wait: for a part of a second, a tracker can answer there.

A small file is added to each extension, `brume-shim.js`, for the calls that WebView2 does not answer. The settings of the extensions
stay when Brume erases the data of the sites, and an extension can have written an address there: the card says it.

The engine guarantees 30,000 rules to each extension, and shares 300,000 more. The blocker used 24,838 on 2026-12-30. Above 30,000,
the extensions of the user could take its room: the number has to be read again when the lists change.

On Linux, the engine only knows another kind of extensions: Brume runs them itself, as a trial, and their page says so. What was tried is in [extensions.md](extensions.md).

## 87. The refusal of tracking is a signal, and says so

Global Privacy Control is one header and one value in the page. It stops nothing: the blocker does. It is on for a new user, and
off for somebody who had Brume before, like the banners. The page can read it before its own scripts. It is not on Linux,
where Brume cannot add a header to every request of a page.

## 88. A picture of the page stays in the window until the user chooses

The engine gives the picture: what is on the screen or the whole page. It stays in memory, in the process of Brume. It is written only with
"Save", in the folder of the downloads, and copied only with "Copy". Any other end forgets it. A page higher than
16,384 points is cut there under Windows, and the card says it: the engine draws nothing after that.

## 89. The settings start with what nearly everybody looks for

Thirteen pages with short names, as « Hold » or « Isolate », had to be learned. There are now ten lines at most on the first page, and
eight pages behind it. A name says what the setting does, one sentence says what it changes, and the rest is behind "Learn more".

- A setting has one place. The first page shows some of them again, with the same line, so both always agree.
- A yes or no is a switch, two or three choices are side by side, and more are a list. What is chosen is blue everywhere.
- The search knows the words that people use, as "ads", "dark" or "password" (`ui/texts/settings-words.js`), says in which page the
  setting is, and goes to its line. The former names of the pages still lead to the right one.
- The Simple style shows the pages in a column, and the Pixel style as cards. The order and the words are the same.
