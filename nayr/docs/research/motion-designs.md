# Three motion-based symbol designs

The static engine (NVGF-STATIC-1, one frame = 484 bytes) stays in the repository
as the working baseline. This document designs symbols that carry information
through **motion and changing geometry**, as requested. Each design is a
different mechanism, not a restyling of the same idea.

Notation: `f_c` camera capture rate, `T_f = 1/f_c` frame period, `N_u` usable
frames per second after losses, `C` payload bits per frame, throughput
`R = N_u × C`.

Measured constraint used by all three (this machine, single thread,
`benchmarks/reports/motion-budget.csv`): one decode of a rendered frame costs
**18.4 ms at 480–640 px, 18.9 ms at 960 px, 20.9 ms at 1280 px, 23.6 ms at
1600 px**; render costs 0.2–1.5 ms. A 30 fps stream gives 33 ms per frame, so a
design is feasible at 30 fps only while its image stays at or below ~1280 px.
60 fps (16.7 ms) is **not** reachable with the current single-threaded decoder
at any size we measured.

---

## Design A — Orbital phase carriers (frequency / phase domain)

**Mechanism.** The symbol is a set of bright carriers, each on its own circular
orbit, all rotating at the same angular velocity but each at a different radius.
Information is carried by *where each carrier is* relative to where it should be:
a phase offset of 0°, 90°, 180° or 270° per carrier per frame, i.e. 2 bits per
carrier. The carriers never stop moving, so the symbol is never static.

**Bit mapping.** Carrier *i* (i = 0…11) has radius `r_i = 0.14 + 0.025·i` of the
half-width and an expected angle `θ_i(t) = θ_i(0) + ω·t`, `ω = 2π/8` frames (one
revolution per 8 frames). The encoder emits the carrier at
`θ_i(t) + d·90°`, where `d ∈ {0,1,2,3}` is the 2-bit symbol for that carrier.
Payload per frame: 12 carriers × 2 bits = **24 bits**.

**Encoder output per frame.** One square canvas (logical 1024×1024): dark
background, 12 round carriers at their offset angles, a morphing outline (see
Design B) carrying 4 sync bits, and a fixed centre anchor for orientation. Each
frame is independent except for the phase reference, which is defined by the
previous frame — so the decoder works differentially.

**How the camera recovers bits.** (1) Outline → homography, rectification.
(2) Blob detection near each expected ring radius; assignment by radius, which
is unique per carrier, so no data association ambiguity. (3) Angular position
per carrier, unwrapped against the previous frame. (4) Differential phase
`Δθ_i = θ_i(t) − θ_i(t−1) − ω` quantised to the four levels. (5) The outline's
keyframe index gives the frame number modulo 16, so dropped frames are detected
rather than silently shifting every carrier by one symbol.

**Capacity.** At 30 fps with 80 % usable captures (`N_u = 24`): 24 × 24 =
**576 bit/s = 72 B/s** for the payload, plus 96 bit/s of sync. A 10-second stare
moves 720 bytes — one and a half static frames.

**Error detection and correction.** Per frame: 8-bit CRC over the 24 payload
bits, carried in the following frame's low bits (interleaved). Across frames:
Reed–Solomon RS(255,223) over the byte stream, with a frame whose CRC fails
treated as an erasure (its byte position is known from the frame index). Losing
one frame therefore costs one erasure, not a re-send of the message.

**Failure modes.** Motion blur longer than ~1/4 of the inter-carrier angle gap;
exposure long enough to fuse two consecutive frames (the differential reference
disappears); rolling shutter skewing the ring into an ellipse (rectified by the
outline, but only up to ~15° of skew); camera auto-exposure pumping between
frames (differential phase survives gain changes, but not a black-level shift
that clips a carrier); carriers occluded by a finger or reflection; and a
hand-held phone at arm's length where 12 small carriers fall below 3–4 px.

---

## Design B — Morphing path topology (geometry / topology domain)

**Mechanism.** A single continuous closed stroke whose *shape* is the symbol. A
dictionary of 32 outline templates, topologically distinct (different numbers
and positions of lobes), is the alphabet; between two consecutive templates the
stroke *morphs*, and the interpolation fraction carries a further 2 bits. The
information lives in curvature and topology, not in dots.

