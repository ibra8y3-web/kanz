# Recommendation: what to build, and what it costs

## Recommendation

Build **NAYR-MOTION-1 as Design A (orbital phase carriers) wearing Design B's
outline**: carriers carry the payload, the morphing outline carries frame sync,
session identity and the homography. Keep NVGF-STATIC-1 untouched and shipped as
the baseline, the fallback, and the proof that the toolchain works end to end.

## Why A + B's outline, and not the others

- **B alone is too slow.** 6 bits/frame is 144 bit/s; a 1 kB message would take
  57 seconds of perfect capture. Its robustness is real, and that is exactly why
  it is worth using for the *sync* layer, where a handful of bits per frame is
  all that is needed and a mis-read is fatal.
- **C is fastest and wrong for this product.** 8.1 kbit/s looks attractive, but
  it needs control of the panel's refresh and gamma, it flickers, and it is a
  flashing rectangle rather than a living symbol — it fails the requirement that
  started this work. It is also the most thoroughly prior-art-covered of the
  three. It can be revisited later as an optional high-rate mode.
- **A is the middle path that satisfies the brief.** The symbol visibly moves,
  the payload is in the motion, and the measured decoder cost (18–21 ms) fits
  inside a 33 ms frame at ≤1280 px. Radius-keyed carrier identity removes the
  tracking ambiguity that makes most multi-carrier schemes fragile, and
  differential phase removes absolute-exposure dependence.

## What it costs, compared with the static engine

| | Static NVGF-STATIC-1 (shipped) | NAYR-MOTION-1 (proposed) |
| --- | --- | --- |
| Throughput | 484 B per aimed photograph | 72 B/s of continuous capture |
| Ten seconds of use | 1–2 messages, aimed | 720 B, streamed |
| Failure unit | the whole frame (re-aim and retry) | 24 bits (one erasure) |
| Needs continuous tracking | no | yes — a lost lock costs up to 32 frames to resync |
| New failure modes | blur, glare, angle | blur, drops, phase unwrap errors, hand tremor |
| Decoder cost per frame | 18–24 ms (measured) | same decoder core plus tracking: budget 33 ms |
| Robustness | proven by the optical matrix in `benchmarks/reports/` | unknown until measured on a device |
| Looks like | a dot field | a living symbol |

The honest summary: **motion buys continuity and appearance, and pays for it in
throughput and in new failure modes.** For a 200-byte message the static frame
wins outright. For a symbol that is meant to be looked at, and for a link that
keeps working while the phone moves, the motion design is the right shape.

## What to build first (when he approves)

1. `crates/nayr-motion` (or `nayr/temporal/motion` after the layout move):
   encoder that turns payload bits into a frame sequence, and a decoder that
   consumes a frame sequence. No new cryptography, no new transport — it reuses
   the existing content model, hash, CRC and error codes.
2. A synthetic test bench first, with the *existing* degradations (rotation,
   blur, noise, perspective) applied frame by frame, so the scheme is measured
   the same way the static one was. No device needed to reject a bad design.
3. Only then a device test, which needs two phones and a person. Until that
   happens, every statement about it stays "designed and simulated", never
   "works".

## What would change this recommendation

- If the synthetic bench shows phase unwrap errors above ~1 % of frames at
  640 px capture, A should lose carriers (8 instead of 12) or grow the canvas.
- If a real device shows usable capture below ~15 fps, A's throughput drops to
  ~360 bit/s and the static engine becomes the better default for anything
  larger than a sentence.
- If the flicker question turns out to be acceptable to the user, C becomes the
  high-rate mode worth prototyping, and it is a two-week experiment, not a
  redesign.
