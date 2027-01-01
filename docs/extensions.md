# Extensions: what was tried before building them

Brume has extensions since 0.5. They are added from a file: the stores are left out of the program, see "Terms of the stores". How they work is in [decisions.md](decisions.md), point 86. This page is the result of
the trial that came before, and stays as it was written, apart from the conditions below. It was done on Windows, on 2026-12-30, with the WebView2 runtime
159.0.4402.78 and a debug build of Brume that could load folders of extensions in the profile of the pages. The browser
ran on a hidden desktop, with test profiles and no account. Linux is not concerned.

**Short answer:** possible, on the conditions below. Of the eight extensions tried, six did their job, also after Brume was closed
and opened again. Bitwarden was only seen until its sign-in screen, and Tampermonkey runs no script. Without the first three conditions, extensions would
be dangerous.

## What must be true before any extension is allowed

1. The hidden page of the blocker opens nothing but itself. Done.
2. Brume makes this page again when an extension destroys it, and says so. Done: an extension that insists is turned off.
3. An extension cannot close Brume. Today any of them can, without any permission, with `windows.remove` on a tab. The shim only avoids it for
   honest extensions: Brume itself must tell this from the cross of its window. Done.
4. The blocker does not link a tab with the small window of an extension. Done.
5. The engine never hears of `management`, `privacy`, `nativeMessaging`, `downloads` and what records the screen: they are taken out of
   the `manifest.json`, and the card says what will not work. Until 2026-12-31 the extension was refused. `debugger`, `proxy`,
   `webAuthenticationProxy` and `automation` still are. Optional permissions are removed, apart from the harmless ones.
6. The corrections of `src/extensions/shim/` are added to each extension.
7. The terms of the Chrome Web Store: nothing is asked of a store, see the end of this page. Done.

## The five questions

### 1. Is the blocker safe?

Its rules are. Its hidden page was not.

An extension **without any permission** sees every view of the profile as a tab, with its number, and can act on it. With
`tabs`, it also reads the address of the hidden page. What a homemade extension could do:

| Action on the hidden page | Before | Now |
| --- | --- | --- |
| `tabs.update` to a page of the extension | **The page took its place and could talk to Brume as the blocker.** It received the settings of the blocker, which hold the sites where it is off. The key of VirusTotal goes the same way | Refused |
| `tabs.update` to `about:blank` | The page was gone | Refused (unit test only) |
| `tabs.update` to a site | Refused | Refused |
| `tabs.goBack` | Not tried | Harmless |
| `tabs.remove`, `tabs.reload` | Harmless | Harmless |
| `windows.remove`, `tabs.discard` | The page is destroyed | **Still destroyed** |

Once the page is destroyed, the network rules still block: the engine applies them. But the elements to hide, the counter,
the protection of what is typed and the updates of the lists stop, without a word. After `windows.remove`, the view says that the
engine failed. After `tabs.discard`, it says nothing: only an answer that never comes can tell. Loading the extension again in the
same view does not repair it. Creating the view again does (`start_blocker`), in both cases.

What an extension with `tabs`, `scripting`, `webRequest`, `declarativeNetRequest` and `<all_urls>` could **not** do:

- run a script or a style in the hidden page, send it a message, read a file of the blocker;
- see the requests of the hidden page, or their headers. A request with a false key was not shown to it;
- redirect the download of a list with a rule of its own;
- let through what the blocker stops, with `allow` or `allowAllRequests` rules of a higher priority;
- see the interface of Brume, where the vault, the settings and the questions are. It has another profile: it is not in
  `tabs.query`, and no script of an extension runs there.

The other way round, the blocker does **not** stop what an extension asks for from its own code: `what_an_extension_sends_by_itself_is_not_blocked`.
In Mullvad mode, these requests go through the proxy too: `an_extension_does_not_go_around_mullvad`.

There is no bubble on Windows. The vault itself was not opened during the trial. An extension that reads all pages can read a password once it
is written in a page.

With the permissions that must be refused, an extension did turn the blocker off (`management`), turn page preparation on again
(`privacy`), change the proxy, which would leave Mullvad (`proxy`), and drive the pages (`debugger`).
`nativeMessaging` works too. **`downloads` is missing from the first list:** a file asked for this way was written in the
downloads folder without any check by Brume, and was not in its list.

