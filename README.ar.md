<p align="center">
  <a href="README.md">English</a> | <strong>العربية</strong>
</p>

<div dir="rtl">

<p align="center">
  <img src="docs/icon.png" alt="أيقونة تطبيق PawsOnScreen" width="96" />
</p>

<h1 align="center">PawsOnScreen</h1>

<p align="center">
  <img src="docs/preview.gif" alt="معاينة PawsOnScreen" width="640" />
</p>

<p align="center">
  <a href="https://github.com/akrmz/paws-on-screen/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/akrmz/paws-on-screen/ci.yml?branch=main&label=CI&logo=github" alt="حالة CI"></a>
  <a href="https://codecov.io/gh/akrmz/paws-on-screen"><img src="https://img.shields.io/codecov/c/github/akrmz/paws-on-screen?logo=codecov" alt="تغطية الكود Codecov"></a>
  <a href="https://github.com/akrmz/paws-on-screen/releases/latest"><img src="https://img.shields.io/github/v/release/akrmz/paws-on-screen?label=release&logo=github" alt="أحدث إصدار"></a>
  <img src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-blueviolet" alt="الأنظمة: Windows و macOS و Linux">
  <img src="https://img.shields.io/badge/rust-1.92%2B-orange?logo=rust&logoColor=white" alt="Rust 1.92+">
  <img src="https://img.shields.io/badge/tests-102%20passing-brightgreen" alt="102 اختبار ناجح">
  <img src="https://img.shields.io/badge/binary-~990%20KB-informational" alt="الحجم حوالي 990 KB">
  <a href="#الترخيص"><img src="https://img.shields.io/github/license/akrmz/paws-on-screen?color=green" alt="الترخيص: MIT"></a>
</p>

<p align="center">
  عالم صغير وخفيف جداً من الحيوانات الأليفة لسطح المكتب، مكتوب بلغة <strong>Rust</strong> الصافية لأنظمة <strong>Windows و macOS و Linux</strong>.<br/>
  قطط وكلاب لطيفة تتجول على شريط المهام، تتحدث في فقاعات كلام كرتونية، تطارد الكرات والفراشات،<br/>
  تنام في هدوء، تقفز فوق النوافذ المفتوحة، وتلعب معك بدون أي ثقل على الجهاز.
</p>

---

## أسهل طريقة للتثبيت (أمر واحد — انسخ والصق!)

لا تحتاج أي خبرة برمجية ولا صلاحيات مسؤول. السكربت يتحقق تلقائياً من سلامة الملف عبر `SHA256SUMS`.

### ويندوز 10/11 (افتح PowerShell والصق)
</div>

```powershell
irm https://raw.githubusercontent.com/akrmz/paws-on-screen/main/scripts/install.ps1 | iex
```

<div dir="rtl">

> تفضل النسخة المحمولة (Portable) بدون برنامج تثبيت؟ استخدم:

</div>

```powershell
$env:PAWS_PORTABLE="1"; irm https://raw.githubusercontent.com/akrmz/paws-on-screen/main/scripts/install.ps1 | iex
```

<div dir="rtl">

### macOS (Apple Silicon و Intel) و Linux (افتح الطرفية Terminal والصق)
</div>

```sh
curl -fsSL https://raw.githubusercontent.com/akrmz/paws-on-screen/main/scripts/install.sh | sh
```

<div dir="rtl">

- **macOS:** يثبّت `PawsOnScreen.app` داخل `/Applications` ويزيل تحذير Gatekeeper تلقائياً. شغّله عبر `open -a PawsOnScreen` أو من Spotlight.
- **Linux:** يثبّت `paws-on-screen` واختصار قائمة التطبيقات والأيقونة داخل `~/.local` بدون الحاجة إلى `sudo`. شغّله عبر `paws-on-screen` أو من قائمة التطبيقات.
- **إلغاء التثبيت في أي وقت:**

</div>

```sh
curl -fsSL https://raw.githubusercontent.com/akrmz/paws-on-screen/main/scripts/install.sh | sh -s -- --uninstall
```

<div dir="rtl">

---

## أول 30 ثانية (دليل سريع للمبتدئين)

