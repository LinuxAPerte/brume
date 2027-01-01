<div align="right">

[Lire cette page en français](CONTRIBUTING.fr.md)

</div>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/readme/contribute-en-dark.png">
  <img src="docs/images/readme/contribute-en.png" width="100%" alt="Come contribute. Code, tests, translations, ideas. A chart of blue squares that goes up, with one orange square: You.">
</picture>

# Help Brume

Thank you for being here. You do not need to know how to program: a clear report helps as much as code.

## How decisions are made

One person maintains Brume, in their free time, and is the only one who can change the project. You propose, they read, and
they accept or not. An answer can take several days. A refusal is about the change, never about you.

## Report a problem

First look at the [open issues](https://github.com/LinuxAPerte/brume/issues): someone may have written it already. If not,
[open one](https://github.com/LinuxAPerte/brume/issues/new/choose) with:

1. what you did, step by step;
2. what you expected;
3. what happened, with a picture if it helps;
4. your system and the version of Brume. On Linux, `brume --report` gives them.

Hide your e-mail address, your name and your private sites in the pictures.

**A security problem never goes in an issue.** Follow [SECURITY.md](SECURITY.md).

## Suggest an idea

Same place. Tell what bothers you today, rather than the button that you would add: there may be a simpler way.

## Translate

Brume speaks English and French. The texts are in [`ui/texts`](ui/texts), and those of the installer in
[`installer/src/screens`](installer/src/screens). To correct a sentence, change it there and propose it. For a new language,
open an issue first: a few places in the code have to learn it.

## Draw

One idea, one gesture, one verb: the colours, the stroke and the logo are explained in the [charter](docs/identite/CHARTE.en.md).
Show a first try in an issue before you draw everything. `scripts/readme/draw.py` makes the images of this page again.

![A blue stroke of mist](docs/images/readme/strip.png)

## Send code

For more than a few lines, open an issue before you start. This way, you do not work for nothing.

**1. Copy the project.** The "Fork" button on GitHub makes a copy that belongs to you.

**2. Build it.**

On Windows, with [Rust](https://rustup.rs) 1.92 or later and the C++ build tools of Visual Studio:

```powershell
cargo build --release
target\release\brume.exe
```

On Ubuntu 24.04, with Rust 1.92 or later:

```sh
sudo apt install build-essential pkg-config libgtk-4-dev libwebkitgtk-6.0-dev bubblewrap xdg-dbus-proxy
cargo build --release --locked --bin brume
target/release/brume
```

**3. Make your change.** [docs/development.md](docs/development.md) explains how the project is organised.

**4. Check it.**

On Windows:

```powershell
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --test browser downloads::
```

The last line runs the tests that concern your change: put their name in place of `downloads::`. The whole series runs once, before a
version is published.

A few tests are known to fail now and then: they are in [the list of what is open to help](docs/roadmap.md#to-help). Any other red
test comes from the change.

On Linux, the tests need `xvfb openbox xdotool dbus gnome-keyring`, and only these run:

```sh
cargo fmt --all --check
cargo clippy --locked --bin brume --test linux -- -D warnings
cargo test --locked --bin brume
cargo test --locked --test linux -- --test-threads=3
```

The tests open the real browser, with its own data folder and its own sites on your computer. Yours are not touched.

**5. Propose it.** Push it to your copy, then open a "pull request". Say what changes for the user, and how you tried it.

### The rules

- One change per pull request, with small commits in the [Conventional Commits](https://www.conventionalcommits.org) format.
- A change of behaviour comes with a test. A test is never weakened to make it pass.
- 500 lines at most per file, and one responsibility per file.
- Comments give a reason, a limit or a workaround, not what the code already says.
- `unsafe` stays in `src/engine`, `src/platform`, `installer/src/platform` and the tools of the tests, with a `SAFETY` comment.
- Outside of `src/engine` and `src/platform`, `src` names neither the engine nor the system: each of them has its own folder
  with the same functions.
- An error that a user can meet is shown with a clear message. No `unwrap()` there.
- A new connection made by the browser itself is described in [docs/network.md](docs/network.md), and can be turned off.
- Visited addresses are never written to a log.
- A new text exists in English and in French.
- No code under the GPL or the AGPL. Say where reused code comes from and keep its notice.

By contributing, you agree that your work is distributed under the [Mozilla Public License 2.0](LICENSE).
