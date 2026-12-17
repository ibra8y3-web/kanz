# Wire format quick reference

See `NAYR-1.md` for the normative text. This file is the one-page summary an
implementer keeps open.

```
magic  "NAYR"           4 bytes
major  1                1 byte
minor  0                1 byte
hlen   48 (big-endian)  2 bytes
type   1..13            1 byte
flags  bit field        1 byte
rsvd   0                2 bytes
sid    16 bytes
seq    u32 big-endian
fidx   u16 big-endian
fcnt   u16 big-endian
flen   u32 big-endian   body bytes in this frame
tlen   u32 big-endian   body bytes of the whole message
hcrc   u32 big-endian   CRC32C over the first 44 bytes
body   flen bytes
fcrc   u32 big-endian   CRC32C over header + body
```

Single-frame message: `fidx=0`, `fcnt=1`, `flen == tlen`.
