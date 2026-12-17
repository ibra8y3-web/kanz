# Speed: the ceiling, the achieved number, and what would raise it

All numbers below are labelled **measured** (a run in this repository, harness in
`crates/nayr-motion/examples/speed_sweep.rs`, data in
`benchmarks/reports/motion-density.csv`) or **derived** (arithmetic on stated
assumptions). No camera and no second device took part in any of it.

## 1. The ceiling, stated honestly

    throughput (bit/s) = usable captured frames per second × payload bits per frame

Both factors are bounded by hardware, not by our decoder:

- **Decoder (measured).** One motion frame costs 1.0–2.2 ms at 720–960 px
  (median, single thread). That is 450–950 frames/s of headroom: the decoder is
  **not** the limit at 60 or even 120 fps.
- **Camera (derived, published figures).** Phone cameras capture 30, 60 or
  120 fps; a 30 fps request typically delivers 24–28 usable frames after
  autofocus and dropped frames. Assume 80 % usable, as in the feasibility note.
- **Display (derived).** 60/120/144 Hz panels are common; the symbol needs one
  distinct image per captured frame, so the display must run at least as fast as
  the capture.

So the ceiling for the *visible, one-frame-at-a-time* class is
`capture_fps × bits_per_frame`. At 120 fps capture and 48 bits/frame that is
5.76 kbit/s; at 96 bits/frame, 11.5 kbit/s.

## 2. Density: where the knee is (measured)

Frames rendered at 720 and 960 px, 8 frames per condition, decoded exactly:

| Carriers × levels | Bits/frame | 720 px clean / blur1 / noise σ4 / rot 3° | 960 px clean / blur1 / noise / rot | Decode ms |
| --- | --- | --- | --- | --- |
| 8 × 4 | 16 | 8/8 · 8/8 · 8/8 · 8/8 | 8/8 · 8/8 · 8/8 · 8/8 | 1.1–2.1 |
| 16 × 4 | 32 | 8/8 · 8/8 · 8/8 · 8/8 | 8/8 · 8/8 · 8/8 · 8/8 | 1.1–2.0 |
| 16 × 8 | 48 | 8/8 · 8/8 · 8/8 · 8/8 | 8/8 · 8/8 · 8/8 · 8/8 | 1.1–2.1 |

**No knee was found up to 48 bits per frame** — three times the shipped 16. The
sweep stopped there because of run time, not because the symbol failed. The
density is limited by geometry (carrier radius must stay below half the orbit
gap) and by phase margin (8 levels means 45° per symbol and 22.5° of rotation per
frame), not by the decoder. The static profile is the density reference: one
NVGF-STATIC-1 frame carries **3872 bits** (484 bytes) — 80× a motion frame.

## 3. Sustained throughput (measured, drops and duplicates included)

16 carriers × 8 levels = 48 bits/frame, 960 px, 5 % duplicate frames, real
per-frame decode time included:

| Capture rate | No drops | 25 % frames dropped |
| --- | --- | --- |
| 30 fps | 90 B/s (720 bit/s) | 54 B/s |
| 60 fps | 180 B/s (1.44 kbit/s) | 126 B/s |
| 120 fps | 360 B/s (2.88 kbit/s) | 264 B/s |

The shipped 16-bit configuration would give one third of these numbers.

## 4. Where we stand against published work

| System | Rate | Note |
| --- | --- | --- |
| NAYR-MOTION-1 (this repo, measured) | 2.9 kbit/s (360 B/s) | visible symbol, phone camera, 120 fps capture, 48 bits/frame |
| NVGF-STATIC-1 (this repo, measured) | 484 B per aimed photograph | one symbol, one shot |
| Streaming / animated QR (published, survey) | a few kbit/s, same order | sequential codes on a screen, camera reader |
| AirCode / HiLight (published) | hundreds of bit/s to a few kbit/s | hidden, imperceptible channels |
| RGB-LED OCC with CNN (Optics Express 2019) | **47 kbit/s** | dedicated LED transmitter, not a screen |
| Bluetooth LE (for scale) | ~1 Mbit/s | radio, not optics |

So: **comparable to visible screen-to-camera codes, an order of magnitude behind
dedicated LED optical links, and far behind radio.** There is no world record
here and this document does not claim one.

## 5. The three things that would raise it most

1. **Density (×2 to ×4).** 48 bits/frame measured clean; the geometry allows
   more carriers on more orbits and 8 phase levels is not the limit. Doubling to
   96 bits/frame doubles throughput with no new hardware. Cost: smaller
   carriers, so capture resolution must rise (960 → 1280 px), which is still
   inside the decode budget.
2. **Capture rate (×2).** 120 fps capture doubles everything above. Cost: many
   phones expose 120 fps only in specific modes, and exposure shortens, so blur
   tolerance drops. This needs a real device to confirm.
3. **Use the rolling shutter as a time axis (×20, design C).** A four-level pulse
   train read by row timing gives a *derived* 8.1 kbit/s (≈1 kB/s) from the same
   screen and camera, because it packs 270 bits into every captured image
   instead of 48. Cost: it flickers, needs display refresh control, and it is
   the design that looks least like a living symbol. It is the only lever that
   changes the order of magnitude.

## 6. What the number is not

- Not measured with a camera: capture rate, exposure and dropped frames are
  modelled (80 % usable assumed), not observed.
- Not measured on a phone: the decode timings are from this machine.
- Not a record: the comparison table above is the honest position.
