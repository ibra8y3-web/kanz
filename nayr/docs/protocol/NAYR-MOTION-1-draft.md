# NAYR-MOTION-1 — draft specification (not implemented)

**Status: draft for review. No encoder or decoder for this exists yet.** The
shipped, working system remains NVGF-STATIC-1 (see `protocol/NAYR-1.md`), which
is the baseline and the fallback. This document fixes the design so that
implementation, tests and the acceptance table can refer to something concrete.

## 1. Purpose

A symbol that stays in motion and still carries data: an outline that keeps
changing shape, and a ring of carriers that keep orbiting, so the mark is
visibly alive while a camera reads bits from the change itself.

## 2. Symbol anatomy (logical canvas 1024 × 1024, square)

| Element | Geometry | Carries |
| --- | --- | --- |
| Outline | closed cubic spline, 12 control points, one of 16 keyframe shapes, morphing continuously between them | 4 sync bits (keyframe index) + homography |
| Carriers | 12 filled circles, radius 14 px, on 12 distinct orbits `r_i = 0.14 + 0.025·i` of the half-width | 2 payload bits each (24 bits) |
| Anchor | fixed diamond at the centre, 40 px across | orientation, scale reference |
| Margin | 8 % quiet zone on all sides | detection |

Colours: dark background (luminance ≤ 0.15), carriers and outline at luminance
≥ 0.85, single hue family so the symbol reads as one object.

## 3. Frame format

Each displayed frame carries:

| Field | Bits | Meaning |
| --- | --- | --- |
| Keyframe index | 4 | which outline shape is displayed (0–15), advances by 1 each frame |
| Payload | 24 | 12 carriers × 2 bits |
| Parity | 8 | CRC-8 over the 28 bits above (poly 0x07, init 0x00) |
| — | 36 | total per frame |

Stream-level header (sent once, repeated every 32 frames): magic `NAYRM1` (40
bits), session tag (32 bits), payload length (32 bits), content type (8 bits),
content hash (256 bits). Stream-level trailer: a `COMPLETE` frame with the same
hash, so a receiver verifies the whole message before handing it over.

## 4. Bit mapping (carriers)

Carrier `i` sits at angle `θ_i(t) = θ_i(0) + ω·t + d_i(t)·90°`, with
`ω = 45°/frame` (one revolution per 8 frames) and `d_i ∈ {0,1,2,3}`.

- `d = 0` → 00, `d = 1` → 01, `d = 2` → 10, `d = 3` → 11. Carrier 0 is the
  outermost orbit; bit pairs concatenate in orbit order.
- The decoder never measures absolute angle. It measures `Δθ_i` between two
  consecutive captured frames and subtracts `ω`, which removes exposure, gain
  and static misalignment from the estimate.

## 5. Timing model

| Quantity | Value | Note |
| --- | --- | --- |
| Nominal frame period `T_f` | 33.33 ms | 30 fps display hold |
| Display hold | one frame per `T_f`, no interpolation | each frame is a still image for its whole period |
| Expected capture | 30 fps, exposure ≤ `T_f`/2 | longer exposure fuses two frames and destroys the differential reference |
| Usable frames | 80 % assumed | **derived**, not measured; a real device must confirm |
| Decode budget | 33 ms per frame | measured decode cost is 18–21 ms at ≤1280 px, leaving 12–15 ms for the rest of the pipeline |
| Resync | the header repeats every 32 frames | a receiver that loses lock waits at most ≈1.07 s |

Frame drops are handled by the outline's keyframe index: if the index advances
by more than 1 between two captured frames, the receiver knows how many frames
were lost and marks those payload slots as erasures instead of shifting every
carrier by one symbol.

## 6. Decoder stages

| Stage | What it does | Failure → error code |
| --- | --- | --- |
| D1 detect | find the outline's four extreme points, fit a quad | `FRAME_NOT_FOUND` (4000) |
| D2 rectify | homography to the 1024 × 1024 logical canvas | `ORIENTATION_UNDETERMINED` (4007) |
| D3 anchor | locate the centre diamond, confirm scale | `PAYLOAD_REGION_INVALID` (4008) |
| D4 carriers | blob-detect near each orbit radius, assign by radius | `SYMBOL_ERROR` (4003) if fewer than 9 carriers are found |
| D5 phase | angular position per carrier, unwrap against the previous frame, quantise | `LOW_CONFIDENCE` (4001) if the quantisation margin is under 20 % |
| D6 frame | keyframe index from the outline, drop detection, CRC-8 | `SEQUENCE_MISMATCH` (2010) on a bad index, `FRAME_CRC_MISMATCH` (2004) on CRC |
| D7 stream | assemble payload slots, RS(255,223) decode with erasures, verify content hash | `MISSING_FRAMES` (2011), `HASH_MISMATCH` (3002) |

Every code above already exists in `protocol/error-codes.md`; no new code space
is introduced.

## 7. Error handling

- **Per frame**: CRC-8 over the 36 bits. A failing frame is an *erasure* at a
  known slot, not a corruption.
- **Across frames**: Reed–Solomon RS(255,223) over the byte stream, 32 bytes of
  parity per 223 bytes of payload, interleaved so a burst of lost frames spreads
  across codewords.
- **At the end**: SHA-256 of the reassembled content must match the hash in the
  header and in the `COMPLETE` frame, or nothing is returned.
- **Retransmission**: `RETRY` from the receiver names the missing frame indices
  (this already exists in the temporal engine).

## 8. Capacity

24 payload bits × 24 usable frames/s = **576 bit/s**, i.e. 72 B/s, i.e. 720
bytes in a ten-second stare. Compare with one aimed static frame: 484 bytes.
That is the honest trade: the motion symbol is a *stream*, not a faster still.

## 9. Open questions that must be answered before this is built as a product

1. What is the real usable capture rate of a phone camera pointed at a screen
   (assumed 80 %)? Needs a device.
2. What is the smallest carrier that survives hand tremor at arm's length
   (assumed ~8 px at 640 px capture)?
3. Does the outline keyframe index survive motion blur well enough to detect
   frame drops, or does it need a dedicated high-contrast tick?
4. Is a 12-carrier symbol readable at 640 px capture, or must capture be
   1280 px (which uses 21 of the 33 ms budget)?
5. How does the symbol behave on an OLED panel at low brightness (PWM dimming)?

## 10. What this document does not claim

It does not claim novelty (see `docs/research/prior-art-motion-codes.md`), does
not claim a measured transfer rate, and does not claim that two real devices
have exchanged a single byte with it. It is a design, with the numbers that can
be computed today and the measurements that are still missing.
