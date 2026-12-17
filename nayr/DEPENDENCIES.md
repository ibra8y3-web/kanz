# Dependencies and licences (SBOM, phase B/C)

Build environment used for the measurements in `benchmarks/reports/`:

| Component | Version | Licence | Why |
| --- | --- | --- | --- |
| rustc | 1.100.1 (2026-11-25) | MIT/Apache-2.0 | compiler |
| cargo | 1.100.1 | MIT/Apache-2.0 | build tool |

Runtime dependencies of the NAYR crates: **none**. Every engine is implemented
in this repository with the Rust standard library only:

| Capability | Where it is implemented |
| --- | --- |
| CRC32C, CRC-32 (PNG) | `crates/nayr-wire/src/crc32c.rs`, `crates/nayr-render/src/png.rs` |
| SHA-256 | `crates/nayr-data/src/sha256.rs` |
| Deterministic CBOR | `crates/nayr-data/src/cbor.rs` |
| Reed-Solomon over GF(256) | `crates/nayr-recovery` |
| PNG write / read, DEFLATE inflate | `crates/nayr-render/src/png.rs`, `crates/nayr-vision/src/inflate.rs` |
| Thresholding, components, hull, quad fit, homography, rectification | `crates/nayr-vision` |
| Symbol geometry, constellation, permutation | `crates/nayr-geometry` |

Consequence: there is no third-party code in the encoding, decoding, vision or
recovery path, so the independence claim in spec §3 holds by construction. The
cost is that the PNG reader and DEFLATE decoder are ours, and are therefore
tested rather than trusted (see `crates/nayr-vision/src/*` tests).

No network access, no account, no cloud service is required at runtime.
