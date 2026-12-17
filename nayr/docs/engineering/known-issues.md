# Known issues and unimplemented features

Nothing here is advertised as working in the code; this file exists so the gap
between the specification and this build is explicit (spec §22.17).

## Measured limitations of NVGF-STATIC-1 (phase C)

From `benchmarks/reports/phase-c-optical.csv` (rendered at 640 px, 5 trials per
condition, all numbers from real runs):

| Condition | Result |
| --- | --- |
| clean, rotation 5/10/20/30/45 deg | 5/5 pass |
| scale 0.6x, 0.8x, 1.5x, 2.0x | 5/5 pass |
| blur radius 1, dim (gamma 2.0, gain 0.55), bright (gamma 0.55, gain 1.35) | 5/5 pass |
| motion blur 5 px @ 30 deg | 5/5 pass |
| perspective keystone 3% | 5/5 pass |
| occlusion 1% of image area | 5/5 pass |
| occlusion 2% and above | fails (beyond the Reed-Solomon budget) |
| Gaussian noise sigma 8 / 16 / 24 | fails |
| blur radius 2 | fails |
| perspective keystone 6% | fails |

Two concrete follow-ups, both profile/engine work rather than protocol changes:

1. **Erasure decoding.** Cells whose ink sum is near zero are known erasures; a
   Reed-Solomon decoder that takes erasures corrects twice as many. This is the
   cheapest way to raise the occlusion tolerance.
2. **Stronger parity profile.** `rs_parity` is a profile parameter. Raising it
   from 22 to 32 per block would roughly triple the damage tolerance at the cost
   of about 40 bytes of capacity.

The noise result is the one that most needs a real camera to interpret: the
modelled noise here is additive Gaussian over the whole image, which is harsher
than a well-exposed screen-to-camera path usually is, and it is also exactly the
condition a real device test must measure.

## Not implemented in this build

| Feature | Phase | Behaviour today |
| --- | --- | --- |
| Sequential / multi-frame transfer | D | `nayr_decode_sequence` returns `NOT_IMPLEMENTED` |
| Frame recovery across a sequence | D | `nayr_recover` returns `NOT_IMPLEMENTED` |
| Android application, CameraX | E | not started (no APK) |
| Encryption, signatures, sessions | F | flags are refused, session API returns `NOT_IMPLEMENTED` |
| Compression | F/G | content model field exists, mode 0 only |
| C ABI, WASM, TypeScript SDK | G | not started |
| Colour or inverted (light-on-dark) frames | - | not supported; the decoder expects dark-on-light |
| PNG reader: 16-bit, palette, interlaced | - | refused with `UNSUPPORTED_IMAGE_FORMAT` |
| Real device / camera tests | E | not done; all optical numbers come from rendered images |

## Engineering notes

* Decode time is dominated by rectification (about 35 ms for a 640 px capture on
  the build machine used here). The cell sampling itself is a few milliseconds.
  Phase E will move rectification to a coarser canonical grid and use the
  platform's image pipeline.
* The visual header is outside the Reed-Solomon area by design, so a badly
  damaged header fails the frame even when the payload might have been
  recoverable. A duplicate header band is a candidate for `NVGF-ROBUST-1`.

## Optical code (NAYR-OPTICAL-1)

| Limit | Evidence |
| --- | --- |
| Only synthetic renders decoded | every test in `crates/nayr-optical` starts from `render()`, no photo, print, camera or screen capture was read |
| No perspective handling | the detector assumes the mark is square to the sensor; keystone is untested and unhandled |
| Dark on light only | an inverted code is not read; Otsu is taken over the whole frame |
| Whole mark must be in frame | the outer reference marks are needed for angle and scale |
| 1024 px is the shipped size | at 768 px at full capacity the sampling window gets close to the path edge |

## Unreproduced failure, 2026-12-17

During one full `cargo test --workspace --release` run, `nayr-tests --test
roundtrip` reported 4 passed and 1 failed. The failing case was not captured,
and it has not happened again: 3 further full workspace runs and 25 runs of the
`roundtrip` binary alone all pass. No temp files or shared state are involved in
that test file. Recorded here rather than closed, because a single unexplained
failure in the grid decoder is not something to forget.
