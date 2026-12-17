# Mapping the current tree onto the section 13 layout

Target tree (section 13) and where each part comes from today. Nothing is
rewritten: directories move, `Cargo.toml` paths and `use` lines follow, tests
stay the same and must stay green after every step.

```
nayr/
  core/        session  protocol  message  runtime
  encoding/    encoder  payload  profiles
  geometry/    generator  primitives  transforms
  temporal/    frames  synchronization  sequencing
  vision/      detection  calibration  tracking
  decoder/
  recovery/
  security/
  sdk/         rust  android  web  ffi
  applications/android  applications/web
  tests/       unit  integration  optical  security  performance
  benchmarks/
  docs/        architecture  protocol  api  research
  README.md
```

## Crate moves

| Target | From | Notes |
| --- | --- | --- |
| `nayr/core/protocol` | `crates/nayr-wire` (frame.rs, header) | frame + header code becomes the `protocol` module |
| `nayr/core/message` | `crates/nayr-wire` (assemble.rs, types.rs) | message types, assembler |
| `nayr/core/session` | `crates/nayr-core` (config, limits) + session registry | limits/config plus the session list |
| `nayr/core/runtime` | `crates/nayr-core` (error, context) | error model, capabilities, init/shutdown |
| `nayr/encoding/payload` | `crates/nayr-data` | content model, CBOR, hash |
| `nayr/encoding/profiles` | `crates/nayr-profiles` | profile tables |
| `nayr/encoding/encoder` | `crates/nayr-render` (encoder side) | symbol packing + frame capacity |
| `nayr/geometry/primitives` | `crates/nayr-geometry` (primitives.rs) | cell shapes, finder patterns |
| `nayr/geometry/transforms` | `crates/nayr-geometry` (transforms.rs) | rotation/scale helpers |
| `nayr/geometry/generator` | `crates/nayr-render` (layout → image) | frame → canvas |
| `nayr/temporal/frames` | `crates/nayr-temporal` (split) | split_message |
| `nayr/temporal/synchronization` | `crates/nayr-temporal` (sync/ack) | ACK/NACK/RETRY timing |
| `nayr/temporal/sequencing` | `crates/nayr-temporal` (receiver, snapshot) | SequenceReceiver, resume |
| `nayr/vision/detection` | `crates/nayr-vision` (locate) | finder search, quad fit |
| `nayr/vision/calibration` | `crates/nayr-vision` (sample) | grid sampling, thresholds |
| `nayr/vision/tracking` | `crates/nayr-vision` (track) | across-frame tracking |
| `nayr/decoder` | `crates/nayr-decoder` | image → frame bytes |
| `nayr/recovery` | `crates/nayr-recovery` | error correction, erasures |
| `nayr/security` | `crates/nayr-security` | X25519, HKDF, AEAD, sessions |
| `nayr/sdk/rust` | `crates/nayr-sdk` | public Rust API (section 9) |
| `nayr/sdk/ffi` | `crates/nayr-ffi` + `bindings/c` | C ABI + header |
| `nayr/sdk/android` | `bindings/kotlin` (JNI) + Kotlin wrapper | JNI bridge and Kotlin SDK |
| `nayr/sdk/web` | `bindings/wasm` | WASM build + JS/TS wrapper |
| `nayr/applications/android` | `apps/android` (app + ui modules) | the app, the design system, screenshots |
| `nayr/applications/web` | `web/` | index.html, scan.html, embedded WASM |
| `nayr/tests/unit` | unit tests inside crates | stay in place as `#[cfg(test)]` |
| `nayr/tests/integration` | `tests/nayr-tests/tests/roundtrip.rs`, `compatibility.rs` | |
| `nayr/tests/optical` | `tests/nayr-tests/tests/optical.rs` | |
| `nayr/tests/security` | `tests/nayr-tests/tests/security.rs` | |
| `nayr/tests/performance` | `tools/benchmark-runner` + `benchmarks/` | |
| `nayr/docs/*` | `docs/*`, `protocol/*`, `visual-spec/*` | protocol → docs/protocol, api → docs/api |
| `nayr/benchmarks` | `benchmarks/` | reports stay as they are |

## Order of work (each step ends with a green test run)

1. `git mv` the crates that map one-to-one (`nayr-data` → `nayr/encoding/payload`,
   `nayr-profiles` → `nayr/encoding/profiles`, `nayr-decoder`, `nayr-recovery`,
   `nayr-security`, `nayr-temporal` split later, `nayr-sdk` → `nayr/sdk/rust`).
2. Split `nayr-wire` into `core/protocol` and `core/message`; keep a re-export so
   `use nayr_wire::…` keeps compiling until the call sites are updated.
3. Split `nayr-core` into `core/runtime` (error, context) and `core/session`.
4. Split `nayr-geometry`/`nayr-render`/`nayr-vision` into the module names above,
   re-exporting the old paths for one commit.
5. Move `bindings/*`, `apps/android` → `applications/android`, `web/` →
   `applications/web`, tests into `tests/<kind>/`.
6. Update `Cargo.toml` `members` and `[workspace.dependencies]` paths, then
   `cargo test --workspace`, the C/Kotlin/WASM binding scripts, and `node web/test.mjs`.
7. Only after everything is green: drop the temporary re-export modules.

Rule kept throughout: no behaviour change while moving. Any file that would
change behaviour gets its own commit and its own test.
