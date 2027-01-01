<p align="center"><img src="docs/images/banner-en.png" width="100%" alt="VF9 Bar"></p>
<h1 align="center">VF9 Bar</h1>
<p align="center">A floating glass bar for Windows 11, in place of the taskbar.<br>Free, open source, no account.</p>
<p align="center"><a href="https://github.com/iF9i/vf9-bar/releases/latest/download/VF9Bar-Setup.exe"><img src="docs/images/download-en.svg" height="76" alt="Download VF9 Bar"></a></p>
<p align="center"><a href="README.md"><b>اقرأها بالعربي</b></a> · <a href="CHANGELOG.md">What's new</a> · <a href="https://github.com/iF9i/vf9-bar/issues">Report a problem</a> · <a href="https://vf9.dev/bar/">Our page</a></p>

<p align="center"><picture><source srcset="docs/images/film-en.avif" type="image/avif"><img src="docs/images/film-en.webp" width="100%" alt="VF9 Bar: start and search, the island with prayer times, quick settings and what you copied, dark and light"></picture></p>

## Where it comes from

**I did not create this program from scratch.** I took it from people who shared their work as open source, and changed it:

| Project | What we took |
|---|---|
| [BirdBar](https://github.com/bbirdg/BirdBar) by BlackBird | **The base VF9 Bar is built on**, and later updates: pinned panels, joined islands, device alerts, Spotify playlists and more |
| [Smooth](https://github.com/fursonek/smooth) by fursonek and contributors | The original program BirdBar is based on |

**Most of the work is theirs, and we thank them.** VF9 Bar is a modified version, not an official release of either, so
please report problems [here](https://github.com/iF9i/vf9-bar/issues), not to them.

## Install

<p align="center"><img src="docs/images/install-en.png" width="100%" alt="1, 2, 3"></p>

1. Download the setup with the button above and open it.
2. If *Windows protected your PC* appears, press **More info**, then **Run anyway**. The file has no paid signature.
3. Done.

If **Smart App Control** blocks it there is no *Run anyway*, and the program will not run while that is on.

| | |
|---|---|
| **Needs** | Windows 11 (64-bit) |
| **Update** | the bar tells you, one click installs it |
| **Quit** | right click on the clock, then *Quit* |
| **Remove** | Windows *Settings → Apps → Installed apps → VF9 Bar* |
| **Taskbar missing?** | run `vf9bar.exe --restore` |

## What it does

- **The bar** floats at the bottom or top of the screen; arrange its islands and apps by dragging, or join islands
- **An optional island** at the top: time, music, notifications, volume
- **Prayer times** (Umm al-Qura), worked out on your PC, with an option to pause and go quiet at prayer time
- **Modes** for work, games and study, and saved **app groups**
- **Start and search** for apps, files, settings and sums
- **Pinned panels** that stay open
- **AI usage** for Claude, Codex and Antigravity
- **Your PC**: processor, graphics card, memory, network, disks, wireless device batteries
- **What you copied**, encrypted on this PC
- **Quick settings**, calendar, to-do list, weather, notifications, focus timer
- **Arabic** runs from right to left

<p align="center">
<img src="docs/images/home.png" alt="Home panel" height="420">
<img src="docs/images/prayer.png" alt="Prayer times" height="300">
</p>

<table>
<tr><td align="center" width="50%"><img src="docs/images/start.gif" width="100%" alt="Start and search"><br><b>Start and search</b></td><td align="center" width="50%"><img src="docs/images/prayer.gif" width="100%" alt="Prayer times"><br><b>Prayer times</b></td></tr>
<tr><td align="center" width="50%"><img src="docs/images/quick.gif" width="100%" alt="Quick settings"><br><b>Quick settings</b></td><td align="center" width="50%"><img src="docs/images/clips.gif" width="100%" alt="What you copied"><br><b>What you copied</b></td></tr>
</table>

## Keys

| | |
|---|---|
| <kbd>Win</kbd> | Start and search |
| <kbd>Alt</kbd> + <kbd>Tab</kbd> | windows |
| <kbd>Win</kbd> + <kbd>V</kbd> | what you copied |
| <kbd>Win</kbd> + <kbd>A</kbd> | quick settings |
| <kbd>Win</kbd> + <kbd>N</kbd> | notifications |
| <kbd>Win</kbd> + <kbd>1</kbd> … <kbd>9</kbd> | that app on the bar |
| Right click | a menu, on everything |

## Is it safe?

- **All the code is here**, and the setup puts the source next to the program
- **Your data stays** in `%LOCALAPPDATA%\VF9 Bar`
- **Goes online** for new versions (you can switch that off), playlist covers, and for weather, calendars and AI usage if you switch them on
- **Updates** install only when you click, and the file's SHA-256 is checked
- The setup is **not digitally signed**; compare the SHA-256 on the release page

## Build

[Rust](https://rustup.rs), the Visual Studio C++ build tools and [Inno Setup 6](https://jrsoftware.org/isinfo.php).

```
cargo test --workspace --locked
powershell -File installer\release.ps1
```

## Licence

[GNU GPL 3.0](LICENSE). Copyright © fursonek and contributors (Smooth), and BlackBird (BirdBar). Modified by VF9 since
2026-12-28, see [CHANGELOG.md](CHANGELOG.md). Whoever gets the program must be able to get this source too. The VF9 name and
logo belong to their owner and are not covered by the licence; the BirdBar name and logo are not used.

Weather by [Open-Meteo](https://open-meteo.com/) (CC BY 4.0). Fonts: SIL OFL. Libraries:
[THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt). Not affiliated with Microsoft.
