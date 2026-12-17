# NAYR/1 — Wire Protocol Specification

Version 1.0 (protocol major 1, minor 0). Normative for every NAYR implementation.

خلاصة عربية: يحدد هذا الملف صيغة الإطار الثنائي في NAYR/1: ترويسة ثابتة 48 بايت، ثم جسم الرسالة، ثم تحقق CRC32C. كل الحقول الرقمية متعددة البايتات بترتيب Big-endian. لا يعتمد البروتوكول على التمثيل البصري، وطبقة NVGF هي التي تحوّل هذه البايتات إلى صورة.

## 1. Layers

| Layer | Owns | Spec |
| --- | --- | --- |
| Content model | what the bytes mean | §4 below |
| Wire protocol | frame header, CRC, fragmentation | this document |
| NVGF | how a frame becomes an image | `visual-spec/nvfg-overview.md` |

## 2. Frame layout

```
+---------------------------+  offset 0
| header (48 bytes)         |
+---------------------------+  offset 48
| body (fragment_length)    |
+---------------------------+  48 + fragment_length
| frame CRC32C (4 bytes)    |
+---------------------------+  48 + fragment_length + 4
```

## 3. Header fields (48 bytes, big-endian)

| Offset | Size | Field | Rule |
| --- | --- | --- | --- |
| 0 | 4 | Magic | ASCII `NAYR` (`4E 41 59 52`) |
| 4 | 1 | Major version | must equal 1 for this document |
| 5 | 1 | Minor version | peers with a higher minor are still compatible |
| 6 | 2 | Header length | must be 48 |
| 8 | 1 | Message type | §5 |
| 9 | 1 | Flags | §6 |
| 10 | 2 | Reserved | must be 0 |
| 12 | 16 | Session ID | opaque, chosen by the sender |
| 28 | 4 | Sequence | message counter within the session |
| 32 | 2 | Frame index | 0-based |
| 34 | 2 | Frame count | must be > 0 |
| 36 | 4 | Fragment length | body bytes in this frame |
| 40 | 4 | Total message length | body bytes of the whole message before fragmentation |
| 44 | 4 | Header CRC32C | over bytes 0..44 |

`Frame CRC32C` covers the 48 header bytes plus the body.

CRC32C is the Castagnoli polynomial (`0x1EDC6F41`, reflected `0x82F63B78`),
init `0xFFFFFFFF`, final xor `0xFFFFFFFF`. Check value: `crc32c("123456789") =
0xE3069283`. CRC is error detection only: it is not encryption and proves
nothing about who wrote the bytes.

## 4. Content model

The body of a `DATA`, `INIT` or `VERIFY` message is a deterministic CBOR map
(RFC 8949 §4.2 core deterministic encoding):

| Key | Field | Type | Value |
| --- | --- | --- | --- |
| 1 | content type | uint | 1 text, 2 binary, 3 JSON, 4 file |
| 2 | model version | uint | 1 |
| 3 | compression | uint | 0 = none (only 0 implemented) |
| 4 | protection | uint | 0 = none (only 0 implemented) |
| 5 | payload length | uint | bytes in key 6 |
| 6 | payload | bytes | the content |
| 7 | SHA-256 | bytes | 32-byte digest of key 6 |

Rules: map keys ascending; integers minimally encoded; no tags, floats or
indefinite lengths; a decoder must reject any body that does not re-encode to
the exact bytes it arrived as, and must reject a body whose SHA-256 does not
match. JSON is never the binary transport.

## 5. Message types

| Code | Name | Purpose |
| --- | --- | --- |
| 1 | HELLO | open session negotiation |
| 2 | HELLO_ACK | accept session |
| 3 | CAPABILITIES | exchange capabilities |
| 4 | INIT | start a transfer |
| 5 | DATA | carry content |
| 6 | ACK | acknowledge |
| 7 | NACK | report missing or damaged data |
| 8 | RETRY | request retransmission |
| 9 | VERIFY | verify content integrity |
| 10 | COMPLETE | finish a transfer |
| 11 | CANCEL | cancel |
| 12 | ERROR | report an error |
| 13 | CLOSE | close the session |

Phase C implements `DATA` end to end. The other types are defined so that
phases D and F do not change the wire format; a receiver that does not implement
them answers with `NOT_IMPLEMENTED` rather than guessing.

## 6. Flags

| Bit | Mask | Meaning |
| --- | --- | --- |
| 0 | 0x01 | FINAL — last message of the transfer |
| 1 | 0x02 | COMPRESSED — not implemented in this build |
| 2 | 0x04 | ENCRYPTED — not implemented in this build |
| 3 | 0x08 | SIGNED — not implemented in this build |
| 4 | 0x10 | ACK_REQUESTED |
| 5..7 | 0xE0 | reserved, must be 0 |

A frame that claims a feature the receiver does not implement is rejected; its
content is never delivered.

## 7. Frame rules

1. Frame count > 0.
2. Frame index < frame count.
3. A single-frame message has index 0, count 1, and `fragment_length ==
   total_message_length`.
4. `total_message_length >= fragment_length`.
5. All frames of a message share session ID, sequence and message type.
6. Frames may arrive in any order; duplicates are detected and never delivered
   twice.
7. A message is only produced when every frame is present and the sum of the
   fragments equals `total_message_length`.
8. A frame with trailing bytes after the declared body is rejected.
9. Lengths above the configured limits are rejected before any allocation.

## 8. Validation order

A conforming receiver checks, in this order, so the reported error code is
deterministic: magic → header length → message type → major version → reserved
field → flags → frame count → frame index → fragment length → total length →
single-frame rule → header CRC → frame CRC. See `protocol/error-codes.md`.

## 9. Test vectors

`visual-spec/test-vectors/protocol-vectors.json` holds the canonical vectors.
Regenerate or verify them with `cargo run -p protocol-validator -- --check
visual-spec/test-vectors`.

## 10. Versioning

* Major bump: incompatible change to this document.
* Minor bump: additive, compatible.
* An unknown major version is rejected (`UNSUPPORTED_VERSION`), never
  interpreted optimistically.