1. **شغّل PawsOnScreen.** ستظهر قطتان وكلب يتجولون فوق شريط المهام مع أيقونة قطة لطيفة في شريط النظام (أو شريط القوائم).
2. **اضغط بزر الفأرة الأيمن على أي حيوان** (أو اضغط **`Ctrl+Alt+M`**) لفتح **القائمة السريعة**: غيّر عدد القطط والكلاب والحجم (`1x`–`3x`) والسرعة، ارمِ كرات الصوف والتنس، أسقط المكافآت، شغّل **وضع الحفلة (Party!)**، اضغط **انظر إليّ! (Look at Me!)**، أو افتح تبويب **حول (About)**.
3. **العب مباشرة على سطح المكتب:**
   - **حرّك المؤشر قرب الحيوان** ← يلتفت لينظر إليك.
   - **امسح عليه يميناً ويساراً** ← تظهر قلوب ويفرح.
   - **انقر عليه مرتين** ← يقفز بحماس مع شرارات وجملة لطيفة.
   - **اسحب أي كرة** (حتى من فم الكلب!) ← احملها ثم **ارمها** بسرعة المؤشر!
   - **اضغط بزر الفأرة الأيمن على كرة أو مكافأة** ← تختفي بفرقعة لطيفة.
4. **تحتاج هدوءاً؟** اضغط **`Ctrl+Alt+P`** لإخفاء الحيوانات (**0% معالج**)، أو فعّل **وضع التركيز** ليأخذ الجميع قيلولة.

---

## التحميل اليدوي

