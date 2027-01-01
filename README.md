<div align="right">

[Lire cette page en français](README.fr.md)

</div>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/readme/banner-en-dark.png">
  <img src="docs/images/readme/banner-en.png" width="100%" alt="Meet Brume. A private and secure browser. A large blue B, drawn in a single gesture on squared paper.">
</picture>

> [!WARNING]
> **Brume is a trial version.** It can crash, and some defects remain. Keep your usual browser for your bank, your taxes and
> your important accounts.

<p align="center">
  <a href="https://github.com/LinuxAPerte/brume/releases/download/v0.4.6/brume-0.4.6-setup.exe"><img src="docs/images/readme/download-windows-en.png" height="54" alt="Download for Windows"></a>
  <a href="#install-it-on-linux"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/readme/download-linux-en-dark.png"><img src="docs/images/readme/download-linux-en.png" height="54" alt="Download for Linux"></picture></a>
</p>

<p align="center">
  <a href="https://cdn.jsdelivr.net/gh/LinuxAPerte/brume@main/docs/video/brume.mp4"><img src="docs/images/readme/trailer.webp" width="100%" alt="The start of the film: Meet Brume, a private and secure browser. Click to watch all of it."></a>
  <br><br><a href="https://cdn.jsdelivr.net/gh/LinuxAPerte/brume@main/docs/video/brume.mp4"><img src="docs/images/readme/watch-en.png" height="54" alt="Watch the trailer"></a>
  <br>54 seconds, in French. Turn the sound on: the music is by <a href="https://www.youtube.com/@roy.2.4/">Roy</a>, a real beatmaker.
</p>

![A blue stroke of mist](docs/images/readme/strip.png)

<img src="docs/images/readme/filters-en.png" width="100%" alt="More than 140,000 filters against ads and trackers. A stroke strikes out an ad. Picture of the settings of Brume, with the number of filters.">

It also hides most banners about cookies, without answering for you. On an article, the open book of the address bar shows
only its words and its pictures. A site does not work well? Turn the blocker off for
it, in the address bar.

<img src="docs/images/readme/typed-en.png" width="100%" alt="What you type stays in the page. A scribble hides an e-mail address. Picture: Brume kept another site from receiving the e-mail address typed in a form.">

