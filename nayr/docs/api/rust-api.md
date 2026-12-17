# Rust SDK API (phase C)

Entry points live in `nayr-sdk` and follow spec §14.1.

```rust
nayr_initialize(CoreConfig) -> Result<()>      // optional; pure functions work without it
nayr_shutdown() -> Result<()>
nayr_get_version() -> (&str, &str, ProtocolVersion)
nayr_get_capabilities() -> Capabilities        // honest: false = not implemented
nayr_get_last_error() -> Option<NayrError>

nayr_create_encoder(StaticProfile) -> Result<Encoder>
nayr_create_decoder(StaticProfile) -> Result<Decoder>

nayr_encode(&Encoder, ContentType, &[u8]) -> Result<EncodedMessage>
nayr_encode_text(&Encoder, &str) -> Result<EncodedMessage>
nayr_encode_frame(&Encoder, &ContentModel, session_id, sequence) -> Result<EncodedMessage>
nayr_max_payload(&Encoder, ContentType) -> Result<usize>   // measured, not estimated

nayr_render(&Encoder, &EncodedMessage, target_px) -> Result<Canvas>
nayr_render_png(&Encoder, &EncodedMessage, target_px) -> Result<Vec<u8>>

nayr_detect_frame(&Canvas) -> Result<Detection>
nayr_decode_frame(&Decoder, &Canvas) -> Result<DecodedMessage>
nayr_decode_frame_png(&Decoder, &[u8]) -> Result<DecodedMessage>

nayr_validate_frame(&[u8]) -> Result<FrameHeader>
nayr_validate_message(&[u8]) -> Result<ContentModel>

// declared, not implemented (returns NOT_IMPLEMENTED with the phase that delivers it)
nayr_decode_sequence(&[Canvas])   // phase D
nayr_recover(&[u8])               // phase D
nayr_create_session / nayr_session_accept / nayr_session_send / nayr_session_close  // phase F
```

`DecodedMessage` carries the verified `ContentModel`, a safe `ContentPreview`
(type, length, SHA-256, first 120 characters), the visual header, the chosen
rotation, how many bytes the error-correction layer repaired, and the mean
symbol margin (a confidence measure for capture quality feedback).

`Encoder` and `Decoder` are plain values: no global state, no threads, no
network. Memory is owned by Rust; nothing is handed across an FFI boundary in
this build (the C ABI is phase G).