One more surprise: `windows.remove` on the window of an ordinary tab closes **the whole of Brume**, as its cross would. No
permission is needed, and an honest extension can do it to close its own window. The shim replaces it.

### 2. Permissions asked for later

Yes, our question before adding can be bypassed in part. Most permissions are asked for, but the question is not ours: `permissions.request` opens a small window of Edge, outside
Brume, in the language of Brume, with "Allow" and "Deny". It stays there after the small window of the extension is closed. After a click on "Allow",
`management` really worked. It needs a gesture of the user: without one, the request fails.

Three optional permissions were granted **in silence**, with only a gesture in the small window: `cookies`, `scripting` and
`browsingData`. For an extension that already reads all sites, `cookies` is strong: it gives the sessions of the user.

Removing `optional_permissions` and `optional_host_permissions` from `manifest.json` is enough: every request then
fails with "Only permissions specified in the manifest may be requested", and no window opens. What is lost:

| Extension | What it cannot ask for any more |
| --- | --- |
| Bitwarden | `privacy` (become the password manager of the browser) and `nativeMessaging` (unlock with the desktop application). Its first screen proposes the former: "Continue" does nothing, "Ignore" goes on |
| Dark Reader | `contextMenus` |
| Return YouTube Dislike | `identity`, for its paid account |
| SponsorBlock | Other sites than YouTube |
| Tampermonkey | `downloads` |

### 3. The active tab

Each view is a window of the kind `popup` for the engine, and its only tab is active. The engine knows which view last had the
keyboard, so the background code gets the right tab **while no small window has the keyboard**. Once it has it:

| Who asks | `active` + `currentWindow` | `active` + `lastFocusedWindow` | with `windowType: "normal"` |
| --- | --- | --- | --- |
| The small window | itself | itself | nothing |
| The background code | the small window | the small window | nothing |

In Dark Reader, the **background code** asks. In SponsorBlock, both do. Correcting the small window only is therefore not
enough.

What works, for both, with two tabs at the same address:

- `extension_shim.js` is the first script of every page of the extension, and runs before its background code
  (`importScripts` or `import`, from a new file next to the original one);
- Brume tells the small window the number of the tab behind it (`Tab::extension_id`), and the small window tells the background code;
- the shim corrects `tabs.query`, `windows.getCurrent` and `windows.getLastFocused`.

What did not work: `AddScriptToExecuteOnDocumentCreated` does not run in the pages of an extension. The number cannot be
written in the address either: Dark Reader refuses messages from an address that it does not know. `runtime.getURL` can give an address that
changes (SponsorBlock).

**`activeTab` is never granted**, because nobody clicks a button of the engine. An extension that only has this permission cannot read
the page, nor its address. Of the eight, this only concerns LanguageTool: its small window does not name the site.

**Linking the tabs.** `link_tabs` counts the tabs that it does not know. The small window is one too many: Brume asks
50 times, then guesses. When a small window opened just after a new tab, the tab got the number of the small window, twice out of twice.
Counters and what is typed would go to the wrong place. A small window can give its own number with `tabs.getCurrent`, which Brume can then leave out (not tried).

**Windows outside Brume.** `tabs.create` and `windows.create` reach Brume as a new window, and open a tab. `runtime.openOptionsPage`,
`tabs.duplicate` and the question about permissions do not: a bare window of Edge opens. The shim replaces the first two.

### 4. Closing and opening again

Brume erases the whole folder of the engine, so the extensions and their settings go too. Only this has to be kept, for each extension
chosen by the user, below `WV2Profile_web`:

- `Local Extension Settings/<id>` and `Sync Extension Settings/<id>`;
- `IndexedDB/chrome-extension_<id>_0.indexeddb.leveldb` and `.blob`.

The trial kept them with the real erasure, then loaded the folder of the extension again at the next start. `chrome.storage` and
IndexedDB came back, for a homemade extension. Dark Reader stayed off after it was turned off, uBlock Origin Lite kept a list that was added,
and Stylus kept a style. The cookie, the local storage and the database of a site did not come back, and their marks were in none of the 91 files left
after the end of the engine, with nine extensions. A compressed file could hide one.

- **Lost:** `localStorage`, the dynamic network rules, permissions given later. Alarms and registered scripts were not tested. uBlock Origin
  Lite makes its rules again from its settings.
