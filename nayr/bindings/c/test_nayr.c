/*
 * C binding test: every function of the C ABI, driven by the shared vectors
 * that the Rust engine generated (bindings/vectors/nayr_vectors.h).
 *
 * Build and run:  ./build.sh
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "nayr.h"
#include "nayr_vectors.h"

static int failures = 0;

static void check(int ok, const char *what) {
    if (!ok) {
        printf("  FAIL %s (%s)\n", what, nayr_last_error());
        failures++;
    }
}

static size_t unhex(const char *hex, uint8_t *out, size_t cap) {
    size_t n = strlen(hex) / 2;
    if (n > cap) return 0;
    for (size_t i = 0; i < n; i++) {
        unsigned v = 0;
        sscanf(hex + 2 * i, "%2x", &v);
        out[i] = (uint8_t)v;
    }
    return n;
}

static void tohex(const uint8_t *b, size_t n, char *out) {
    for (size_t i = 0; i < n; i++) sprintf(out + 2 * i, "%02x", b[i]);
    out[2 * n] = 0;
}

int main(void) {
    printf("NAYR C binding test\n");
    printf("  abi=%u  version=%s\n", nayr_abi_version(), nayr_version_string());
    if (nayr_abi_version() != NAYR_ABI_VERSION) {
        printf("  FAIL abi version mismatch\n");
        return 1;
    }

    printf("  engines:");
    for (uint32_t i = 0; i < nayr_engine_count(); i++) printf(" %s", nayr_engine_name(i));
    printf("\n  max text payload: %u bytes\n", nayr_max_text_bytes());

    uint8_t frame[2048], payload[4096], seq[8192], px[1024 * 1024];
    char hexbuf[4096];

    for (unsigned i = 0; i < NAYR_VECTOR_COUNT; i++) {
        const nayr_vector *v = &NAYR_VECTORS[i];
        uint8_t text[2048];
        size_t text_len = unhex(v->text_hex, text, sizeof text);
        size_t want_frame = unhex(v->frame_hex, frame, sizeof frame);
        (void)want_frame;

        /* 1. encode must reproduce the vector byte for byte */
        size_t frame_len = 0, out_len = 0;
        int rc = nayr_encode_text(text, text_len, frame, sizeof frame, &frame_len);
        check(rc == 0, "encode_text");
        if (rc == 0) {
            tohex(frame, frame_len, hexbuf);
            check(strcmp(hexbuf, v->frame_hex) == 0, "encode_text matches the shared vector");
        }

        /* 2. decode must give the text back */
        rc = nayr_decode_frame(frame, frame_len, payload, sizeof payload, &out_len);
        check(rc == 0 && out_len == text_len && memcmp(payload, text, text_len) == 0,
              "decode_frame returns the original text");

        /* 3. a corrupted frame must be refused */
        uint8_t bad[2048];
        memcpy(bad, frame, frame_len);
        bad[frame_len - 3] ^= 0x40;
        rc = nayr_decode_frame(bad, frame_len, payload, sizeof payload, &out_len);
        check(rc != 0, "corrupted frame is refused");

        /* 4. sequence encode/decode */
        uint32_t count = 0;
        size_t seq_len = 0;
        rc = nayr_encode_sequence(text, text_len, seq, sizeof seq, &seq_len, &count);
        check(rc == 0, "encode_sequence");
        if (rc == 0) {
            tohex(seq, seq_len, hexbuf);
            check(strcmp(hexbuf, v->seq_hex) == 0, "encode_sequence matches the shared vector");
            check(count == v->seq_count, "frame count matches the vector");
        }
        rc = nayr_decode_sequence(seq, seq_len, count, payload, sizeof payload, &out_len);
        check(rc == 0 && out_len == text_len && memcmp(payload, text, text_len) == 0,
              "decode_sequence reassembles the text");
    }

    /* 5. optical path: render to pixels and decode the pixels back */
    {
        size_t frame_len = 0;
        const char *msg = "NAYR optical roundtrip in C";
        int rc = nayr_encode_text((const uint8_t *)msg, strlen(msg), frame, sizeof frame, &frame_len);
        check(rc == 0, "encode for optical test");
        uint32_t w = 0, h = 0;
        size_t px_len = 0;
        rc = nayr_render_gray(frame, frame_len, 640, px, sizeof px, &w, &h, &px_len);
        check(rc == 0 && w > 0 && h > 0 && px_len == (size_t)w * h, "render_gray");
        uint8_t back[2048];
        size_t back_len = 0;
        rc = nayr_decode_gray(px, w, h, back, sizeof back, &back_len);
        check(rc == 0 && back_len == frame_len && memcmp(back, frame, frame_len) == 0,
              "decode_gray recovers the same frame");

        uint8_t rt[256];
        size_t rt_len = 0;
        rc = nayr_optical_roundtrip("NAYR optical roundtrip in C", rt, sizeof rt, &rt_len);
        check(rc == 0 && rt_len == strlen(msg) && memcmp(rt, msg, rt_len) == 0,
              "nayr_optical_roundtrip");
        printf("  optical frame: %ux%u px, %zu bytes\n", w, h, frame_len);
    }

    /* 6. buffer-size discovery */
    {
        size_t need = 0;
        int rc = nayr_encode_text((const uint8_t *)"abc", 3, NULL, 0, &need);
        check(rc == NAYR_LIMIT_EXCEEDED && need > 0, "buffer size is reported, not overflowed");
    }

    /* 7. engine self-test */
    int rc = nayr_selftest();
    check(rc == 0, "nayr_selftest");
    printf("  selftest: %u checks, rc=%d\n", nayr_selftest_checks(), rc);

    if (failures == 0) printf("C BINDING OK\n");
    else printf("C BINDING FAILED (%d)\n", failures);
    return failures == 0 ? 0 : 1;
}
