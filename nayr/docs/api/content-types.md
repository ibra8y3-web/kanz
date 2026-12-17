# What a NAYR symbol carries

A NAYR payload is **bytes**, always, with a declared content type and an
optional label. Text is one content type among several — a convenience, not the
format. The engine never interprets the bytes; it verifies them and hands them
over with their type and label so the receiving application knows what to do.

NAYR is an independent symbol format. **Nothing in the format, the engines, the
SDK or the apps uses, wraps, decodes or depends on QR Code, barcode, Data Matrix,
Aztec, PDF417 or any other symbology**, and no reader for those is bundled or
required. NAYR has its own frame layout, its own optical profile (NVGF-STATIC-1),
its own error model and its own error codes.

## Content types

| Code | Name | Body | Typical use |
| --- | --- | --- | --- |
| 1 | `text` | UTF-8 text | a note, a message |
| 2 | `binary` | any bytes | a small file, a key, a token |
| 3 | `json` | UTF-8 JSON object or array (validated) | structured data |
| 4 | `file` | any bytes plus a label naming the file | a document fragment |
| 5 | `uri` | UTF-8 URI/URL | a link |
| 6 | `vcard` | UTF-8 vCard 3.0/4.0 | a contact card |
| 7 | `ticket` | UTF-8, schema chosen by the application | a pass or ticket |

The label is free UTF-8 (for example "Boarding pass" or "بطاقة أحمد"), up to 64
bytes, and is optional. It is not interpreted by the engine and is not covered by
the content hash (it is part of the signed model, so tampering with it breaks the
frame CRC).

## Size limits per profile

| Profile | One symbol / one frame | Notes |
| --- | --- | --- |
| `NVGF-STATIC-1` (one symbol) | 380 bytes of payload | measured: 484-byte frame, 380 bytes is the largest payload that fits (`nayr_max_text_bytes`) |
| Sequence (same profile) | 1 MiB assembled (4096 frames) | limited by `Limits::max_message_bytes` = 1 MiB; each frame carries 380 bytes |
| `NAYR-MOTION-1` (draft, in progress) | 2 bytes per frame | 8 carriers × 2 bits; a stream, not a still |

The model overhead is fixed: 48-byte frame header, content-type/version/
length/hash fields and the frame CRC. That is why a 484-byte frame carries 380
bytes of payload rather than 484.

## The one call an application needs

```rust
// Rust
let enc = nayr_create_encoder(default_profile())?;
let symbol = nayr_encode_payload(&enc, &Payload::vcard(card).with_label("بطاقة"))?;
let png = nayr_render_png(&enc, &symbol, 1024)?;      // put it on a ticket, a receipt, a screen
let back = nayr_decode_payload(&frame_bytes)?;        // content_type, label, data
```

```c
/* C */
uint8_t frame[1024]; size_t frame_len = 0;
nayr_encode_bytes(NAYR_CONTENT_VCARD, label, label_len, card, card_len,
                  frame, sizeof frame, &frame_len);
uint8_t data[1024]; size_t data_len = 0; uint32_t type = 0;
uint8_t lbl[64]; size_t lbl_len = 0;
nayr_decode_payload(frame, frame_len, data, sizeof data, &data_len,
                    &type, lbl, sizeof lbl, &lbl_len);
```

```kotlin
// Kotlin (Android and JVM)
val frame = Nayr.encodePayload(Nayr.ContentType.VCard, "بطاقة", card.toByteArray())
val p = Nayr.decodePayload(frame)   // p.type, p.label, p.data
```

```js
// JavaScript / TypeScript
const frame = nayr.encodePayload(6, 'بطاقة', new TextEncoder().encode(card));
const p = nayr.decodePayload(frame);   // { type: 6, label: 'بطاقة', data: Uint8Array }
```

## What the receiving app gets

Decoding returns three things and nothing else: the bytes, the declared content
type, and the label if the sender attached one. The app decides how to present
it — open the link, save the contact, render the ticket, write the file. NAYR
does not execute, open or evaluate payloads; a decoder that hands a URI to a
browser is making that decision itself.
