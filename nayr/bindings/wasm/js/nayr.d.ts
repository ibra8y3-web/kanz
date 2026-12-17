/** TypeScript declarations for the NAYR WebAssembly binding. */

export interface GrayImage {
  width: number;
  height: number;
  /** 8 bits per pixel, row major. */
  pixels: Uint8Array;
}

export interface EncodedSequence {
  /** Frames concatenated, each prefixed with a 4-byte big-endian length. */
  buffer: Uint8Array;
  frameCount: number;
}

/** Split the length-prefixed buffer from encodeSequence into its frames. */
export declare function splitFrames(buffer: Uint8Array): Uint8Array[];

export declare class Nayr {
  static load(source?: URL | string | Response | ArrayBuffer | ArrayBufferView): Promise<Nayr>;
  readonly abiVersion: number;
  readonly versionString: string;
  readonly maxTextBytes: number;
  readonly selftestChecks: number;
  engines(): string[];
  lastError(): string;
  encodeText(text: string): Uint8Array;
  decodeFrame(frame: Uint8Array): Uint8Array;
  encodeSequence(text: string): EncodedSequence;
  decodeSequence(buffer: Uint8Array, frameCount: number): Uint8Array;
  renderGray(frame: Uint8Array, width: number): GrayImage;
  decodeGray(pixels: Uint8Array, width: number, height: number): Uint8Array;
  opticalRoundtrip(text: string): string;
  selftest(): number;
}

export default Nayr;
