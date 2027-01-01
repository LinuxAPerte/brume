# Network connections

This page lists the connections that Brume makes by itself, without any request from a page. The
pages you open make their own connections, which are not listed here.

Measured on 2026-12-23 with the release build, Windows 11 and the WebView2 runtime 159.0.4402.78: a
new profile, no page opened, every connection of the process tree recorded for two minutes without
a proxy, and for seven minutes through a local SOCKS5 proxy that wrote down every name.

## Made by our code

| When | Where | Why | How to turn it off |
| --- | --- | --- | --- |
| First start, then once a day while the browser is open or when it starts | `easylist.to`, `raw.githubusercontent.com`, `ublockorigin.github.io` | Download the filter lists | Turn off the blocker in the settings |
| First start, then twice a day in the same way | `hole.cert.pl`, in Poland | Download the list of fake sites. No address that you visit is sent: they are compared on your machine | Turn off the blocker in the settings |
| At each start, then once a day at a random hour | `api.github.com`, `github.com`, `release-assets.githubusercontent.com` | Look for a new version of Brume, and read what signs it. The installer is only downloaded after your click | Settings, "About", "Look for new versions" |
| Every 10 seconds in Mullvad mode, and when the settings of this mode are open | The address of the proxy, `10.64.0.1:1080` by default | Show whether the proxy answers. Nothing goes through it | Turn off the Mullvad mode |
| When you click "Analyze" next to a file, after you gave your key | `www.virustotal.com` | Know what the antiviruses think of the file | It is off until you give a key. Settings, "VirusTotal" |

A download of a list tells its server your IP address and the version of the engine. No identifier
is added. In Mullvad mode the downloads go through the proxy.

An extension is added from a file that you have: no store is asked for anything, neither for the file nor for a newer version. An
extension that is added can make its own connections: they are not listed here.

Searches go to `duckduckgo.com`, or to the engine chosen in the settings, when you press Enter. Nothing is sent while you type: suggestions
come from your tabs, your bookmarks and the history that you imported, on your machine.

The import from another browser, the saved passwords and Windows Hello make no connection.

Checking a downloaded file sends nothing: its signature and its SHA-256 are read on the machine. When you
open a program that you kept, Windows itself may ask Microsoft about it. In Windows Sandbox, the network is
off unless you turn it on for one session. If you do, the programs in the sandbox use your connection.

### The demonstration

`--demo` shows a short guide that is in the program, and has no access to the network. Every request of a page is answered
by the program itself. Whatever would still leave the engine goes to a proxy that does not exist, `127.0.0.1:9`, with the
options of the Mullvad mode: no name is resolved, and the calls and QUIC are off. The filter lists are not downloaded. A test
tries an image, `fetch`, a WebSocket, a call and an address that is typed, and counts what arrives: nothing.

### VirusTotal

VirusTotal is a service of Google. It receives your personal key, your IP address and the SHA-256
fingerprint of the file, never its name, its origin or the pages that you visit. VirusTotal can tell its
customers that this fingerprint was searched.

The file itself is sent only after another question, each time. It is then shared with the companies that
make antiviruses and with researchers, and cannot be taken back. It is sent under the name `file`.

In Mullvad mode these requests go through the proxy like the pages. Without the proxy, they do not leave.

### New versions of Brume

Brume reads the public list of its versions on GitHub. The request is the same for everybody: it has no identifier, no
cookie, and says neither which version you have nor which system you use, apart from what the engine tells every site.
GitHub, which belongs to Microsoft, sees your IP address. In Mullvad mode the requests go through the proxy like the pages.

When the list has a newer version, its description and its signature are read too. The installer is downloaded only when you click
on "Install". No request leaves for another site than GitHub: under Windows, the address of each redirection is checked before it
is followed. Under Linux, the engine follows it by itself, and the answer is refused if it ended elsewhere. When the list does not
exist, nothing is shown.

### Filter lists

The lists are downloaded and stay on your machine. They are not part of the repository or of the
binary.

