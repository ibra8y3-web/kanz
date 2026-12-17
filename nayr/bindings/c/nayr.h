/*
 * NAYR C ABI, version 1.
 *
 * One flat surface over the NAYR engines: text <-> frame bytes, frame bytes
 * <-> grayscale image, multi-frame sequences, and a self-test. Every function
 * returns 0 on success or a NAYR error code (see protocol/error-codes.md);
 * nayr_last_error() gives the message for the last failure on this thread.
 *
 * Buffer convention: pass out == NULL or out_cap too small to learn the needed
 * size in *out_len (the call returns NAYR_LIMIT_EXCEEDED), then call again with
 * a large enough buffer. Nothing is written past out_cap, ever.
 */
#ifndef NAYR_H
#define NAYR_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define NAYR_ABI_VERSION 1u
#define NAYR_OK 0
#define NAYR_LIMIT_EXCEEDED 1005
#define NAYR_INVALID_ARGUMENT 1006

/* Build and ABI identity. */
uint32_t    nayr_abi_version(void);
const char *nayr_version_string(void);

/* The engines compiled into this library, in load order. */
uint32_t    nayr_engine_count(void);
const char *nayr_engine_name(uint32_t index);

/* Message for the last error on this thread (never NULL). */
const char *nayr_last_error(void);

/* Largest text payload one frame of the default profile can carry. */
uint32_t    nayr_max_text_bytes(void);

/* UTF-8 text -> one NAYR/1 frame (header + body + frame CRC). */
int nayr_encode_text(const uint8_t *text, size_t text_len,
                     uint8_t *out, size_t out_cap, size_t *out_len);

/* One NAYR/1 frame -> verified payload bytes. Rejects corruption and tampering. */
int nayr_decode_frame(const uint8_t *frame, size_t frame_len,
                      uint8_t *out, size_t out_cap, size_t *out_len);

/* UTF-8 text -> every frame it needs, each prefixed with a u32 BE length. */
int nayr_encode_sequence(const uint8_t *text, size_t text_len,
                         uint8_t *out, size_t out_cap, size_t *out_len,
                         uint32_t *out_frames);

/* Length-prefixed sequence -> reassembled payload. Missing frames are an error. */
int nayr_decode_sequence(const uint8_t *buf, size_t buf_len, uint32_t frame_count,
                         uint8_t *out, size_t out_cap, size_t *out_len);

/* Frame bytes -> 8-bit grayscale image, row major. */
int nayr_render_gray(const uint8_t *frame, size_t frame_len, uint32_t width,
                     uint8_t *out_px, size_t out_cap,
                     uint32_t *out_w, uint32_t *out_h, size_t *out_len);

/* 8-bit grayscale image -> frame bytes (the full optical decode path). */
int nayr_decode_gray(const uint8_t *px, uint32_t width, uint32_t height,
                     uint8_t *out, size_t out_cap, size_t *out_len);

/* text -> frame -> image -> frame -> text, inside this library. */
int nayr_optical_roundtrip(const char *text, uint8_t *out, size_t out_cap, size_t *out_len);

/* Engine self-test: 0 when every check passes. */
int      nayr_selftest(void);
uint32_t nayr_selftest_checks(void);

#ifdef __cplusplus
}
#endif
#endif /* NAYR_H */