- **`onInstalled` says `install` at each start.** Dark Reader then opens its help page each time. The shim must give `update`
  instead, with the same version. Done in 0.5: the page does not open again. The Tampermonkey of Edge still opens its news at each `update`.
- **Addresses of visited sites can stay this way.** The address of the test page was found after closing, in the database of Stylus, which wrote it
  there itself. Brume cannot sort what an extension keeps. The card must say so.

### 5. With uBlock Origin Lite

Everything loads, and there is a lot of room. The 144,108 filters of Brume make 24,838 rules. The engine guarantees 30,000 to each
extension, and shares 300,000 more.

| Situation | Rules of Brume | Room left for Brume |
| --- | --- | --- |
| Brume alone | loaded | 305,162 |
| With uBlock Origin Lite, 7 lists | loaded | 305,162 |
| With 50 of its lists, the most that the engine allows | loaded, even loaded again | 270,507 |
| With an extension that takes 330,000 rules | loaded, even loaded again | 5,161 |

- **Above 30,000 rules, this is no longer guaranteed.** Another extension could then stop the rules from loading, and Brume opens the
  pages without them (`blocker_failed`). A test should watch this number.
- Measured by the log of a local server: the same three addresses out of eleven were stopped alone, with uBlock Origin Lite, and after the
  blocker was loaded again. With the blocker off, uBlock Origin Lite stopped them.
- An address that only Brume stops was still stopped, and counted, with uBlock Origin Lite loaded after it. It went through once the
  blocker was off.
- **The counter falls to 0** for what both stop: the engine only tells the extension that was loaded last. The page
  that explains a blocked address uses the same message. Loading the blocker after the others brings it back.

## The eight extensions

All from the Chrome Web Store, with the shim. "Job done after closing" is what was seen once Brume was closed, erased and opened again with the settings
of the extension kept. The small window and the options were tried before and after.

| Extension | Loads | Small window sees the right tab | Options | Job done after closing | Required permissions to refuse |
| --- | --- | --- | --- | --- | --- |
| Dark Reader 4.9.138 | Yes | Yes. Without the shim: "this page is protected" | Yes | Yes: the page is dark. Its help page opens each time | None |
| uBlock Origin Lite 2026.1228.1533 | Yes | Yes | Yes | Yes: with the blocker of Brume off, it stopped three addresses that went through without it | None |
| Bitwarden 2026.11.3 | Yes | Yes | It has no such page | Not known: only its sign-in screen was seen | None. Optional: `nativeMessaging`, `privacy` |
| SponsorBlock 6.1.6 | Yes | Yes | Yes | Yes: a sponsor was skipped, from 28 to 60 seconds | None |
| Return YouTube Dislike 4.1.7 | Yes | Yes | Yes | Yes: the number of dislikes shows | None |
| Stylus 2.4.18 | Yes | Yes | It declares none | Yes: the style is applied | None |
| LanguageTool 11.5.0 | Yes | The right tab, without its address | Yes | Yes: its tool shows in a text field | None |
| Tampermonkey 5.5.1 | Yes | Yes | Yes | **Runs no script** | None. Optional: `downloads` |

Tampermonkey needs `chrome.userScripts`, which the engine does not give, even with the permission. The switch of Edge for it has no
equivalent here. The developer mode in the preferences and the option of the engine that removes the switch did not change anything.
uBlock Origin Lite uses it for the filters that the user writes.

If optional permissions were enough to refuse an extension, Bitwarden would be the only one refused for the five permissions of the
mission, and Tampermonkey for `downloads`. Removing these lines avoids it.

With Dark Reader, uBlock Origin Lite and SponsorBlock together, Brume 0.5.0 took 510 MB instead of 322 with one page, and 796 MB instead of
587 with ten (private memory, four rounds, 2026-12-30). A link opened in 85 ms instead of 56, and a start took about 0.8 s more.

Other permissions, in the words of the manifests:

