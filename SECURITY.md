<div align="right">

[Lire cette page en français](SECURITY.fr.md)

</div>

# Security

![A blue stroke of mist](docs/images/readme/strip.png)

Brume is a trial version. **Do not use it for your bank or your important accounts.**

## You found a hole

**Do not write it in a public issue.** Someone could use it before it is closed.

1. Open the [private form](https://github.com/LinuxAPerte/brume/security/advisories/new). Only the maintainer reads it. You
   need a GitHub account.
2. Say which version of Brume and which system you use.
3. Give the steps, one by one, and what an attacker gains.

Try it only on your own computer, with false accounts and false passwords. Never send a real virus.

Brume is a personal project, made in free time: no delay is promised, and there is no reward. You will get an answer, and
your name in the notes of the version if you want it. Only the latest version receives fixes.

## What matters most

- A page that controls the interface of Brume, or reads what you type there.
- A wrong address, or a wrong padlock, in the address bar.
- A file opened or a program started without your agreement.
- A connection that goes beside the Mullvad mode.
- A tracker of the lists that is reached although the blocker is on.
- Data of a site that stay after Brume is closed.
- A new version that Brume installs without your click, or that our key did not sign.

## What we already know

You do not need to report these. They are open, or they come from a choice.

| Limit | Where |
| --- | --- |
| Rare ways still lead to a tracker of the lists: the engine does not show them to Brume | Windows |
| A determined site can hide well enough what you type to send it to another one | Windows |
| What you type is not held back at all | Linux |
| The former page can stay on the screen for about a second while the new one comes | Windows and Linux |
| A page that blocks itself can stay on the screen under the new address. It cannot read your keys, but what it shows can mislead | Linux |
| Letters typed behind `Ctrl+L` while the window opens can be lost. None went to the page in a trial of 652 words | Windows |
| Letters typed before the search of `Ctrl+K` is shown can go to the page | Linux |
| A site for calls can see your address on the Internet, except in the Mullvad mode | Windows and Linux |
| An extension that you add sees the pages that its card announces, and can send what it reads there. The blocker does not stop what an extension sends by itself, trackers included. Nobody answers for its file, and Brume does not check what it does. Brume does not look for its newer versions: a fault corrected by its author stays until you add the new file. Its settings stay on the disk, sometimes with addresses of sites | Windows |
| Refusing the tracking is a demand made to the sites. The blocker stops the trackers, the demand does not | Windows |
| SmartScreen is off, so that Microsoft does not receive your addresses. A list of fake sites, compared on your computer, takes a part of its place: it does not know them all, does not look at the frames inside a page, and arrives a few seconds after the very first start. Such a page is never shown, but on a very busy computer the engine can ask for it before it hears the refusal: the site then learns that someone came | Windows |
| The data of the sites are on the disk while Brume is open. They are then deleted, not overwritten | Windows |
| After a sudden stop, or if Windows is shut down while Brume is open, the data of the sites and the encrypted addresses of the tabs stay on the disk until Brume starts again. It erases the data before it opens anything; if it is stopped at that very moment, the next start goes on. With “Open my tabs again at each start”, off by default, the encrypted addresses also stay after a normal end | Windows |
| Another program that runs with your account can read what Brume keeps | Windows and Linux |
| Whoever takes the key that signs the versions, and our account on GitHub, can offer a false version to everybody. The key is never on GitHub | Windows |
| The Mullvad mode trusts any proxy that answers at the chosen address | Windows and Linux |
| `--remote-debugging-port` gives the browser to the programs of the computer. It is off, and only made for tests | Windows |
| `--native` is an interface that is not finished. It is off | Windows and Linux |
| After an update, Brume can take more than a minute to start again | Windows |

## How a new version is checked

Each version comes with a description, `update.json`: its number, the size and the SHA-256 of each file. It is signed, in the
format of [minisign](https://jedisct1.github.io/minisign/), with a key that is not on GitHub, and Brume only knows the public half, `src/updates/brume.pub`. Brume refuses a false signature, a file that
is not the described one, a version that is not newer, and an address outside GitHub. The installer is not downloaded before your
click, and it is checked again just before it is started, without any other program being able to change it meanwhile.

## What is not in our hands

The engine that shows the pages is not made by us. A hole in it goes to [Microsoft](https://msrc.microsoft.com) for WebView2,
or to [WebKitGTK](https://webkitgtk.org/security.html). Windows or your Linux system updates it: install these updates.