من صفحة [**الإصدارات (Releases)**](https://github.com/akrmz/paws-on-screen/releases/latest) — كل ملف موثّق في `SHA256SUMS`:

| النظام | الحزمة | طريقة التشغيل |
| --- | --- | --- |
| **Windows 10/11** (x86_64) | `PawsOnScreen-<ver>-windows-x86_64.exe` | شغّل المثبّت (إذا حذّر SmartScreen اختر **More info ← Run anyway**) |
| **Windows** (محمول) | `PawsOnScreen-<ver>-windows-x86_64.zip` | فك الضغط وشغّل `paws-on-screen.exe` |
| **macOS** Apple Silicon | `PawsOnScreen-<ver>-macos-arm64.dmg` / `.tar.gz` | اسحب التطبيق إلى Applications؛ إن مُنع نفّذ `xattr -dr com.apple.quarantine /Applications/PawsOnScreen.app` |
| **macOS** Intel | `PawsOnScreen-<ver>-macos-x86_64.dmg` / `.tar.gz` | نفس الخطوات لنسخة Intel |
| **Linux** (Debian / Ubuntu) | `PawsOnScreen-<ver>-linux-x86_64.deb` | `sudo apt install ./PawsOnScreen-<ver>-linux-x86_64.deb` |
| **Linux** (أي توزيعة) | `PawsOnScreen-<ver>-linux-x86_64.tar.gz` | `tar -xzf ... && ./paws-on-screen` |

---

## أهم المميزات

- **شفافية حقيقية بدون خلفية سوداء على كل الأنظمة:**
  - **Windows 10/11:** `WS_EX_LAYERED` + `LWA_COLORKEY` مع ألوان معتمة 100% (لا شفافية باهتة على الخلفيات البيضاء أو الداكنة).
  - **Linux (X11 / XWayland):** دعم ARGB أو `XShape` مع إصلاح إحداثيات الأشرطة العلوية والجانبية والشاشات المتعددة.
  - **Linux (Wayland الصافي):** دعم `wl_shm::Format::Argb8888` مع `wl_surface::set_input_region` لتبقى المساحات الفارغة قابلة للنقر من تحتها بينما الحيوانات والكرات والقائمة السريعة قابلة للنقر والسحب مباشرة!
  - **macOS:** نافذة شفافة عبر AppKit + `CALayer` بفضاء لوني `kCGColorSpaceSRGB`.
- **تحكم كامل بالكرات والألعاب:** امسك الكرة واحملها وارمها، اسحبها من فم الكلب، انقر يميناً لحذفها، أو اضغط **Clear Toys**، مع ظلال ودوران وتفاعلات مضحكة عند الاصطدام.
- **فقاعات كلام كرتونية وأكثر من 60 جملة لطيفة:** قابلة للتشغيل والإيقاف عبر **`Chat ON/OFF`**.
- **أداء فائق الخفة:** ملف واحد بحجم ~990 KB، بدون متصفح داخلي أو أصول خارجية، وتحديث ذكي **30 / 10 / 0 FPS** حسب النشاط.
- **خصوصية وأمان:** لا يتصل بالإنترنت أثناء التشغيل، حفظ ذري للإعدادات بحد أقصى `64 KB`، قفل نسخة واحدة آمن على Unix، وتحقق `SHA256SUMS` لكل إصدار.

## التحكم والاختصارات

| الاختصار الافتراضي | الوظيفة |
| --- | --- |
| `Ctrl+Alt+P` | إظهار / إخفاء الحيوانات (**0% معالج** عند الإخفاء) |
| `Ctrl+Alt+L` | تشغيل / إيقاف مؤشر الليزر |
| `Ctrl+Alt+B` | رمي كرة عند المؤشر |
| `Ctrl+Alt+C` | نداء كل الحيوانات المستيقظة إليك |
| `Ctrl+Alt+M` | فتح / إغلاق القائمة السريعة |

## تعديل ملف الإعدادات `config.toml` يدوياً (بما فيها النسخة المحمولة)

حتى **النسخة المحمولة (Portable)** تحفظ وتقرأ الإعدادات من مجلد المستخدم في النظام (**وليس** بجانب ملف `.exe`):

- **Windows:** `%APPDATA%\PawsOnScreen\PawsOnScreen\config\config.toml`
- **Linux:** `~/.config/pawsonscreen/config.toml` (أو `$XDG_CONFIG_HOME/pawsonscreen/config.toml` — لاحظ بدون شرطات)
- **macOS:** `~/Library/Application Support/com.PawsOnScreen.PawsOnScreen/config.toml`

1. **أغلق PawsOnScreen أولاً** (لأن الإغلاق يحفظ الإعدادات الحالية وقد يكتب فوق تعديلاتك).
2. أنشئ المجلد وافتح الملف وعدّل القيم المطلوبة، ثم احفظ وأعد تشغيل التطبيق.

**Windows (PowerShell):**
</div>

```powershell
$dir = "$env:APPDATA\PawsOnScreen\PawsOnScreen\config"
New-Item -ItemType Directory -Force $dir | Out-Null
notepad "$dir\config.toml"
```

<div dir="rtl">

**Linux:**
</div>

```sh
dir="${XDG_CONFIG_HOME:-$HOME/.config}/pawsonscreen"
mkdir -p "$dir"
${EDITOR:-nano} "$dir/config.toml"
```

<div dir="rtl">

**macOS:**
</div>

```sh
dir="$HOME/Library/Application Support/com.PawsOnScreen.PawsOnScreen"
mkdir -p "$dir"
open -e "$dir/config.toml"
```

<div dir="rtl">

> لإعادة الضبط الافتراضي في أي وقت: شغّل `paws-on-screen --reset-config` أو اختر **Reset to Defaults** من أيقونة النظام.

## البناء من المصدر

يتطلب **Rust 1.92+**:

</div>

```sh
git clone https://github.com/akrmz/paws-on-screen.git
cd paws-on-screen
cargo build --release
```

<div dir="rtl">

- **Windows:** `.\target\release\paws-on-screen.exe`
- **macOS / Linux:** `./target/release/paws-on-screen`
- **حزمة `.deb` على Linux:** `cargo install cargo-deb && cargo deb --locked`

## حول المشروع

من تطوير وصيانة **akram** ([@akrmz](https://github.com/akrmz) · [akrm.eu.org](https://akrm.eu.org)).

- **الموقع:** https://akrm.eu.org
- **المستودع:** https://github.com/akrmz/paws-on-screen
- **الإصدارات:** https://github.com/akrmz/paws-on-screen/releases
- **المشاكل والاقتراحات:** https://github.com/akrmz/paws-on-screen/issues
- **سجل التغييرات:** [CHANGELOG.md](CHANGELOG.md) · **المساهمة:** [CONTRIBUTING.md](CONTRIBUTING.md) · **الأمان:** [SECURITY.md](SECURITY.md)

## الترخيص

رخصة MIT — راجع [LICENSE](LICENSE).

</div>
