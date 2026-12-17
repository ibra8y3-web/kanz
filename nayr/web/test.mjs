// Headless test of the web build: the same modules the pages load, driven by
// the shared cross-platform vectors.
import { readFileSync } from 'node:fs';
import { Nayr, splitFrames } from './nayr.js';
import { NAYR_WASM_B64 } from './nayr-wasm.js';

const bytesOf = (b64) => Uint8Array.from(atob(b64), (c) => c.charCodeAt(0));
let failures = 0;
const check = (ok, what) => { if (!ok) { failures++; console.log('  FAIL ' + what); } };

const nayr = await Nayr.load(bytesOf(NAYR_WASM_B64));
console.log('NAYR web build test');
console.log(`  abi=${nayr.abiVersion} version=${nayr.versionString}`);
console.log(`  engines: ${nayr.engines().join(' ')}`);

const hex = (u8) => Buffer.from(u8).toString('hex');
const lines = readFileSync(new URL('../bindings/vectors/roundtrip-vectors.tsv', import.meta.url), 'utf8')
  .split('\n').filter((l) => l && !l.startsWith('#'));
for (const line of lines) {
  const [textHex, frameHex, seqCount, seqHex] = line.split('\t');
  const text = Buffer.from(textHex, 'hex').toString('utf8');
  const frame = nayr.encodeText(text);
  check(hex(frame) === frameHex, 'encodeText matches the vector');
  check(Buffer.from(nayr.decodeFrame(frame)).toString('utf8') === text, 'decodeFrame');
  const seq = nayr.encodeSequence(text);
  check(hex(seq.buffer) === seqHex, 'encodeSequence matches the vector');
  check(seq.frameCount === Number(seqCount), 'frame count');
  check(Buffer.from(nayr.decodeSequence(seq.buffer, seq.frameCount)).toString('utf8') === text, 'decodeSequence');
}

// The exact path the pages use: text -> frames -> pixels -> frame -> receiver.
const long = 'NAYR من المتصفح. '.repeat(40);
const seq = nayr.encodeSequence(long);
const frames = splitFrames(seq.buffer);
check(frames.length > 1, 'long text splits into several frames');
const handle = nayr.receiverNew();
try {
  for (const f of [...frames].reverse()) nayr.receiverAccept(handle, f);
  const p = nayr.receiverProgress(handle);
  check(p.received === frames.length && p.missing.length === 0, 'receiver accepted every frame');
  check(nayr.receiverFinish(handle) === long, 'receiver reassembled the text');
} finally {
  nayr.receiverFree(handle);
}

const img = nayr.renderGray(frames[0], 900);
check(img.width > 0 && img.pixels.length === img.width * img.height, 'renderGray');
check(hex(nayr.decodeGray(img.pixels, img.width, img.height)) === hex(frames[0]), 'decodeGray');
check(nayr.opticalRoundtrip('مرحبا NAYR') === 'مرحبا NAYR', 'opticalRoundtrip');
check(nayr.selftest() === 0, 'selftest');
console.log(`  frame: ${img.width}x${img.height} px, ${frames[0].length} bytes`);
console.log(failures === 0 ? 'WEB BUILD OK' : `WEB BUILD FAILED (${failures})`);
process.exit(failures === 0 ? 0 : 1);
