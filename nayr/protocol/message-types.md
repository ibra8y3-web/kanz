# Message types

| Code | Name | Body | Implemented in |
| --- | --- | --- | --- |
| 1 | HELLO | control | phase F |
| 2 | HELLO_ACK | control | phase F |
| 3 | CAPABILITIES | control | phase F |
| 4 | INIT | content model | phase D |
| 5 | DATA | content model | **phase C (this build)** |
| 6 | ACK | control | phase F |
| 7 | NACK | control | phase F |
| 8 | RETRY | control | phase F |
| 9 | VERIFY | content model | phase F |
| 10 | COMPLETE | control | phase F |
| 11 | CANCEL | control | phase F |
| 12 | ERROR | control | phase C (error reporting) |
| 13 | CLOSE | control | phase F |

Control bodies are defined when their phase is implemented; until then a
receiver answers `NOT_IMPLEMENTED`. Nothing in the wire format changes when they
are added.
