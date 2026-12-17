# NAYR — صيغة رموز لأي تطبيق

مستودع المراحل A و B و C من مواصفة NAYR الهندسية (الإصدار 1.0).

**NAYR** صيغة مستقلة لتمثيل البيانات في رمز بصري: أي تطبيق يولّد رمزًا بدالة واحدة
ويقرأه بدالة واحدة، مثل ما تفعله المكتبات مع الباركود. التطبيق الأندرويدي في هذا
المستودع هو الأداة المرجعية للصيغة، لا المنتج. الصيغة:
بيانات خاصة (`NAYR/1`)، وطبقة تمثيل بصري خاصة (`NVGF`)، ومحركات Rust للترميز
والرسم والاكتشاف والفك والاستعادة. لا QR ولا Barcode ولا خدمة سحابية في قلب
النظام.

## ما هو منفَّذ ومُختبَر الآن

| الطبقة | الحالة |
| --- | --- |
| NAYR Core (إعدادات، حدود موارد، إصدارات، أخطاء) | ✅ |
| Data Engine (نموذج المحتوى، CBOR حتمي، SHA-256) | ✅ |
| NAYR/1 (ترويسة 48 بايت، CRC32C، تجميع الأجزاء، تحقق) | ✅ |
| Recovery Engine (Reed-Solomon GF(256)) | ✅ |
| NVGF-STATIC-1 (ترميز، هندسة، رسم، رؤية، فك) | ✅ |
| اختبارات round-trip و optical و security و compatibility | ✅ |
| نقل متتابع، جلسات، تشفير، تطبيق Android، WASM | ❌ مراحل لاحقة |

نقل ثابت حقيقي يعمل: نص ← ترميز ← صورة ← فك ← تحقق بايت ببايت. سعة الإطار 484
بايت، وأقصى حمولة نصية 380 بايت، وفك الترميز في نحو 35 مللي ثانية على آلة
البناء المستخدمة.

## البدء السريع

```bash
cargo test --workspace            # كل الاختبارات
cargo run --release -p nayr-sdk --example roundtrip   # مثال كامل
cargo run --release -p benchmark-runner -- benchmarks/reports
cargo run -p protocol-validator -- --check visual-spec/test-vectors
cargo run -p frame-inspector -- 4e41595201000030...
```

## التوثيق

| الملف | المحتوى |
| --- | --- |
| `protocol/NAYR-1.md` | مواصفة البروتوكول (معيارية) |
| `protocol/error-codes.md` | رموز الأخطاء الثابتة |
| `protocol/compatibility.md` | سياسة الإصدارات والتوافق |
| `visual-spec/nvfg-overview.md` | طبقة التمثيل البصري |
| `visual-spec/profiles/nvfg-static-1.md` | معاملات الملف المعتمد |
| `docs/research/phase-a-authenticity-report.md` | تقرير الأصالة والمخاطر (المرحلة A) |
| `docs/engineering/known-issues.md` | ما لا يعمل، وأرقامه المقاسة |
| `docs/security/baseline.md` | خط الأساس الأمني |
| `DEPENDENCIES.md` | التبعيات والتراخيص (لا تبعيات وقت تشغيل) |

## البنية

```
crates/nayr-core      الإعدادات والحدود والإصدارات والأخطاء
crates/nayr-data      نموذج المحتوى + CBOR حتمي + SHA-256
crates/nayr-wire      NAYR/1: الترويسة، CRC32C، الإطارات، التجميع
crates/nayr-recovery  Reed-Solomon على GF(256)
crates/nayr-profiles  سجل ملفات NVGF
crates/nayr-geometry  تخطيط الخلايا، الكوكبة، التبديل، الهوموغرافي
crates/nayr-render    لوحة رسم رمادية + كاتب PNG
crates/nayr-vision    قارئ PNG، عتبة، مكونات، بدن محدب، تصحيح منظوري
crates/nayr-decoder   قياس الخلايا، الرموز، التصحيح، الحاوية
crates/nayr-sdk       الواجهة العليا (nayr_encode / nayr_render / nayr_decode_frame)
crates/nayr-research  نماذج المرحلة A الثلاثة + مِقياس التجارب
tools/                frame-inspector, protocol-validator, benchmark-runner
tests/nayr-tests      roundtrip, optical, security, compatibility
```

## حالة المراحل

- **A — Research & Innovation:** مكتمل. ثلاثة تصاميم، 690 محاولة قياس، تقرير أصالة، اعتماد NVGF-STATIC-1.
- **B — Protocol & Core:** مكتمل. البروتوكول ونموذج البيانات والتحقق والإصدارات ومتجهات الاختبار.
- **C — Static Optical System:** مكتمل. ترميز ورسم ورؤية وفك ونقل حقيقي من صورة إلى بيانات متحققة.
- **D وما بعدها:** غير منفَّذة، وموثقة كغير منفَّذة في `docs/engineering/known-issues.md`.

## Status by phase

| Phase | State | Proof |
| --- | --- | --- |
| A, B, C | done | `docs/research/phase-a-authenticity-report.md`, `benchmarks/reports/` |
| D temporal | done | `cargo test -p nayr-sdk` (sequence tests) |
| F security | done | `cargo test -p nayr-security -p nayr-sdk` (RFC vectors, handshake, replay) |
| G SDK surfaces | done | `bindings/c/build.sh`, `gradle -p bindings/kotlin run`, `bindings/wasm/build.sh` |
| E Android app | built and signed, not run on a device | `apps/android`, see `docs/engineering/phase-defg-status.md` |

`docs/engineering/phase-defg-status.md` lists every command and what could not be
verified without a physical phone.

## What it carries

A NAYR payload is bytes with a declared content type (text, binary, JSON, file,
URI, vCard, ticket) and an optional label — see `docs/api/content-types.md`. Text
is one content type, not the format. One symbol carries up to 380 bytes; a
sequence carries up to 1 MiB.

NAYR is independent of QR Code and barcode: it does not use, wrap, decode or
depend on any other symbology.

## NAYR 2.0 (app)

- The app creates a payload with a declared content type (text, link, vCard, file) and shows it either as one static symbol or as a motion stream.
- The app receives a motion stream: point the camera at a moving symbol, the reader fills in frames and reports `received / expected`, then shows the message.
- Motion streams of any length reassemble (the frame index only marks order; a repeated frame is ignored and a jump restarts the message). Verified in `cargo test -p nayr-ffi` and through the Kotlin/JNI path.
- Not in this build: the developer section (10.5), motion output in the Web app (the Web app is static-only), and anything that needs a real camera, which cannot be exercised here.