| Extension | Reads | Others |
| --- | --- | --- |
| Dark Reader | All pages | `alarms`, `fontSettings`, `scripting`, `storage` |
| uBlock Origin Lite | All pages | `activeTab`, `alarms`, `declarativeNetRequest`, `offscreen`, `scripting`, `storage`, `unlimitedStorage`, `userScripts` |
| Bitwarden | All pages | `activeTab`, `alarms`, `clipboardRead`, `clipboardWrite`, `contextMenus`, `idle`, `notifications`, `offscreen`, `scripting`, `sidePanel`, `storage`, `tabs`, `unlimitedStorage`, `webNavigation`, `webRequest`, `webRequestAuthProvider` |
| SponsorBlock | YouTube, `sponsor.ajay.app` | `scripting`, `storage`, `unlimitedStorage` |
| Return YouTube Dislike | YouTube | `storage` |
| Stylus | All pages | `alarms`, `contextMenus`, `declarativeNetRequestWithHostAccess`, `identity`, `idle`, `offscreen`, `scripting`, `sidePanel`, `storage`, `tabs`, `unlimitedStorage`, `webNavigation`, `webRequest`, `webRequestBlocking` |
| LanguageTool | All pages, by its scripts | `activeTab`, `alarms`, `contextMenus`, `scripting`, `storage` |
| Tampermonkey | All pages | `alarms`, `clipboardWrite`, `contextMenus`, `cookies`, `declarativeNetRequestWithHostAccess`, `idle`, `notifications`, `offscreen`, `scripting`, `storage`, `tabs`, `unlimitedStorage`, `userScripts`, `webNavigation`, `webRequest`, `webRequestBlocking` |

A web page could not open a page of an extension: not in a frame, not with a link, not with `window.open`, not with `fetch`. The
homemade extension did not make any of its pages public.

## The files of the stores

`<id>` is the identifier at the end of the link. All 13 `.crx` files are in the CRX3 format, and a changed byte made every signature
fail.

| Store | Address | Answer |
| --- | --- | --- |
| Chrome | `https://clients2.google.com/service/update2/crx?response=redirect&acceptformat=crx3&prodversion=<version>&x=id%3D<id>%26installsource%3Dondemand%26uc` | 302 to `https://clients2.googleusercontent.com/crx/blobs/…`, then the `.crx`. An empty 204 when `prodversion` is too old for the extension (tried with 90) |
| Edge | `https://edge.microsoft.com/extensionwebstorebase/v1/crx?response=redirect&acceptformat=crx3&prodversion=<version>&x=id%3D<id>%26installsource%3Dondemand%26uc` | 302 to **`http://`**`msedgeextensions.f.tlu.dl.delivery.mp.microsoft.com/…`, then the `.crx`. The certificate of this server does not carry its name: it cannot be asked in HTTPS |
| Firefox | `https://addons.mozilla.org/api/v5/addons/addon/<name>/` | A description in JSON, with `current_version.file.url` (the `.xpi`, in HTTPS) and `hash` (SHA-256), which was right for all eight |

**What a request tells the store:** the identifier, the version given in `prodversion`, the name of the program (`User-Agent`) and the address of
the user, or the one of the proxy. No cookie was sent, and none was received from Chrome in the last answers read. So the identifier alone is not enough for Chrome: without a recent version,
it gives nothing. The same made-up version can be sent for everybody.

Without `response=redirect`, Chrome gives a small XML with the version and the address of the file: enough to look for an update. Edge
does the same when `%26v%3D0.0.0.0` is added after the identifier.

**Signatures of a `.crx`.** Each file has three, over the same bytes (`CRX3 SignedData\0`, the size of the signed header, this
header, the archive). The identifier is the first 16 bytes of the SHA-256 of a public key, written with the letters `a` to `p`. Brume must require all of this:

- the signed header names the identifier of the link;
- a valid signature whose key gives this identifier. This key goes in `manifest.json`, as `key`: the extension then has the same
  identifier as in the store (checked for the eight);
- a valid signature of the store itself. The key of Tampermonkey only has 1024 bits, so the one above is not enough. SHA-256 of the ECDSA P-256
  keys: `61f7f2a6bfcf74cd0bc1fe2497cc9b04254c658f79f2145392867ea8366367cf` for Chrome,
  `675bd8eddd385020177ccfeda25103895799fe41eca5c94e61dc13df359da1dc` for Edge. They were read in the files, not in a document of the stores.

The only folder that had to be removed is `_metadata`. The same extension has another identifier in the store of Edge.

**Firefox.** Six of the eight still use Manifest 2 there: they cannot be installed. LanguageTool and uBlock Origin Lite use Manifest 3, with
`background.scripts` instead of a service worker. They were not loaded. The signature of an `.xpi` is another format (`META-INF`), which was not checked.

