<<<<<<< HEAD
<div dir="rtl">
=======
<p align="center"><a href="https://github.com/bbirdg/BirdBar/raw/main/docs/images/film.avif"><picture><source srcset="docs/images/film.avif" type="image/avif"><img src="docs/images/dark.png" width="100%" alt="BirdBar in motion: AI usage, a Spotify playlist, a photo dropped on Paint, then joined islands in the light theme, and Arabic"></picture></a></p>
<h1 align="center">BirdBar</h1>
<p align="center">A floating glass bar for Windows 11, in place of the taskbar.<br>Free, open source, no account, no tracking. English, Arabic and Polish.</p>
<p align="center"><a href="https://github.com/bbirdg/BirdBar/releases/latest/download/BirdBar-Setup.exe"><img src="docs/images/download-en.png" height="76" alt="Download BirdBar for Windows 11, free"></a></p>
<p align="center"><a href="README.ar.md"><b>اقرأها بالعربي</b></a></p>
>>>>>>> upstream/main

# VF9 Bar

شريط زجاجي عائم ياخذ مكان شريط مهام ويندوز 11.

![الشريط](docs/images/bar.png)

**[⬇ تحميل ملف التثبيت](https://github.com/iF9i/vf9-bar/releases/latest)** · ويندوز 11 (64 بت) · مجاني ومفتوح المصدر

<p>
<img src="docs/images/home.png" alt="اللوحة الرئيسية" height="420">
<img src="docs/images/prayer.png" alt="أوقات الصلاة" height="300">
</p>

<<<<<<< HEAD
## من وين جبناه

VF9 Bar **نسخة معدّلة** من [BirdBar 1.5.0](https://github.com/bbirdg/BirdBar) من BlackBird، المبني على
[Smooth](https://github.com/fursonek/smooth) من fursonek والمساهمين. **أغلب العمل لهم**، والشكر لهم.
ليست نسخة رسمية منهم، ولا تبلغهم بمشاكلها: بلّغ [هنا](https://github.com/iF9i/vf9-bar/issues).

## شكر وحقوق

**أنا ما صنعت هذا البرنامج.** صنعه أصحاب Smooth وBirdBar ونشروه مفتوح المصدر، فلهم الشكر على شغلهم وكرمهم.
أنا أخذت نسختهم وعدّلت عليها اللي تحت، وأوعد بتعديلات أكثر كل ما سنحت لي الفرصة.

- الطقس والبحث عن المدن من [Open-Meteo](https://open-meteo.com/) برخصة [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
- الخطوط: Montserrat وAlexandria لأصحابها، برخصة SIL OFL.
- مكتبات البرمجة ورخصها: [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt).

## وش عدّلنا (2026-12-28)
=======
- **Batteries** of a wireless mouse, keyboard or headset (Logitech and Bluetooth)
- **AI usage**: what is left of Claude, ChatGPT Codex and Antigravity
- **Spotify playlists** in the player, also without Premium
- **Temperatures** of the processor (Beta) and the disks
- **Pinned panels** stay open, several at once
- **Joined islands**, such as processor and graphics card
- **PC alerts**: a failing or hot disk, little space, a screen below its Hz
- **Search** in the settings, and a new logo

[All changes](CHANGELOG.md)

## What it does

- **Arabic**, from right to left, also in search, dates and timers
- **Keyboard language** on the bar, one click changes it
- **Other screens only**, if you like: the main one keeps the Windows taskbar
- **Graphics card, temperatures**, clock speed and fans
- **See-through** where it lies over your window, and clicks go through
- **AI usage, Spotify playlists, PC alerts**, batteries of wireless devices, joined islands
- **Encrypted** clipboard list; copied pictures are saved as ordinary files

![Dark, with AI usage and a Spotify playlist](docs/images/dark.png)
![Search, the clipboard list, settings, the volume mixer and the batteries](docs/images/more.png)
![Light, with the processor and graphics card joined](docs/images/light.png)
![Arabic](docs/images/arabic.png)
>>>>>>> upstream/main

**في 1.6.0**
- دمجنا جديد BirdBar 1.4.0 و1.5.0 (من أصحابه): شحن الأجهزة اللاسلكية، تثبيت اللوحات، دمج أجزاء الشريط، البحث في الإعدادات، تنبيهات الجهاز، حرارة الأقراص، قوائم Spotify، والمتبقي من اشتراكات أدوات الذكاء الاصطناعي.
- التحديث التلقائي من إصدارات هذا المستودع فقط: يفحص مرة باليوم، ويثبّت بضغطة، ويتأكد من بصمة الملف.
- الأوضاع (العمل، اللعب، المذاكرة): تفتح برامجها بضغطة، مع هدوء التنبيهات وخلفية لكل وضع.
- خيار يوقف المقطع ويمسك تنبيهات الشريط 20 دقيقة وقت الصلاة.
- ما أخذنا: قراءة حرارة المعالج (تحتاج تعريف في النظام) وشعارهم الجديد.

**أضفنا**
- أوقات الصلاة بطريقة أم القرى، تنحسب على جهازك: الصلاة القادمة على الشريط، تنبيه وتذكير وعدّاد، تعديل كل صلاة بالدقايق، والتاريخ الهجري.
- المجموعات: تحفظ البرامج المفتوحة باسم، وتفتحها كلها بضغطة (لين ست مجموعات).
- شاشة الترحيب: خطوة لاختيار المدينة وتشغيل أوقات الصلاة.
- كتابة أي لون مميز برمزه.

<<<<<<< HEAD
**غيّرنا**
- الشريط الأوسط يثبت في نص الشاشة، فتفتح اللوحة الرئيسية وابدأ في الوسط.
- الاسم والشعار وأيقونة البرنامج وألوان الشعار، وهوية البرنامج في ويندوز (ما يتعارض مع BirdBar).
- أسماء الخطوط (مبنية على Montserrat وAlexandria برخصة SIL OFL).
- ملف التثبيت يحط معه الكود المصدري.
- (1.3.1) البرامج المعزولة (sandboxed) ما تقدر تحط أيقونات أو تنبيهات مزيفة على الشريط.

**شلنا**
- اسم وشعار BlackBird (ما تشملهم الرخصة)، وسجل التغييرات وصور المشروع الأصلي وملفات النشر حقته.

## التثبيت
=======
- **Built by GitHub** from the code here, with checksums in `SHA256SUMS.txt`
- **Your data stays** in `%LOCALAPPDATA%\BirdBar`
- **Goes online** for new versions (you can switch that off), playlist covers, and weather and calendars if you add them
- **AI usage** comes from each service's own tool. BirdBar never sees your sign-in
- **Processor temperature** (Beta) installs the [PawnIO](https://pawnio.eu) driver, only if you ask. If an anti-cheat complains, uninstall PawnIO. Not needed while [HWiNFO](https://www.hwinfo.com) runs

> **Never paste a command from a comment into PowerShell to "fix" BirdBar.** Those comments are malware.
>>>>>>> upstream/main

نزّل `VF9Bar-Setup` من [صفحة الإصدارات](https://github.com/iF9i/vf9-bar/releases/latest) وافتحه. الملف غير موقّع رقمياً، فإذا طلع تحذير
ويندوز اضغط **More info** ثم **Run anyway**. وتقدر تقارن بصمة SHA-256 المكتوبة في صفحة الإصدار.

</div>

<<<<<<< HEAD
## English
=======
```
cargo test --workspace
cargo build --release -p smooth-shell -p birdbar-sensors
installer\build.ps1
```
>>>>>>> upstream/main

A floating glass bar for Windows 11, in place of the taskbar. **A modified version** of
[BirdBar 1.5.0](https://github.com/bbirdg/BirdBar) by BlackBird, itself based on
[Smooth](https://github.com/fursonek/smooth) by fursonek and contributors. Most of the work is theirs; this is not an
official release of either.

**I did not create this program.** Thank you to the authors of Smooth and BirdBar for building it and sharing it as
open source. I changed their version, and I hope to improve it further whenever I get the chance.
Weather and town search by [Open-Meteo](https://open-meteo.com/) (CC BY 4.0). Library licences:
[THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt).

<<<<<<< HEAD
Changed on 2026-12-28: added Umm al-Qura prayer times, app groups, a town step in the welcome screen and a custom accent
colour; the pill now stays in the middle of the screen; new name, logo and program identity; fonts renamed; upstream's changelog, pictures and release workflows removed.
In 1.3.1: sandboxed programs can no longer put made-up icons or notifications on the bar.

In 1.6.0: merged BirdBar 1.4.0 and 1.5.0 (their work); updates now come only from this repository's releases (a daily
check, one click to install, the file's SHA-256 is verified); ready modes for work, games and study; an option to pause
and go quiet at prayer time. Left out: the processor temperature driver and the new upstream logo.

### Build

Rust and Inno Setup 6.

    cargo test --workspace --locked
    powershell -File installer\release.ps1

### Licence

GNU GPL 3.0, see [LICENSE](LICENSE). Whoever gets the program must be able to get this source too.
The VF9 name and logo belong to their owner and are not covered by the licence.
=======
[GNU GPL 3](LICENSE). BirdBar is based on [Smooth](https://github.com/fursonek/smooth) by fursonek and contributors, changed since December 2026.
The crates `motion`, `shapes` and `compose` also under MIT or Apache 2.0. Fonts: [SIL Open Font License](crates/shell/res/fonts).
The BlackBird name and logo are not included: use your own if you publish a changed version.

Weather by [Open-Meteo](https://open-meteo.com), CC BY 4.0. Not affiliated with Microsoft.
>>>>>>> upstream/main