**Bit mapping.** 5 bits select the template pair (16 pairs, i.e. 4 bits used for
payload and 1 for parity), 2 bits select the morph fraction (0, ¼, ½, ¾), and
1 bit is a differential "direction" flag (morphing forward or backward through
the pair). Payload: **6 bits/frame**; the remaining 2 bits are sync/parity.

**Encoder output per frame.** The interpolated closed cubic spline (12 control
points), drawn as a 6–10 px stroke, plus a small fixed anchor. No carriers, no
grid: one moving line.

**How the camera recovers bits.** (1) Threshold and skeletonise the stroke.
(2) Resample to 128 arc-length points, compute a curvature signature.
(3) Match the signature against the 32 templates by shape context; the best two
candidates give the pair. (4) The measured interpolation fraction between the two
gives the 2 bits. (5) The direction flag comes from the sign of the change
between consecutive frames.

**Capacity.** 6 bits × 24 fps = **144 bit/s = 18 B/s**. The lowest of the three,
and deliberately so: topology survives blur and low light far better than small
features.

**Error detection and correction.** Parity bit per frame; the template match
returns a confidence (best/second-best score ratio) which acts as a soft
erasure. RS(255,223) across frames as in Design A. Because the alphabet is a
dictionary, a mis-decode is *detected* whenever the second-best match is close,
rather than producing silent wrong bits.

**Failure modes.** Two templates that look alike after a 20° rotation; stroke
break-up from glare (skeleton splits, curvature signature corrupts); very high
morph speed where the interpolation fraction between frames exceeds ¼ and the
decoder cannot tell which pair is current; and heavy perspective, which changes
the curvature signature unless the outline is rectified first.

---

## Design C — Rolling-shutter luminance bands (time domain)

**Mechanism.** Not a spatial pattern at all: the whole panel emits a temporal
pulse train, and the camera's *rolling shutter* converts time into rows. Each
row is exposed at a slightly different instant, so one photograph contains a
slice of the pulse train. Bits live in the pulse levels.

**Bit mapping.** 4 luminance levels (2 bits per band). The panel is divided into
K horizontal bands of 8 rows each; band *k* is driven with level `L(t_k)` where
`t_k` is the row's readout time. Payload per image: `K × 2` bits.

**Encoder output per frame.** A full-screen field of K bands, each at one of four
luminances, refreshed at the symbol rate (e.g. 240 Hz), synchronised so that a
known preamble band appears at the top of every captured image.

**How the camera recovers bits.** (1) Detect the preamble band (fixed luminance
pattern) → row-to-time mapping. (2) Sample the mean luminance per band.
(3) Quantise to 4 levels with a per-image adaptive threshold. (4) Differential
decode against the previous image's tail bands to close the timing loop.

**Capacity.** 1080 rows / 8 = 135 bands × 2 bits = **270 bits per captured
image**; at 30 fps that is **8100 bit/s = 1012 B/s** — about 2.6 static frames
per second. This is by far the highest, and it is also the most fragile.

**Error detection and correction.** CRC-16 per captured image, plus the preamble
as a known-good reference; a mis-timed row block shows up as a systematic
gradient and is treated as an erasure of that block.

**Failure modes.** Visible flicker (four luminance levels at 240 Hz is at the
edge of what people tolerate, and PWM dimming on the panel destroys the levels);
rolling-shutter readout slower than the symbol period (symbols smear); motion
blur mixing rows; ambient light dominating the panel; and — decisive for us —
it needs control of the display's refresh and gamma, which a web page and a
standard Android view do not reliably give. It also cannot be "living geometry";
it is a flashing rectangle.

---

## Side-by-side

| | A orbital carriers | B morphing topology | C rolling-shutter bands |
| --- | --- | --- | --- |
| Domain | phase / velocity | topology / curvature | time / row timing |
| Payload per frame | 24 bits | 6 bits | 270 bits |
| Throughput at 24 usable fps | 576 bit/s | 144 bit/s | 8100 bit/s |
| Decoder cost budget | fits 30 fps ≤ 1280 px | fits 30 fps ≤ 1600 px | needs sub-frame timing |
| Robust to blur | medium | high | very low |
| Robust to low light | medium | high | medium |
| Looks like "a living symbol" | yes | yes (best) | no (a flickering field) |
| Needs display refresh control | no | no | yes |
| New engineering risk | tracking + phase unwrap | template dictionary + spline match | display timing, flicker |

The three are genuinely different: A puts bits in *when/where a thing is along a
known path*, B puts bits in *what shape the path is*, C puts bits in *when the
panel was bright*.
