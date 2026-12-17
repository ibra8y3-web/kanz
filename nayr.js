/**
 * NAYR WebAssembly binding.
 *
 * Loads the compiled engine (nayr_ffi.wasm, built from crates/nayr-ffi with
 * `cargo build --target wasm32-unknown-unknown`) and exposes the same flat
 * surface the C and Kotlin bindings use. No JavaScript reimplementation of the
 * protocol: every byte is produced by the Rust engines.
 *
 *   import { Nayr } from './nayr.js';
 *   const nayr = await Nayr.load();
 *   const frame = nayr.encodeText('hello');
 *   const text  = new TextDecoder().decode(nayr.decodeFrame(frame));
 */

const LIMIT_EXCEEDED = 1005;

/** Split the length-prefixed buffer from encodeSequence into its frames. */
export function splitFrames(buffer) {
  const out = [];
  const view = new DataView(buffer.buffer, buffer.byteOffset, buffer.byteLength);
  let off = 0;
  while (off + 4 <= buffer.length) {
    const len = view.getUint32(off, false);
    off += 4;
    out.push(buffer.subarray(off, off + len));
    off += len;
  }
  return out;
}

export class Nayr {
  #x; // wasm exports
  #mem; // cached Uint8Array view, refreshed after growth

  constructor(exports) {
    this.#x = exports;
    this.#mem = null;
  }

  /**
   * Load and instantiate the engine. `source` may be a URL or path (fetched), a
   * Response, or the module bytes themselves (Node: pass the Buffer you read).
   */
  static async load(source = new URL('./nayr_ffi.wasm', import.meta.url)) {
    let bytes;
    if (source instanceof Response) {
      bytes = await source.arrayBuffer();
    } else if (source instanceof ArrayBuffer) {
      bytes = source;
    } else if (ArrayBuffer.isView(source)) {
      bytes = source.buffer.slice(source.byteOffset, source.byteOffset + source.byteLength);
    } else {
      bytes = await (await fetch(source)).arrayBuffer();
    }
    const { instance } = await WebAssembly.instantiate(bytes, {});
    return new Nayr(instance.exports);
  }

