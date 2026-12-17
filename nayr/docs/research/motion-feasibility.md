# Feasibility numbers for motion-based transfer

Every number below is labelled **measured** (from a run in this repository) or
**derived** (computed from stated assumptions, no measurement). Nothing here is
a promise of real-world performance: no camera, no second phone and no human
hand were involved in any measurement.

## What was measured

`cargo run --release -p nayr-ffi --example timing` →
`benchmarks/reports/motion-budget.csv` (7 trials per size, median reported):

| Image width | Render (µs) | Decode (ms) |
| --- | --- | --- |
| 480 | 217 | 18.43 |
| 640 | 328 | 18.35 |
| 800 | 443 | 18.88 |
| 960 | 575 | 18.92 |
| 1280 | 969 | 20.91 |
| 1600 | 1518 | 23.57 |

Consequences, stated plainly:

- At **30 fps** a frame arrives every 33.3 ms. The current single-threaded
  decoder uses 18–21 ms of that at ≤1280 px, leaving 12–15 ms for capture,
  grayscale conversion, tracking and the rest of the app. **Feasible, but with
  little margin.**
- At **60 fps** a frame arrives every 16.7 ms. The decoder alone needs 18.4 ms
  even at 480 px. **Not feasible single-threaded** at any size we measured. A
  60 fps mode would require either decoding every second frame (→ an effective
  30 fps) or a decoder that is roughly 2× faster.
- Decode cost is nearly flat between 480 and 960 px, so there is no reason to
  capture below ~960 px: resolution is almost free until 1280 px.

Also measured earlier (static engine): encode 4 µs, render 643 µs, static decode
median 35 ms at typical capture sizes, static frame capacity 484 bytes.

## What is derived (assumptions stated)

Assumptions: a phone camera asked for 30 fps delivers 30 fps, of which 80 % are
usable after autofocus, motion blur and dropped frames → `N_u = 24` usable
frames/s. At 60 fps the same 80 % gives `N_u = 48`, but the decoder cannot keep
up (above), so 48 is not reachable today.

| Scheme | Bits/frame | `N_u` | Throughput | Bytes in 10 s |
| --- | --- | --- | --- | --- |
| A orbital carriers (12 carriers × 2 bits) | 24 | 24 | 576 bit/s | 720 B |
| B morphing topology | 6 | 24 | 144 bit/s | 180 B |
| C rolling-shutter bands (135 bands × 2 bits) | 270 | 24 | 8100 bit/s | 10 125 B |
| Static NVGF-STATIC-1, 1 frame/s (aimed photo) | 3872 | 1 | 3872 bit/s | 4840 B |
| Static NVGF-STATIC-1, 2 frames/s | 3872 | 2 | 7744 bit/s | 9680 B |

The uncomfortable conclusion: **a motion symbol is not automatically faster than
the static frame we already have.** One carefully aimed static photograph
carries 484 bytes; Design A needs ten seconds of continuous capture to move 720
bytes. Only Design C, which is a time-domain link rather than a moving shape,
beats the static engine — and Design C is the one that flickers.

Where the motion designs win is not raw throughput:

- **Continuous streaming**: no re-aim per frame, no "hold still while it
  captures" moment; the phone can wave slightly and keep receiving.
- **Graceful degradation**: a lost frame costs 24 bits (A) instead of a whole
  484-byte message, so a bad moment does not restart the transfer.
- **The requirement itself**: the user asked for a living symbol, not a dot grid.

## Where each scheme breaks, quantitatively

- **Motion blur.** A hand-held phone at 30 fps with 1/60 s exposure moves the
  image by roughly 2–6 px during exposure (derived from a typical 1–2 px/ms
  hand tremor at arm's length). Carriers in Design A must therefore stay larger
  than ~8 px, which caps their number: at 1024 px and 12 carriers on distinct
  rings, each carrier can be ~14 px — workable, but at 640 px capture they are
  8–9 px and blur eats the phase estimate.
- **Rolling shutter.** A 1080-row sensor reads out in ~20–30 ms (derived from
  published readout figures). At 30 fps that is most of a frame period, so a
  frame captured while the display is changing is sheared. Design A survives
  because carriers are small and their *position* is what matters, but the
  outline must be rectified; Design C depends on this shear and cannot tolerate
  its variability.
- **Frame drops.** A dropped frame in Design A shifts every carrier by one
  symbol unless the frame index is recovered — hence the outline keyframe index
  in the draft spec. Without it, A fails catastrophically (silent corruption),
  which is why the index is mandatory, not optional.
- **Exposure changes.** Differential phase cancels global gain, but a
  black-level shift that clips a carrier destroys it for that frame: one
  erasure, recoverable.

## What would need a real device to settle

- Actual usable frame rate of a phone camera aimed at a screen (we assumed 80 %).
- Real hand-tremor blur at arm's length, and the resulting minimum carrier size.
- Whether a four-level 240 Hz pulse train is tolerable to the eye (Design C).
- Real end-to-end throughput, which needs two devices and a person holding one.
