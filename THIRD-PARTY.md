# Parts by others

VF9 Bar itself is under the GPL 3.0 (`LICENSE`) and made from [BirdBar](https://github.com/bbirdg/BirdBar) by BlackBird, which is made from [Smooth](https://github.com/fursonek/smooth) by fursonek and contributors.

## Modules of PawnIO

`vf9bar-sensors.exe` contains two modules from release 0.2.12 of [PawnIO.Modules](https://github.com/namazso/PawnIO.Modules), unchanged and
signed by their author: `AMDFamily17.bin` and `IntelMSR.bin` (in `crates/sensors/res`).

Copyright (C) 2025 namazso, under the GNU Lesser General Public License, version 2.1 or later (`LGPL-2.1.txt`, in the same folder). They come
without any warranty. Their source is `AMDFamily17.p` and `IntelMSR.p` at <https://github.com/namazso/PawnIO.Modules/tree/0.2.12>.

## PawnIO

The driver [PawnIO](https://pawnio.eu) by namazso is not part of VF9 Bar. Whoever wants the temperature of the processor without another
monitoring program has VF9 Bar fetch its official setup from <https://github.com/namazso/PawnIO.Setup/releases/tag/2.2.0>. Its source is at
<https://github.com/namazso/PawnIO>.

## AI usage

VF9 Bar reads usage through the command-line tools for Claude (`claude`), ChatGPT Codex (`codex`) and Antigravity (`agy`).
These tools are installed separately.

## Typefaces

The letters are made from Montserrat and Alexandria, under the SIL Open Font License (`OFL-Montserrat.txt` and `OFL-Alexandria.txt`, in
`crates/shell/res/fonts`).