Some sites send your email address elsewhere before you even click. Brume holds it back and tells you who wanted it.
**Windows only**, and [not in every case yet](#what-brume-does-not-do-yet).

<img src="docs/images/readme/file-en.png" width="100%" alt="A dangerous file never starts by itself. A stroke circles a yellow file, invoice.pdf.exe. Picture: Brume set aside a program that pretended to be an invoice.">

You see where it comes from and whether it is signed. You decide.

<img src="docs/images/readme/erased-en.png" width="100%" alt="Close it, and it is all erased. A stroke rubs out a page. Picture of the settings: cookies, cache and history go away when Brume closes.">

A site can stay signed in. On Linux, this needs the keyring of your desktop.

**Your extensions, on Windows.** In the settings, choose the file of an extension, `.crx` or `.zip`, that its author gives. Before it is
added, Brume tells you in plain words what it will be able to do. It does not ask the stores of Chrome and Edge for anything, and does not
update an extension by itself. On Linux, this is only a trial.

**Keep a page.** `Ctrl+Shift+S` takes what you see, a part of it or the whole page, to copy or to save.

![A blue stroke of mist](docs/images/readme/strip.png)

## Two styles, as you like

You choose when you install it, you can try it before, and you change whenever you want in the settings.

| Simple | Pixel |
| --- | --- |
| <img src="docs/images/readme/style-simple-en.webp" alt="Brume in the Simple style: the tabs in groups of colours on the side, and the page of Belle Île on Wikipedia."> | <img src="docs/images/readme/style-pixel-en.webp" alt="The same page in the Pixel style, in dark: the same groups, with squares, cut corners and blue."> |

<sub>Real captures of Brume, on a real site. Page: [Belle Île](https://en.wikipedia.org/wiki/Belle_%C3%8Ele) on Wikipedia, [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/).</sub>

![A blue stroke of mist](docs/images/readme/strip.png)

## And next to the others?

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/readme/compare-en-dark.png">
  <img src="docs/images/readme/compare-en.png" width="100%" alt="Memory in use, less is better. No site open: Brume 244 MB, Brave 305, Edge 508, Firefox 725. Ten sites open, after 7 minutes: Brume 1,159 MB, Brave 1,170, Edge 1,316, Firefox 1,680. Measured with Brume 0.2, on 24 December 2026, on a single PC with Windows 11.">
</picture>

With ten sites, Brume and Brave are even. Brume opens faster than Edge (0.9 s against 1.2 s), but opens a new tab more slowly
(0.07 s against 0.03 s). [All the measures](docs/speed.md).

![A blue stroke of mist](docs/images/readme/strip.png)

## Install it on Windows

You need Windows 10 or 11, 64-bit. Brume was only tried on Windows 11 and Windows Server 2025.

1. **Download** [brume-0.4.6-setup.exe][exe].
2. **Check it.** In the Downloads folder, right-click in an empty place, then "Open in Terminal". Type:

   ```powershell
   Get-FileHash brume-0.4.6-setup.exe
   ```

   The long line that appears must be this one, which [the page of the version][version] gives too. **If not, delete the file.**

   ```text
   063A04D48F168E5862F5211CE2B313B1DBCB58F035CBFACEE97A9E1425E63755
   ```
3. **Open it.** Windows does not know Brume yet, and the file is not signed: a blue screen will probably show.

<img src="docs/images/readme/smartscreen-en.png" width="100%" alt="Drawing of the blue screen of Windows. Click on More info first, then on Run anyway.">

4. **Choose your style, then click on "Install".** No password: Brume is installed for you only.

<p align="center"><picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/readme/setup-en-dark.webp">
  <img src="docs/images/readme/setup-en.webp" width="640" alt="The installer of Brume: Choose your style, with a real picture of Simple and of Pixel, and the buttons Install, Try it first and Cancel.">
</picture></p>

To update, click on "Install" when Brume tells you that a new version is there. Up to Brume 0.3, come back for the new file
once more. To uninstall, use the Settings of Windows.

## Install it on Linux

You need a 64-bit PC. Download your file, then open a terminal in the folder where it arrived.

| Your system | The file | What to type |
| --- | --- | --- |
| **Ubuntu, Debian, Kali, Mint** | [.deb][deb] | `sudo apt install ./brume_0.4.6_amd64.deb` |
| **Fedora** | [.rpm][rpm] | `sudo dnf install ./brume-0.4.6-1.x86_64.rpm` |
| **Arch** | [PKGBUILD][arch] and [the archive][tar] | `makepkg -si` |
| **Gentoo, openSUSE** | | [The commands are in the guide](docs/linux.md#3-install) |
| **Another one** | [AppImage][appimage] | `chmod +x brume-0.4.6-x86_64.AppImage`, then `./brume-0.4.6-x86_64.AppImage` |
| **With a window** | [setup.run][setup] | `sh brume-0.4.6-linux-setup.run` |

Check the file, update, uninstall, repair, and the list of what was tried: everything is in the **[Linux guide](docs/linux.md)**.
If Brume does not open, type `brume --check`.

[deb]: https://github.com/LinuxAPerte/brume/releases/download/v0.4.6/brume_0.4.6_amd64.deb
[rpm]: https://github.com/LinuxAPerte/brume/releases/download/v0.4.6/brume-0.4.6-1.x86_64.rpm
[arch]: https://github.com/LinuxAPerte/brume/releases/download/v0.4.6/PKGBUILD
[tar]: https://github.com/LinuxAPerte/brume/releases/download/v0.4.6/brume-0.4.6-linux-x86_64.tar.gz
[appimage]: https://github.com/LinuxAPerte/brume/releases/download/v0.4.6/brume-0.4.6-x86_64.AppImage
[setup]: https://github.com/LinuxAPerte/brume/releases/download/v0.4.6/brume-0.4.6-linux-setup.run
[exe]: https://github.com/LinuxAPerte/brume/releases/download/v0.4.6/brume-0.4.6-setup.exe
[version]: https://github.com/LinuxAPerte/brume/releases/tag/v0.4.6

![A blue stroke of mist](docs/images/readme/strip.png)

## What Brume does not do yet

- **Missing:** synchronisation and a version for phones. On Linux, the vault for passwords too, and Brume does not
  install its updates itself.
- **Some extensions do not work.** Tampermonkey runs no script, for example. Firefox extensions cannot be added.
- **On Linux, wait until the search of `Ctrl+K` is shown before you type.** If not, letters can be lost.
- **On Ubuntu 22.04, a video does not fill the whole screen**: the engine of this system stops when a page does it. The other
  systems that we tried do not have this defect.
- **"Fast bars" is only a trial**, off at first in the settings, and only for the Simple style.
- **Look at the address before you type a password.** When you go to another site, the former page can stay on the screen for
  about a second, sometimes longer.
- **A sudden stop leaves traces until the next start.** On Windows, Brume then erases the data of the sites before it opens
  anything, and offers to open your tabs again.
- **An update can take more than a minute to start again** on Windows. Wait until Brume comes back by itself.
- **A few trackers still get through**, and a determined site can get what you type out.
- **Brume does not make you invisible.** A site sees your address on the Internet, except behind a VPN. A site for video calls can
  see it by another way.
- **Brume does not protect a PC that is already infected.** And the SmartScreen warning of Microsoft is off there, so that
  Microsoft does not receive the addresses that you visit.
- **Only one real PC has started Brume on Linux**, with Kali and a former version. The rest was tried in virtual machines.

Did you find a security problem? Do not write it in public: follow [SECURITY.md](SECURITY.md).

![A blue stroke of mist](docs/images/readme/strip.png)

## Questions

**Why Rust?** A browser reads things written by strangers. In some other languages, a small mistake with the memory can be
enough for a page to take control. Rust refuses most of these mistakes before the program even exists. About 82% of Brume is in
Rust. The rest is the buttons and the menus, in both styles.

**Which engine shows the pages?** Not ours. On Windows, the one of Edge, which belongs to Microsoft and is not free software. On
Linux, WebKitGTK, a free engine of the same family as the one of Safari.

**Which data leave?** Nothing comes to us: no account, no statistics. A search goes to DuckDuckGo, or to the engine that you chose, when you press Enter. Once a
day, Brume takes its lists of filters. At each start, then once a day, it asks GitHub for a new version: the settings turn
this off. On Windows, the engine of Microsoft also talks to Microsoft. [All the details](docs/network.md).

**Is it free?** Yes, and the code is free software.

![A blue stroke of mist](docs/images/readme/strip.png)

## Come and help

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/readme/contribute-en-dark.png">
  <img src="docs/images/readme/contribute-en.png" width="100%" alt="Come contribute. Code, tests, translations, ideas. A chart of blue squares that goes up, with one orange square: You.">
</picture>

You do not need to know how to program. [Tell a problem or an idea](https://github.com/LinuxAPerte/brume/issues/new/choose), correct a
[translation](ui/texts), or [send code](CONTRIBUTING.md). I am alone on this project: an answer can take several days.

<a href="https://github.com/LinuxAPerte/brume"><img src="docs/images/readme/star-en.png" width="100%" alt="Like Brume? Leave a star. A big full star, at night, above the coast."></a>

<a href="https://www.star-history.com/?repos=LinuxAPerte%2Fbrume&type=date&legend=top-left">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=LinuxAPerte/brume&type=date&theme=dark&legend=top-left">
    <img src="https://api.star-history.com/chart?repos=LinuxAPerte/brume&type=date&legend=top-left" width="100%" alt="The curve of the stars of Brume, on Star History">
  </picture>
</a>

<p align="center"><b>Made in France</b></p>

<sub>Code and drawings under the [Mozilla Public License 2.0](LICENSE). The licences of the fonts and of the lists are in
[`licenses`](licenses). Brume is not affiliated with Microsoft, Mullvad or the authors of the lists.</sub>
