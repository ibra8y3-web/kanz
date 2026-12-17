# Acceptance status (section 16, fifteen items)

Status words used here: **done** (implemented and proven by the test named),
**partial** (implemented, but a named part is missing), **not verified here**
(built, but cannot be proven in this environment), **not supported**.

| # | Item | Status | Evidence |
| --- | --- | --- | --- |
| 1 | Original encoding engine | done | `crates/nayr-data`, `crates/nayr-wire`; `cargo test --workspace` (145 tests) |
| 2 | Real visual generation engine | done | `crates/nayr-render`, `crates/nayr-geometry`; sizes 256–2048 px in `benchmarks/reports/phase-c-optical.csv` |
| 3 | Independent decoder engine | done | `crates/nayr-vision`, `crates/nayr-decoder`; optical matrix in `benchmarks/reports/` |
| 4 | Documented protocol | partial | `protocol/*.md` describe the current wire format; the section 5.1 header additions (Encoding Profile, Geometry Profile, Synchronization Data) are **not** in the frame yet |
| 5 | Synchronization mechanism | done | `crates/nayr-temporal` (frames, synchronization, sequencing); `cargo test -p nayr-temporal -p nayr-sdk` |
| 6 | Error correction mechanism | done | symbol ECC in `crates/nayr-data`, frame CRC32C, SHA-256 content hash, ACK/NACK/RETRY in `crates/nayr-security` |
| 7 | Two real devices talking | **not verified here** | no second device and no camera in this environment; the Web build (`web/`) is the tool for the first real test |
| 8 | Reproducible tests | done | `cargo test --workspace`; `./bindings/c/build.sh`; `gradle -p bindings/kotlin run`; `./bindings/wasm/build.sh`; `node web/test.mjs`; shared vectors in `bindings/vectors/` |
| 9 | Real performance measurements | partial | encode/render/decode times, success matrix and frame counts measured (`benchmarks/reports/`); battery and distance **unmeasured** |
| 10 | Actual Android application | done, not run on a device here | `apps/android`, signed APK 1.1 (versionCode 2), `apksigner verify` passes |
| 11 | Actual Web interface | done | `web/index.html`, `web/scan.html`; `node web/test.mjs` prints `WEB BUILD OK` |
| 12 | Usable SDK | done | Rust (`crates/nayr-sdk`), C ABI (`crates/nayr-ffi` + `bindings/c/nayr.h`), Kotlin/JNI (`bindings/kotlin`), WASM + TypeScript (`bindings/wasm`) |
| 13 | Engineering documentation | partial | `docs/architecture`, `docs/protocol`, `docs/api`, `docs/research` exist; the in-app developer section (10.5) is not built yet |
| 14 | No fake functions, no dead buttons | done | every screen calls the engine; nothing returns a canned result; unimplemented paths return `NOT_IMPLEMENTED` and are listed here |
| 15 | No mandatory external company dependency | done | no closed libraries, no paid services, no runtime network calls; only build tooling (Gradle/AGP, NDK) is third-party and replaceable |

## What this table does not claim

- Nothing here proves optical transfer between two physical devices.
- Optical figures come from rendered images with modelled degradations, not from a camera sensor.
- Battery use, real-world range and real-world capacity are unmeasured and are not estimated anywhere in the reports.
