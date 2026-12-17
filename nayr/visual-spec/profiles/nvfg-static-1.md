# Profile NVGF-STATIC-1

Implemented and tested profile. Any change to these numbers requires a new
profile version.

| Parameter | Value |
| --- | --- |
| profile id | 1 |
| profile version | 1 |
| payload grid | 32 x 29 cells |
| code area | 38 x 38 cells (square) |
| canvas with quiet zone | 42 x 42 cells |
| bits per cell | 5 (16-position constellation + radius bit) |
| symbol cells | 928 |
| payload bytes | 580 |
| Reed-Solomon | 4 blocks, 22 parity bytes each, GF(256) poly 0x11D |
| block layout | 123 data + 22 parity = 145 bytes per block |
| data area | 492 bytes |
| container header | 8 bytes |
| NAYR frame capacity | 484 bytes |
| largest text payload | 380 bytes (measured, `nayr_max_payload`) |
| interleave seed | 0x4E41595200000001 |
| minimum render width | 512 px (>= 12 px per cell) |
| verified render range | 256 px .. 2048 px |

Correction budget: 11 byte errors per block, 44 per frame, which corresponds to
about 2% of the code area being destroyed (measured: 1% of the image area is
repaired, 2% exceeds the budget). Increasing `rs_parity` buys damage tolerance
and costs payload capacity; the parameter is a profile decision, not a protocol
change.
