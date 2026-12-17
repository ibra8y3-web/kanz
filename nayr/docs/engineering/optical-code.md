# NAYR-OPTICAL-1 — the optical code

The static carrier. Four independent curved paths around a solid centre anchor,
two asymmetric reference marks on the outside, black ink on white paper. No
corners, no finder squares, no square grid, and no part of another symbology.

Crate: `crates/nayr-optical`. Renderer, detector and framing live in one file
because they must agree on one geometry.

## What carries the data

Each of the four paths is a closed curve at its own radius. Along the curve the
data is written as **radial level**: each symbol picks one of four offsets, so a
symbol carries two bits, and a symbol is held for three angular positions. The
levels are joined by a Catmull-Rom spline, which passes exactly through the
chosen level at each symbol start, so a path is one continuous curve whose
length and direction change with the data.

Holding a symbol for three positions is what keeps the shape calm: the curve
cannot reverse on every step, so at full capacity the code reads as four flowing
waves rather than a sawtooth. It costs capacity, and that cost is measured
rather than assumed:

| Variant | Positions / run | Levels | Raw bits | Payload |
| --- | --- | --- | --- | --- |
| **shipped** | 192 / 3 | 4 | 512 | **60 bytes** |
| `dense()` | 160 / 2 | 4 | 640 | 76 bytes |
| `one_bit()` | 192 / 3 | 2 | 256 | 28 bytes |

The shipped geometry:

| Property | Value |
| --- | --- |
| Paths | 4, radii 0.235 / 0.285 / 0.335 / 0.385 of the image side |
| Positions per path | 192, in symbols of 3 |
| Level offsets | −0.0080, −0.0027, +0.0027, +0.0080 |
| Path thickness | 0.016 |
| Centre anchor | solid disc, radius 0.042 |
| Index mark | 9° wide, 0.415 to 0.480 out |
| Counterweight | 3.5° wide, 0.415 to 0.445 out |
| Framing | 4 bits version, 11 bits length, 16 bits CRC-16/CCITT |

Unused positions are filled with a scramble of the payload seeded by its own
CRC, so a short code is as rich as a full one and the filler changes with the
data. The decoder ignores everything past the declared length.

## How it is found

1. **Anchor.** The solid disc at the centre is the only ink in the middle of the
   design. The detector takes the ink blob nearest the middle of the image and
   uses its centroid as the centre. A symmetric disc has an exact centroid, so
   the centre is not estimated from the whole pattern.
2. **Orientation.** The outer ring holds two marks that differ in both thickness
   and width: the index mark (9° wide, reaching 0.478 out) and the counterweight
   (3.5° wide, stopping at 0.436). The thick one is the index; its angle is the
   reference every position is measured from.
3. **Scale.** The far edge of the index mark is a designed distance, so
   `scale = index_reach / 0.478` needs no statistics and no calibration.
4. **Data.** For each path and position the detector measures where the ink
   actually sits inside a radial window, then takes the nearest of the four
   designed levels. A position with no ink in its window is an error, never a
   silent zero.
5. **Framing.** Version, length and CRC-16 are checked. A wrong CRC is reported
   as a CRC mismatch, not returned as data.

## Measured

Release build, 20 runs, median, this machine:

| Image size | Decode | Render |
| --- | --- | --- |
| 768 px | 2.24 ms | 115 ms |
| 1024 px | 3.45 ms | 205 ms |
| 1536 px | 6.52 ms | 457 ms |
| 2048 px | 10.22 ms | 810 ms |

Render is a one-off cost (drawing the mark); decode is the number that matters
when reading. Both come from `cargo run --release -p nayr-optical --example bench`.

## What the tests prove

`cargo test -p nayr-optical` runs ten tests against synthetic images:

- capacity is pinned at 512 bits / 60 bytes for the shipped code, 640 / 76 for
  `dense()` and 256 / 28 for `one_bit()`
- round trip at 1024, 1536 and 2048 px
- round trip for payloads of 0, 1, 7, 40 and 60 bytes
- round trip for all three variants
- a payload one byte over capacity is refused (61 bytes)
- rotation of −15, −10, −5, 5, 10, 15, 30, 90 and 180 degrees
- scale 896 and 1280 px
- 3×3 blur; noise with σ 20; blur and noise together
- ink printed at grey 60 instead of black
- a blank image is reported as "no code found", not decoded
- a flipped bit in the payload is caught by the CRC

## What is not proven yet

- Only synthetic renders have been decoded. No photograph, print, camera or
  screen capture has been tested, and there is no device in this environment to
  try one.
- Perspective and keystone are not handled; the detector assumes the mark is
  square to the sensor and centred in the frame.
- Ink on paper is assumed dark on light. An inverted code is not read.
- Below 768 px at full capacity the marks get close to the sampling window; the
  shipped size is 1024 px.
- The detector needs the whole mark inside the frame, including the outer
  reference marks.