## Known extensions, on 2026-12-31

Each one was added with the link of its store, in a test profile, then its button was pressed on a page. Nothing more was tried, unless it is
written: "opens" does not mean that everything works. No account was used.

| Result | Extensions |
| --- | --- |
| Did their job | WhatFont names the font under the mouse. OneTab keeps four tabs and closes them. FireShot takes a picture and saves the file. SingleFile saves the page in one file |
| Opens its window or its page | Google Translate, uBlock Origin Lite, Grammarly, LanguageTool, Dark Reader, GoFullPage, Awesome Screenshot, ColorZilla, Eye Dropper, Keepa, Momentum, Wappalyzer, PrintFriendly, Stylus, Session Buddy, Vimium, Bitwarden, Adblock Plus, AdBlock, SponsorBlock, Return YouTube Dislike, Loom, Notion, Privacy Badger, Ghostery, DuckDuckGo, Proton Pass, Video DownloadHelper |
| Added, nothing seen on the test page | Picture-in-Picture |
| Its window stays empty | Honey, even over a page opened before it was added. The cause is not known |
| Refused | Tampermonkey: the engine has no `chrome.userScripts`, and it would run nothing. Violentmonkey, for the same reason: a small script was added to it, and ran on none of three pages |
| Not tried | JSON Formatter: its number is no longer in the store |

What had to be found for them:

- **For the engine, each view is a window of its own.** An extension that keeps or sorts tabs saw as many windows as tabs, all in front. The
  shim shows one window, with one tab in front.
- **`activeTab` gives nothing**, because the engine has no button to press. The extension gets every page instead, and its card says so.
- **The engine hides the addresses of the tabs** from an extension that reads every page. Chrome shows them: `tabs` is added.
- **The same functions have a second name, `browser`.** What the shim adds has to be there too.
- **Brume stopped** when an extension opened a tab while its small window was there: the view that asked was closed before the engine had its
  answer. It now closes after it.
- **The page that welcomes closes the small window** of Adblock Plus, when its button is pressed just after it was added. This stays, as in
  Chrome: the engine does not tell this page from one that the user asks for in the window.
- **The engine blocks the pages of an extension while it reads its lists**, up to ten seconds for a blocker. A button pressed meanwhile waits.

## Terms of the stores

**Brume asks the stores for nothing.** The code that adds an extension with its link, looks for its newer versions and proposes those of
another browser is only compiled under Windows with `--features extension-stores`, never in a program that is given to people. Without it,
an extension comes from a file, `.crx` or `.zip`, and a newer version is another file, once the former one is removed.

Read on 2026-12-30. This is a reading, not the opinion of a lawyer.

- **Chrome:** a problem. Products are "for use in connection with Google Chrome" (1.2), and one agrees not to access the store "by any means
  other than through the interface that is provided by Google", nor "through any automated means" (3.3).
  <https://ssl.gstatic.com/chrome/webstore/intl/en/gallery_tos.html>
- **Edge:** no text about other browsers was found. The general terms forbid obtaining anything "through any means not intentionally made
  available through the Services". <https://www.microsoft.com/en-us/legal/terms-of-use>
- **Firefox:** no such ban was found in the general terms. Each extension has its own licence.
  <https://www.mozilla.org/en-US/about/legal/terms/mozilla/>

## Known defects

- **Brume stopped once with Violentmonkey** (code 3221226505), on 2026-12-31. Tried again 154 times under a debugger, which would have written
  the calls: it never came back. The cause is not known.
- **Honey** opens an empty window.
- Read in the code by a second reader on 2026-12-31, not played. None gives a right that the card did not say:
  - `brume-page.html` can be put in a frame by a site when an extension opens all its files to sites. The background code then hears a press
    of its button that nobody made, or saves again a file that it had already saved. The page should only act when Brume opened it.
  - For ten seconds after a small window is closed, a page of any other extension opens in front.

## Not verified

- A file taken from the small window while Brume asks where to put it, when this window is closed before the answer.
- A hostile extension that tries to go around the shim. The shim repairs honest extensions, it does not protect.
- An extension that crashes or slows the browser down.
- A real screen, and a small window under a real click.
- Several extensions kept for days, and a change of version.
- Any account: Bitwarden was only seen until its sign-in screen.
