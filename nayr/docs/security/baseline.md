# Security baseline (phase B/C)

What this build does:

* Every frame is validated structurally and by two CRC32C values before its body
  is looked at; the body is then validated as a deterministic CBOR content model
  and checked against a SHA-256 of its payload. Nothing partial is ever
  delivered.
* The CBOR reader rejects non-canonical encodings, tags, floats, indefinite
  lengths, trailing bytes and nesting deeper than the configured limit.
* All lengths are checked against configured limits before any allocation
  (`max_message_bytes`, `max_frames`, `max_fragment_bytes`, `max_image_dim`,
  `max_symbol_cells`, `max_cbor_depth`).
* The PNG reader refuses bit depths, colour types and interlacing it does not
  implement, and refuses images above `max_image_dim` before inflating them.
* A frame that claims compression, encryption or a signature is refused rather
  than delivered unverified.
* Random-garbage and mutation tests run over the frame and content parsers
  (`tests/nayr-tests/tests/security.rs`).

What this build does **not** do yet (phase F):

* No encryption, no authentication, no key management. A static frame is not
  confidential: turning data into a complex image is not encryption.
* No replay protection beyond duplicate-frame detection within a message.

Local-first: encoding, rendering and decoding never touch the network and never
require an account (spec §2.7, §2.8, §11.3).
