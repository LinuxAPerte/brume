<div align="right">

[Lire cette page en français](linux.fr.md)

</div>

# Brume on Linux

This guide goes further than the [README](../README.md#install-it-on-linux). It supposes that you can open a terminal,
nothing more. You need a 64-bit PC (Intel or AMD).

- [1. Take the right file](#1-take-the-right-file)
- [2. Check the file](#2-check-the-file)
- [3. Install](#3-install)
- [4. Update](#4-update)
- [5. Uninstall](#5-uninstall)
- [6. When something is wrong](#6-when-something-is-wrong)
- [7. What differs from Windows](#7-what-differs-from-windows)
- [8. What was tried](#8-what-was-tried)

![A blue stroke of mist](images/readme/strip.png)

## 1. Take the right file

Every file is on the [page of the version](https://github.com/LinuxAPerte/brume/releases/tag/v0.4.6).

| Your system | The file |
| --- | --- |
| Ubuntu 22.04 or newer, Debian 12 or 13, Kali, Linux Mint 22 | `brume_0.4.6_amd64.deb` |
| Fedora, openSUSE Tumbleweed | `brume-0.4.6-1.x86_64.rpm` |
| Arch | `PKGBUILD` and `brume-0.4.6-linux-x86_64.tar.gz` |
| Gentoo | `brume-0.4.6-linux.run` |
| Another one, without installing anything | `brume-0.4.6-x86_64.AppImage` |
| With a window and without a password (tried on Ubuntu 24.04, Debian 13 and Fedora) | `brume-0.4.6-linux-setup.run` |

You do not know which system you have? Type `cat /etc/os-release` and read the first line.

The `.deb`, the `.rpm` and the package for Arch ask for your password, and also install what Brume needs. The others are
installed for you only. If they miss something, they give you the command to copy.

## 2. Check the file

Download `SHA256SUMS.txt` in the same folder. Open a terminal there, then:

```sh
sha256sum --check --ignore-missing SHA256SUMS.txt
```

The name of your file must be followed by `OK`. If not, delete it and download it again.

![A blue stroke of mist](images/readme/strip.png)

## 3. Install

Type each command in the folder where the file arrived.

### Ubuntu, Debian, Kali, Linux Mint

```sh
sudo apt install ./brume_0.4.6_amd64.deb
```

Keep `./` before the name: without it, `apt` looks for Brume on the Internet and finds nothing.

### Fedora

```sh
sudo dnf install ./brume-0.4.6-1.x86_64.rpm
```

### openSUSE Tumbleweed

```sh
sudo zypper install --allow-unsigned-rpm ./brume-0.4.6-1.x86_64.rpm
```

The package is not signed, and `zypper` asks you to accept it. This is why step 2 matters.

### Arch

Put `PKGBUILD` and the archive in an empty folder. You need `base-devel`, which you probably have.

```sh
makepkg -si
```

### Gentoo

As the administrator:

```sh
echo 'net-libs/webkit-gtk:6 wayland gstreamer keyring' >> /etc/portage/package.use/brume
emerge --ask --getbinpkg --noreplace --autounmask=y --autounmask-continue=y net-libs/webkit-gtk:6 sys-apps/bubblewrap sys-apps/xdg-dbus-proxy media-libs/gst-plugins-good:1.0 media-plugins/gst-plugins-libav:1.0 media-plugins/gst-plugins-vpx:1.0 media-plugins/gst-plugins-pulse:1.0
```

Before you answer yes, look at the line `webkit-gtk`:

- `[binary`: the engine comes already built. It is quick.
- `[ebuild`: your PC is going to build it, for hours. You can answer no.

If `/etc/portage/package.use` is a file and not a folder, add the first line to this file. Do not take away the option
`seccomp` of the engine: it is what isolates the pages, and Brume refuses to open without it.

Then with your account:

```sh
sh brume-0.4.6-linux.run --install
```

A Gentoo with musl cannot start Brume.

### The other systems

```sh
chmod +x brume-0.4.6-x86_64.AppImage
./brume-0.4.6-x86_64.AppImage
```

Nothing is installed: Brume opens from this file. Add `--install` if you want it in your menu.

### With a window

<img src="images/readme/installer-en.png" width="100%" alt="One window, one click, done. Picture of the installer of Brume on Linux.">

```sh
sh brume-0.4.6-linux-setup.run
```

It asks for no password and installs Brume in `~/.local/share/brume-app`.

![A blue stroke of mist](images/readme/strip.png)

## 4. Update

Brume tells you when a new version is there, and opens its page. Download the new file, check it, and type the same command as the
first time.
Your bookmarks and your settings stay.

The engine that shows the pages is updated with your system. **Install these updates**: they bring the security fixes.

## 5. Uninstall

| Installed with | What to type |
| --- | --- |
| the `.deb` | `sudo apt purge brume` |
| the `.rpm`, on Fedora | `sudo dnf remove brume` |
| the `.rpm`, on openSUSE | `sudo zypper remove brume` |
| Arch | `sudo pacman -Rns brume-bin` |
| the installation window | right-click on Brume in the menu, then "Uninstall" |
| the `.run` | `sh brume-0.4.6-linux.run --uninstall` |
| the AppImage | `./brume-0.4.6-x86_64.AppImage --uninstall`, then delete the file |

Your bookmarks and your settings stay in `~/.local/share/Brume`. Delete this folder to erase everything.

![A blue stroke of mist](images/readme/strip.png)

## 6. When something is wrong

Start with this. The command says what is missing, and gives the one to copy:

```sh
brume --check
```

With a `.run` file, type `sh brume-0.4.6-linux.run --check`.

| What you see | Why | What to do |
| --- | --- | --- |
| The window stays black or flickers | The graphics card and the engine do not get along | `brume --software` |
| A video does not start, or its page stops | Something to read the video is missing | Ubuntu, Debian, Kali, Mint: `sudo apt install gstreamer1.0-libav`. Fedora: `gstreamer1-plugin-libav`. Arch: `gst-libav` |
| "Your system does not let Brume isolate the pages" | Ubuntu protects its system, and knows neither the AppImage nor the `.run` | Type the command, or take the `.deb`, which does it for you |
| On Ubuntu 22.04, a video does not fill the screen | The engine of this system stops when a page does it, so Brume does not let it | `F11`, or a newer Ubuntu |
| Spotify, Netflix or Apple Music does not work | The engine cannot play protected music and videos | Nothing for now |
| You are signed out of your sites each time | Brume forgets everything when it closes, except the sites that you choose | Say yes when Brume asks, or press the shield of the address, then "Stay signed in to this site". Not there? See [Stay signed in](#stay-signed-in) |

If nothing helps, [open an issue](https://github.com/LinuxAPerte/brume/issues/new/choose) with what this command prints:

```sh
brume --report
```

It gives your system, your desktop and what is missing. It holds neither your name nor your sites.

## 7. What differs from Windows

The engine is another one: WebKitGTK, free software of the same family as Safari.

- No vault for passwords, no VirusTotal, no sandbox for files, no window hidden from shared screens.
- What you type is not held back before you send it: the engine does not let Brume look at what leaves.
- The blocker uses the same lists, but about 5,500 filters out of 141,700 do not work with this engine. It does not count
  what it blocks.
- A download cannot be paused.
- A proxy that asks for a password does not work.
- Without a graphics card, the mist of a new tab does not move: the processor would spend all its time on it.

### Stay signed in

When you sign in to a site, Brume asks whether you want to stay signed in there. It is the same question and the same setting as on
Windows, but another way to do it:

- The engine writes nothing on the disk, for any site. Brume only writes the **cookies of the sites that you chose**, encrypted, each
  time they change. It gives them back to the engine at the next start.
- **A site that remembers you in another way than its cookies is not kept.** You will have to sign in there again.
- Take a site out of the list, and its cookies leave the disk at once.
- A bubble keeps nothing, and neither does a veiled site.

After a sudden stop, Brume also offers to open your tabs again. Their addresses are encrypted in the same way, and erased each time you
close Brume.

Both need a safe place for the key: the **keyring** of your desktop (GNOME Keyring, KWallet), which usually opens with your session.
Brume never asks you to open it. When there is none, or when it is closed, for example because your session opens without a password,
nothing is written and Brume does not offer these two things. The Flatpak does not reach the keyring: they are not there.

The keyring protects you from a lost or stolen disk, not from another program that you run yourself: it can ask for the key too.

## 8. What was tried

On 28 December 2026, each file of version 0.4.6 was installed in a new system, on the machines of GitHub. A page was opened,
and a picture of the screen proved that it showed.

| System | What worked |
| --- | --- |
| Ubuntu 24.04 | The `.deb`, the `.run`, the AppImage and the window that installs, with the removal. The Flatpak: installation and a page |
| Debian 12, Kali, Linux Mint 22 | The `.deb`: installation, update, removal |
| Ubuntu 22.04 | The `.deb`: installation and a page. A page cannot fill the screen there |
| Debian 13 | The `.deb`, with update and removal, and the window that installs |
| Fedora 45 | The `.rpm`, with update and removal, the `.run`, the AppImage and the window that installs |
| Arch | The package, with update and removal, and the `.run` |
| openSUSE Tumbleweed | The `.rpm`, with update and removal |
| Gentoo | The commands of this page, with the engine received already built, then the `.run` installed in the menu. The page was opened with the Gentoo package |

**Not tried**: a real PC, a real graphics card, a whole desktop (GNOME, KDE, Cinnamon), older or newer versions of these
systems, ARM processors. The commands said "yes" by themselves: you will see one more question. If you try,
[tell us](https://github.com/LinuxAPerte/brume/issues/new/choose).

The details, for the curious and the developers, are in [linux-internals.md](linux-internals.md).