| List | Licence |
| --- | --- |
| [EasyList](https://easylist.to/easylist/easylist.txt) and [EasyPrivacy](https://easylist.to/easylist/easyprivacy.txt) | GPL 3.0 or later, or CC BY-SA 3.0 or later |
| [Liste FR](https://raw.githubusercontent.com/easylist/listefr/master/liste_fr.txt) | CC BY-SA 3.0 |
| [uBlock Origin lists](https://github.com/uBlockOrigin/uAssets): filters, badware, privacy, quick fixes, unbreak | GPL 3.0 |
| [EasyList – Cookie Notices](https://ublockorigin.github.io/uAssets/thirdparties/easylist-cookies.txt), only while « Hide the banners about cookies » is on | GPL 3.0 or later, or CC BY-SA 3.0 or later |
| [Warning List](https://cert.pl/en/posts/2020/03/malicious_domains/) of CERT Polska, the team that answers incidents on the Polish internet | "May be used by any user for any purpose, including commercial purposes", without any warranty. It names its sites itself, from what people report to it |

The Warning List is made by CERT Polska alone, which has no link with Brume and answers for nothing in it. Until 2027-01-01, a trial of
Brume used the list of malware-filter. One of its sources, OpenPhish, is free of charge for personal use only.

Easy reading finds the article on your machine, and takes its pictures from what the engine already shows. The engine may ask
the site for the styles of the page once more, as the page itself would.

The list of fake sites makes one rule for the engine, and Brume also compares the address of each page with it before the page opens. On
2027-01-01 it had 129,394 whole sites, in 3.6 MB (1.6 MB to download). It takes about 26 MB more than the former list, which had
14,208 sites and 23,774 pages, and the opening was about 0.1 s longer (three starts of each, in turn, on a busy computer). The list is made for the people of Poland: it knows
the false shops, parcels and investments that are also seen elsewhere, but fewer of the pages that imitate a French or an American
service. Of the 14,208 sites of the former list, it had 672. It names whole sites only, and no page of a shared service. Brume leaves out an
entry that would stop everything under a name that people share, such as `docs.google.com` or `github.io`. Not covered: the frames
inside a page, a site that is too new for the list, and the pages opened in the first seconds of the very first start, until the
list is there. When it arrives, the pages that are open are compared too. Turning off the blocker everywhere turns this off;
turning it off for one site does not.

### The refusal of tracking

When it is on, under Windows, every request of a page carries `Sec-GPC: 1`, and the page can read
`navigator.globalPrivacyControl`. It says that the user does not want to be tracked, nor their data to be sold. Some laws oblige
sites to follow it, others do not: it is a demand, not a wall. The sites can also use it to tell this browser from those that do not
send it.

## Made by WebView2

WebView2 belongs to Microsoft and is proprietary. These connections remain:

| When | Where | Why |
| --- | --- | --- |
| About one minute after the start | `edge.microsoft.com/componentupdater`, `msedge.b.tlu.dl.delivery.mp.microsoft.com` | Updates of security components, such as the list of revoked certificates and the Widevine module |
| When a page uses PlayReady, the DRM module of Windows | Servers of Microsoft | Activation of the module and its licences |
| When you allow a site to know your location | The location service of Windows, which asks Microsoft | Find the position |

The component updates are kept on purpose: they are security updates. They go through the proxy in
Mullvad mode. The last two do not follow the proxy of a browser, so PlayReady and the location are
turned off in Mullvad mode. Widevine, the DRM module used by Spotify among others, keeps working
and goes through the proxy.

A certificate withdrawn by its authority is only refused when it is in the list of the component
updates. The engine does not ask the authority for each site, which would tell it the sites you
visit. Chrome and Edge do the same.

Windows updates the WebView2 runtime itself with Microsoft Edge Update, a program that runs whether
Brume is open or not.

According to Microsoft, WebView2 can also send required diagnostic data, which an application cannot
turn off. We did not see any during the measurements. This does not prove that it never happens.

### What the blocker does not stop on Windows

The blocker stops the requests that the engine shows to it. The engine makes a few others without showing them, for the programs that a site
leaves behind its pages, for calls, and when a site announces what it will need. A page that uses them can still reach a tracker of the
lists, which then learns at least the address of your connection. `tests/browser/leaks.rs` tries 47 ways with WebView2 158, first without a
filter, then with one: six stay open. They are written in the test, and decision 67 says why they stay:

- the engine tells no extension about some of them, and closing them all would break the sites that need them;
- closing the calls breaks calls. This choice belongs to the user;
- the engine acts on the announces before the rules of the blocker see an answer, and has no switch for them.

One more way was only seen with Chromium 159 on Linux: the reports of errors that a site can ask the browser for. Turning them off made
WebView2 158 too slow to finish its tests, so they stay on.

What the test does not prove. Without any filter, 17 of the 47 ways brought nobody to the tracker, so the filter had nothing to stop. Some
are closed for every site by the settings below. For seven others, **we do not know if the blocker stops them on Windows**.

On Linux, the filters of WebKitGTK stopped the 28 ways that the same page took without them.

### What is turned off

| Setting | Effect |
| --- | --- |
| `--disable-background-networking` | No experiments, no extension updates, no other background service. Without it, `config.edge.skype.com` is contacted |
| `--disable-domain-reliability` | No connection reports sent to site owners |
| `--disable-breakpad` and custom crash reporting | No crash report is sent. The engine still writes a report on the disk when one of its processes crashes. It can hold what a page showed: Brume deletes it at once, or at its next start if it was itself stopped by force at that moment |
| `--no-pings` | Links do not notify a third address when they are clicked |
| `HttpsUpgrades`, `HttpsFirstBalancedModeAutoEnable` | The engine no longer goes back to HTTP without asking. Brume has its own HTTPS rule |
| SmartScreen setting and `msSmartScreenProtection` | Addresses and downloads are not sent to Microsoft for checking. `*.smartscreen.microsoft.com` is no longer contacted at start |
| `FedCm` | A page cannot ask the engine to question a sign-in service without a click. A site that asks is refused at once, and can know it before it asks (tried with Chromium 159 on Linux: twice, 0 to 14 ms). What the sites of the large sign-in services then show, such as the small window of Google or its button, has not been tried |
| `SkiaGraphite` | The engine draws with Ganesh, which has less to prepare at each start. It changes nothing on the network. |
| `PreloadingConfig` | `<link rel=prerender>` loads nothing. The engine otherwise loads this page of another site around the blocker, even when nothing else is prepared in advance |
| `networkPredictionEnabled`, set by the internal extension | Pages prepare nothing in advance: no connection (`preconnect`), no name looked for, no page of another site loaded before a click (`speculationrules`). None of this follows the rules of the blocker, and a connection alone gives an address to a tracker. Known limit: Brume waits two seconds for this setting at its start. After that it opens the pages without it, and nothing says so |
| The header `Reporting-Endpoints`, removed by the internal extension | A site cannot name, with this header, a third address that receives reports on its pages. The rules of the blocker do not see these reports. The header stays when the blocker is off, for every site or for this one |
| Tracking prevention of the engine | Replaced by our blocker, so that turning it off for a site is enough |
| Password and form filling | Nothing is saved or suggested by the engine |

SmartScreen warned about dangerous sites and downloads. The uBlock Origin "badware" list and the list of fake sites replace a
part of this protection, not all of it.

`--host-resolver-rules` keeps two names away from the network: `brume.invalid`, the internal address of
the interface, and `wpad`, the name through which any machine of the network could offer itself as a proxy
(decision 49). When Windows is set to detect a proxy, the engine still asks the DHCP server.

## Pages without encryption

An `http://` address is opened with HTTPS instead. When the site has no HTTPS version, the browser
asks before opening the page without encryption. Addresses of this machine are not concerned.

The engine does not wait for the browser before it sends a request, so a rule of the internal
extension stops these pages in the engine itself. The rule is missing in two cases, and the request
of an `http://` page can then leave before it is cancelled:

- the engine refuses the extension: the browser says that the blocker does not work;
- the extension is loading again, for a moment, after an update of the filter lists.

## Mullvad mode

All the traffic of the engine goes through one SOCKS5 proxy. The settings are given when the engine
starts, so it restarts when the mode changes.

| Setting | Effect |
| --- | --- |
| `--proxy-server=socks5://…` | One proxy and no other choice. When it does not answer, nothing is loaded |
| `--proxy-bypass-list=brume.invalid;<-loopback>` | Local addresses go through the proxy too |
| `--host-resolver-rules="MAP * ~NOTFOUND , EXCLUDE …"` | Names are resolved by the proxy. A local lookup fails |
| `--webrtc-ip-handling-policy=disable_non_proxied_udp` | WebRTC cannot send packets beside the proxy. Calls may fail in this mode |
| `--disable-quic` | No QUIC, which uses UDP |
| `msPlayReadyWin10`, `msEdgeLegacyPlayReadyCdm` turned off | No PlayReady, see above |

Windows opens the folders of the network (`\\server\folder`) itself, beside the proxy. In this mode
Brume refuses them, as a page or inside a file of this computer.

A Windows policy can replace the options of WebView2
(`Software\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments`). When there is one for
Brume, the Mullvad mode refuses to start. The `WEBVIEW2_*` environment variables, which do the same,
are removed at start.

Checked with a local SOCKS5 proxy: pages, frames, workers, downloads, filter lists and a Widevine
video went through it. Once it was cut, during a session or before the start, no connection left the
process tree.

What this mode does not do:

- It does not change what a site can learn from the engine, such as the screen, the fonts or the
  version.
- Cookies stay when you turn the mode on or off, so a site can link both visits. Close the browser
  between the two to erase them.
- An application opened from a link does not use the proxy. The browser asks first and says so.
