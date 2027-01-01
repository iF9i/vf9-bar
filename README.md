<p align="center"><img src="docs/images/banner-ar.png" width="100%" alt="VF9 Bar"></p>
<h1 align="center">VF9 Bar</h1>
<p align="center">شريط زجاجي عائم ياخذ مكان شريط مهام ويندوز 11.<br>مجاني، مفتوح المصدر، بدون حساب.</p>
<p align="center"><a href="https://github.com/iF9i/vf9-bar/releases/latest/download/VF9Bar-Setup.exe"><img src="docs/images/download-ar.svg" height="76" alt="حمّل VF9 Bar"></a></p>
<p align="center"><a href="README.en.md"><b>English</b></a> · <a href="CHANGELOG.md">وش الجديد</a> · <a href="https://github.com/iF9i/vf9-bar/issues">بلّغ عن مشكلة</a> · <a href="https://vf9.dev/bar/">صفحتنا</a></p>

<p align="center"><picture><source srcset="docs/images/film-ar.avif" type="image/avif"><img src="docs/images/film-ar.webp" width="100%" alt="VF9 Bar: start and search, the island with prayer times, quick settings and what you copied, dark and light"></picture></p>

<div dir="rtl">

## من وين جبناه

**أنا ما صنعت هذا البرنامج من الصفر.** أخذته من ناس نشروا شغلهم مفتوح المصدر، وعدّلت عليه:

| المشروع | وش أخذنا منه |
|---|---|
| [BirdBar](https://github.com/bbirdg/BirdBar) من BlackBird | **الأساس اللي بنينا عليه VF9 Bar**، وتحديثات أخذناها بعدين: تثبيت اللوحات، دمج أجزاء الشريط، تنبيهات الجهاز، قوائم Spotify، وغيرها |
| [Smooth](https://github.com/fursonek/smooth) من fursonek والمساهمين | البرنامج الأصلي اللي BirdBar مبني عليه |

**أغلب العمل لهم، ولهم الشكر على شغلهم وكرمهم.** VF9 Bar نسخة معدّلة، مو رسمية منهم، فلا تبلغهم بمشاكلها: بلّغ
[هنا](https://github.com/iF9i/vf9-bar/issues).

## التثبيت

<p align="center"><img src="docs/images/install-ar.png" width="100%" alt="1, 2, 3"></p>

1. نزّل ملف التثبيت من الزر فوق وافتحه.
2. إذا طلع تحذير ويندوز اضغط **More info** ثم **Run anyway**. يطلع لأن الملف ما عليه توقيع رقمي مدفوع.
3. خلاص.

إذا منعه **Smart App Control** فما يطلع لك زر Run anyway، والبرنامج ما راح يشتغل وهو شغّال على جهازك.

| | |
|---|---|
| **يحتاج** | ويندوز 11 (64 بت) |
| **التحديث** | البار يقول لك، وتثبّته بضغطة |
| **الخروج** | زر يمين على الساعة ثم *Quit* |
| **الإزالة** | إعدادات ويندوز ← التطبيقات ← VF9 Bar |
| **اختفى شريط المهام؟** | شغّل `vf9bar.exe --restore` |

## وش يسوي

- **الشريط** يعوم تحت الشاشة أو فوقها، وترتّب أجزاءه وبرامجه بالسحب أو تضمّها
- **الجزيرة** (اختيارية) فوق الشاشة: الوقت والموسيقى والإشعارات والصوت
- **أوقات الصلاة** بطريقة أم القرى، تنحسب على جهازك، مع خيار يوقف المقطع ويهدّي التنبيهات وقت الصلاة
- **الأوضاع** (العمل، اللعب، المذاكرة) تفتح برامجها بضغطة، و**المجموعات** تفتح برامجك المحفوظة
- **ابدأ والبحث** يلقى البرامج والملفات والإعدادات ويحسب
- **لوحات مثبّتة** تبقى مفتوحة
- **استهلاك أدوات الذكاء الاصطناعي** (Claude وCodex وAntigravity)
- **جهازك**: المعالج وكرت الشاشة والذاكرة والشبكة والأقراص، وبطاريات الأجهزة اللاسلكية
- **اللي نسخته**: نصوص وصور وملفات، مشفّرة على جهازك
- **الإعدادات السريعة**: واي فاي، بلوتوث، السطوع، الإضاءة الليلية، وصوت كل برنامج
- **التقويم والمهام والطقس والإشعارات** ومؤقت تركيز
- **عربي من اليمين لليسار**

<p align="center">
<img src="docs/images/home.png" alt="Home panel" height="420">
<img src="docs/images/prayer.png" alt="Prayer times" height="300">
</p>

<table>
<tr><td align="center" width="50%"><img src="docs/images/start.gif" width="100%" alt="ابدأ والبحث"><br><b>ابدأ والبحث</b></td><td align="center" width="50%"><img src="docs/images/prayer.gif" width="100%" alt="أوقات الصلاة"><br><b>أوقات الصلاة</b></td></tr>
<tr><td align="center" width="50%"><img src="docs/images/quick.gif" width="100%" alt="الإعدادات السريعة"><br><b>الإعدادات السريعة</b></td><td align="center" width="50%"><img src="docs/images/clips.gif" width="100%" alt="اللي نسخته"><br><b>اللي نسخته</b></td></tr>
</table>

## الاختصارات

| | |
|---|---|
| <kbd>Win</kbd> | ابدأ والبحث |
| <kbd>Alt</kbd> + <kbd>Tab</kbd> | النوافذ |
| <kbd>Win</kbd> + <kbd>V</kbd> | اللي نسخته |
| <kbd>Win</kbd> + <kbd>A</kbd> | الإعدادات السريعة |
| <kbd>Win</kbd> + <kbd>N</kbd> | الإشعارات |
| <kbd>Win</kbd> + <kbd>1</kbd> … <kbd>9</kbd> | البرنامج اللي بهذا الترتيب على الشريط |
| زر يمين | قائمة، على كل شي |

## هل هو آمن؟

- **الكود كله هنا**، وملف التثبيت يحط معه الكود المصدري
- **بياناتك تبقى على جهازك** في `%LOCALAPPDATA%\VF9 Bar`
- **يتصل بالنت** عشان يشوف التحديثات (وتقدر تطفيه)، وأغلفة قوائم الأغاني، والطقس والتقاويم واستهلاك الذكاء الاصطناعي إذا شغّلتها
- **التحديث** ما يتثبّت إلا بضغطتك، ويتأكد من بصمة الملف
- الملف **غير موقّع رقمياً**، وتقدر تقارن بصمة SHA-256 المكتوبة في صفحة الإصدار

## البناء

تحتاج [Rust](https://rustup.rs) وأدوات C++ من Visual Studio و[Inno Setup 6](https://jrsoftware.org/isinfo.php).

</div>

```
cargo test --workspace --locked
powershell -File installer\release.ps1
```

<div dir="rtl">

## الرخصة والحقوق

[GNU GPL 3.0](LICENSE). Copyright © fursonek and contributors (Smooth), and BlackBird (BirdBar). عدّلناه من 2026-12-28، وتفاصيل
التعديلات في [CHANGELOG.md](CHANGELOG.md). اللي ياخذ البرنامج لازم يقدر ياخذ الكود المصدري. اسم وشعار VF9 لصاحبهم وما تشملهم
الرخصة، واسم وشعار BirdBar ما استخدمناهم.

الطقس من [Open-Meteo](https://open-meteo.com/) برخصة [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). الخطوط
برخصة SIL OFL. رخص المكتبات: [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt). لا علاقة لنا بمايكروسوفت.

</div>
