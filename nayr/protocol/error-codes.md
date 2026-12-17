# NAYR error codes

Stable numeric codes; never renumbered. Groups: 1xxx core, 2xxx wire, 3xxx data,
4xxx optical, 5xxx recovery, 9xxx declared-but-not-implemented.

| Code | Name | Raised when |
| --- | --- | --- |
| 1000 | NOT_INITIALIZED | engine used before initialisation where required |
| 1001 | ALREADY_INITIALIZED | `nayr_initialize` called twice |
| 1002 | INVALID_CONFIG | limits or profile parameters out of range |
| 1003 | UNSUPPORTED_VERSION | protocol or content-model major version unknown |
| 1004 | UNSUPPORTED_PROFILE | profile id not in the registry |
| 1005 | LIMIT_EXCEEDED | data does not fit the profile |
| 1006 | INVALID_ARGUMENT | caller error |
| 2000 | BAD_MAGIC | header does not start with `NAYR` |
| 2001 | BAD_HEADER_LENGTH | header length field is not 48 |
| 2002 | BAD_RESERVED_FIELD | reserved header field or flag bits are not zero |
| 2003 | HEADER_CRC_MISMATCH | header CRC32C does not match |
| 2004 | FRAME_CRC_MISMATCH | frame CRC32C does not match |
| 2005 | INVALID_FRAME_COUNT | frame count is 0, above the limit, or changed mid-message |
| 2006 | FRAME_INDEX_OUT_OF_RANGE | frame index >= frame count |
| 2007 | FRAGMENT_LENGTH_MISMATCH | fragment length disagrees with the bytes present |
| 2008 | MESSAGE_TOO_LARGE | declared message exceeds `max_message_bytes` |
| 2009 | SESSION_MISMATCH | frame belongs to another session |
| 2010 | SEQUENCE_MISMATCH | frame sequence differs from the message |
| 2011 | MISSING_FRAMES | message incomplete; never delivered as content |
| 2012 | TRUNCATED_FRAME | fewer bytes than the header declares |
| 2013 | UNKNOWN_MESSAGE_TYPE | message type not defined in NAYR/1 |
| 2014 | INVALID_TOTAL_LENGTH | total length smaller than a fragment or inconsistent |
| 2015 | MESSAGE_TYPE_MISMATCH | frames of one message disagree on type |
| 3000 | INVALID_CONTENT_MODEL | body is not a well-formed content model |
| 3001 | CBOR_ERROR | CBOR is malformed or not deterministic |
| 3002 | HASH_MISMATCH | payload SHA-256 does not match |
| 3003 | UNSUPPORTED_COMPRESSION | compression mode declared but not implemented |
| 3004 | CONTENT_LENGTH_MISMATCH | declared payload length differs from the payload |
| 3005 | UNSUPPORTED_CONTENT_TYPE | content type not defined |
| 4000 | FRAME_NOT_FOUND | no NAYR frame in the image |
| 4001 | LOW_CONFIDENCE | detection too weak to trust |
| 4003 | SYMBOL_ERROR | symbol layer inconsistent (header, container) |
| 4004 | IMAGE_TOO_SMALL | image cannot contain a frame |
| 4005 | PROFILE_MISMATCH | image declares a different profile |
| 4006 | UNSUPPORTED_IMAGE_FORMAT | PNG variant not supported |
| 4007 | ORIENTATION_UNDETERMINED | orientation markers not readable |
| 4008 | PAYLOAD_REGION_INVALID | payload geometry inconsistent |
| 4009 | IMAGE_TOO_LARGE | image above `max_image_dim` |
| 5000 | ECC_UNCORRECTABLE | more errors than the Reed-Solomon budget |
| 5001 | ECC_INVALID_PARAMETERS | block/parity parameters invalid |
| 9000 | NOT_IMPLEMENTED | feature belongs to a later phase |