  #u8() {
    if (!this.#mem || this.#mem.buffer !== this.#x.memory.buffer) {
      this.#mem = new Uint8Array(this.#x.memory.buffer);
    }
    return this.#mem;
  }

  #cstr(ptr) {
    if (!ptr) return '';
    const mem = this.#u8();
    let end = ptr;
    while (mem[end] !== 0) end++;
    return new TextDecoder().decode(mem.subarray(ptr, end));
  }

  /** Copy bytes into wasm memory; caller must call #free. */
  #in(bytes) {
    const ptr = this.#x.nayr_alloc(bytes.length);
    this.#u8().set(bytes, ptr);
    return ptr;
  }

  #free(ptr, len) {
    if (ptr) this.#x.nayr_free(ptr, len);
  }

  /** Run a function with the (out, out_cap, out_len) convention. */
  #out(call, extra = []) {
    const lenPtr = this.#x.nayr_alloc(8);
    try {
      let rc = call(0, 0, lenPtr, ...extra);
      const need = this.#u8().slice(lenPtr, lenPtr + 4).reduce((a, b, i) => a | (b << (8 * i)), 0);
      if (rc !== 0 && rc !== LIMIT_EXCEEDED) throw new Error(`NAYR error ${rc}: ${this.lastError()}`);
      if (need === 0) return new Uint8Array(0);
      const out = this.#x.nayr_alloc(need);
      try {
        rc = call(out, need, lenPtr, ...extra);
        if (rc !== 0) throw new Error(`NAYR error ${rc}: ${this.lastError()}`);
        return this.#u8().slice(out, out + need);
      } finally {
        this.#free(out, need);
      }
    } finally {
      this.#free(lenPtr, 8);
    }
  }

  get abiVersion() { return this.#x.nayr_abi_version(); }
  get versionString() { return this.#cstr(this.#x.nayr_version_string()); }
  get maxTextBytes() { return this.#x.nayr_max_text_bytes(); }
  lastError() { return this.#cstr(this.#x.nayr_last_error()); }

  /** Engines compiled into this module, in load order. */
  engines() {
    const n = this.#x.nayr_engine_count();
    const names = [];
    for (let i = 0; i < n; i++) names.push(this.#cstr(this.#x.nayr_engine_name(i)));
    return names;
  }

  /**
   * Bytes + content type + optional label -> one NAYR/1 frame.
   * Types: 1 text, 2 binary, 3 json, 4 file, 5 uri, 6 vcard, 7 ticket.
   */
  encodePayload(contentType, label, data) {
    const lbl = label ? new TextEncoder().encode(label) : new Uint8Array(0);
    const lp = lbl.length ? this.#in(lbl) : 0;
    const dp = this.#in(data);
    try {
      return this.#out((out, cap, len) =>
        this.#x.nayr_encode_bytes(contentType, lp, lbl.length, dp, data.length, out, cap, len));
    } finally {
      if (lp) this.#free(lp, lbl.length);
      this.#free(dp, data.length);
    }
  }

  /** One frame -> { type, label, data }. */
  decodePayload(frame) {
    const p = this.#in(frame);
    const typePtr = this.#x.nayr_alloc(4);
    const labelPtr = this.#x.nayr_alloc(256);
    const labelLenPtr = this.#x.nayr_alloc(4);
    try {
      const data = this.#out((out, cap, len) =>
        this.#x.nayr_decode_payload(p, frame.length, out, cap, len, typePtr, labelPtr, 256, labelLenPtr));
      const u32 = (ptr) => this.#u8().slice(ptr, ptr + 4).reduce((a, b, i) => a | (b << (8 * i)), 0);
      const labelLen = u32(labelLenPtr);
      const label = labelLen ? new TextDecoder().decode(this.#u8().slice(labelPtr, labelPtr + labelLen)) : null;
      return { type: u32(typePtr), label, data };
    } finally {
      this.#free(p, frame.length);
      this.#free(typePtr, 4);
      this.#free(labelPtr, 256);
      this.#free(labelLenPtr, 4);
    }
  }

  /** UTF-8 text -> one NAYR/1 frame. */
  encodeText(text) {
    const t = new TextEncoder().encode(text);
    const p = this.#in(t);
    try {
      return this.#out((out, cap, len) => this.#x.nayr_encode_text(p, t.length, out, cap, len));
    } finally {
      this.#free(p, t.length);
    }
  }

  /** One frame -> verified payload bytes (throws on corruption). */
  decodeFrame(frame) {
    const p = this.#in(frame);
    try {
      return this.#out((out, cap, len) => this.#x.nayr_decode_frame(p, frame.length, out, cap, len));
    } finally {
      this.#free(p, frame.length);
    }
  }

  /** UTF-8 text -> every frame it needs, each prefixed with a u32 BE length. */
  encodeSequence(text) {
    const t = new TextEncoder().encode(text);
    const p = this.#in(t);
    const countPtr = this.#x.nayr_alloc(4);
    try {
      const buf = this.#out(
        (out, cap, len) => this.#x.nayr_encode_sequence(p, t.length, out, cap, len, countPtr),
        [countPtr],
      );
      const count = this.#u8().slice(countPtr, countPtr + 4).reduce((a, b, i) => a | (b << (8 * i)), 0);
      return { buffer: buf, frameCount: count };
    } finally {
      this.#free(p, t.length);
      this.#free(countPtr, 4);
    }
  }

  /** Length-prefixed sequence -> reassembled payload (throws if frames are missing). */
  decodeSequence(buffer, frameCount) {
    const p = this.#in(buffer);
    try {
      return this.#out((out, cap, len) =>
        this.#x.nayr_decode_sequence(p, buffer.length, frameCount, out, cap, len));
    } finally {
      this.#free(p, buffer.length);
    }
  }

  /** Frame -> grayscale image (8 bits per pixel, row major). */
  renderGray(frame, width) {
    const p = this.#in(frame);
    const wPtr = this.#x.nayr_alloc(4);
    const hPtr = this.#x.nayr_alloc(4);
    try {
      const pixels = this.#out(
        (out, cap, len) => this.#x.nayr_render_gray(p, frame.length, width, out, cap, wPtr, hPtr, len),
      );
      const u32 = (ptr) => this.#u8().slice(ptr, ptr + 4).reduce((a, b, i) => a | (b << (8 * i)), 0);
      return { width: u32(wPtr), height: u32(hPtr), pixels };
    } finally {
      this.#free(p, frame.length);
      this.#free(wPtr, 4);
      this.#free(hPtr, 4);
    }
  }

  /** Grayscale image -> frame bytes (the full optical decode path). */
  decodeGray(pixels, width, height) {
    const p = this.#in(pixels);
    try {
      return this.#out((out, cap, len) => this.#x.nayr_decode_gray(p, width, height, out, cap, len));
    } finally {
      this.#free(p, pixels.length);
    }
  }

  /** text -> frame -> image -> frame -> text, all inside the engine. */
  opticalRoundtrip(text) {
    const t = new TextEncoder().encode(text + '\0');
    const p = this.#in(t);
    try {
      const out = this.#out((o, cap, len) => this.#x.nayr_optical_roundtrip(p, o, cap, len));
      return new TextDecoder().decode(out);
    } finally {
      this.#free(p, t.length);
    }
  }

  // ---- multi-frame receiver ------------------------------------------------

  /** Create a stateful receiver. Release it with receiverFree. */
  receiverNew() { return this.#x.nayr_reader_new(); }

  /** Feed one decoded frame. 0 stored, 1 duplicate, 2 complete, 3 foreign. */
  receiverAccept(handle, frame) {
    const p = this.#in(frame);
    try {
      return this.#x.nayr_reader_accept(handle, p, frame.length);
    } finally {
      this.#free(p, frame.length);
    }
  }

  /** `{ received, total, missing: number[], duplicates }` */
  receiverProgress(handle) {
    const ptr = this.#x.nayr_reader_progress(handle);
    const s = this.#cstr(ptr);
    this.#x.nayr_string_free(ptr);
    const [received, total, missing, duplicates] = s.split('|');
    return {
      received: Number(received) || 0,
      total: Number(total) || 0,
      missing: missing ? missing.split(',').filter(Boolean).map(Number) : [],
      duplicates: Number(duplicates) || 0,
    };
  }

  /** The reassembled text, or throws while frames are missing. */
  receiverFinish(handle) {
    const ptr = this.#x.nayr_reader_finish(handle);
    if (!ptr) throw new Error(`NAYR error: ${this.lastError()}`);
    const s = this.#cstr(ptr);
    this.#x.nayr_string_free(ptr);
    return s;
  }

  receiverFree(handle) { this.#x.nayr_reader_free(handle); }

  // ---- the optical emblem (NAYR-EMBLEM-1) ---------------------------------

  /** Bytes one emblem carries at `size` pixels. */
  opticalCapacity(size) { return this.#x.nayr_optical_capacity(size); }

  /**
   * Payload (content type + optional label + bytes) -> the stream an emblem
   * carries: [len u32][type u8][label len u8][label][data].
   */
  opticalStream(contentType, label, data) {
    const lbl = label ? new TextEncoder().encode(label) : new Uint8Array(0);
    const lp = lbl.length ? this.#in(lbl) : 0;
    const dp = this.#in(data);
    try {
      return this.#out((out, cap, len) =>
        this.#x.nayr_optical_stream(contentType, lp, lbl.length, dp, data.length, out, cap, len));
    } finally {
      if (lp) this.#free(lp, lbl.length);
      this.#free(dp, data.length);
    }
  }

  /**
   * Stream -> the emblem in its published colours: dark data dots, violet frame
   * and anchor on white. Returns 3 bytes per pixel, row major.
   */
  opticalRenderRgb(stream, size) {
    const p = this.#in(stream);
    const wPtr = this.#x.nayr_alloc(4);
    const hPtr = this.#x.nayr_alloc(4);
    try {
      const rgb = this.#out(
        (out, cap, len) => this.#x.nayr_optical_render_rgb(p, stream.length, size, out, cap, wPtr, hPtr, len),
      );
      const u32 = (ptr) => this.#u8().slice(ptr, ptr + 4).reduce((a, b, i) => a | (b << (8 * i)), 0);
      return { width: u32(wPtr), height: u32(hPtr), rgb };
    } finally {
      this.#free(p, stream.length);
      this.#free(wPtr, 4);
      this.#free(hPtr, 4);
    }
  }

  /** Grayscale image -> the stream an emblem carries (the app's read path). */
  opticalDecodeGray(pixels, width, height) {
    const p = this.#in(pixels);
    try {
      return this.#out((out, cap, len) => this.#x.nayr_optical_decode(p, width, height, out, cap, len));
    } finally {
      this.#free(p, pixels.length);
    }
  }

  /** RGB image -> the stream an emblem carries. The engine reads luminance. */
  opticalDecodeRgb(rgb, width, height) {
    const gray = new Uint8Array(width * height);
    for (let i = 0, j = 0; i < gray.length; i++, j += 3) {
      gray[i] = (rgb[j] * 299 + rgb[j + 1] * 587 + rgb[j + 2] * 114) / 1000 | 0;
    }
    return this.opticalDecodeGray(gray, width, height);
  }

  /** Engine self-test. 0 means every check passed. */
  selftest() { return this.#x.nayr_selftest(); }
  get selftestChecks() { return this.#x.nayr_selftest_checks(); }
}

export default Nayr;
