// WebAssembly + JavaScript binding test against the shared vectors.
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';
import { Nayr, splitFrames } from './nayr.js';

const here = dirname(fileURLToPath(import.meta.url));
const vectorsPath = join(here, '..', '..', 'vectors', 'roundtrip-vectors.tsv');

const hex = (u8) => Buffer.from(u8).toString('hex');
const fromHex = (s) => Uint8Array.from(Buffer.from(s, 'hex'));

let failures = 0;
const check = (ok, what) => {
  if (!ok) { failures++; console.log(`  FAIL ${what}`); }
};

const nayr = await Nayr.load(readFileSync(new URL('./nayr_ffi.wasm', import.meta.url)));
console.log('NAYR WASM/JavaScript binding test');
console.log(`  abi=${nayr.abiVersion} version=${nayr.versionString}`);
console.log(`  engines: ${nayr.engines().join(' ')}`);
console.log(`  max text payload: ${nayr.maxTextBytes} bytes`);

const lines = readFileSync(vectorsPath, 'utf8').split('\n').filter((l) => l && !l.startsWith('#'));
for (const line of lines) {
  const [textHex, frameHex, seqCount, seqHex] = line.split('\t');
  const text = Buffer.from(textHex, 'hex').toString('utf8');
  const frame = nayr.encodeText(text);
  check(hex(frame) === frameHex, `encodeText matches vector for ${JSON.stringify(text)}`);
  check(Buffer.from(nayr.decodeFrame(frame)).toString('utf8') === text, 'decodeFrame returns the text');

  const bad = frame.slice();
  bad[bad.length - 3] ^= 0x40;
  let threw = false;
  try { nayr.decodeFrame(bad); } catch { threw = true; }
  check(threw, 'corrupted frame is refused');

  const seq = nayr.encodeSequence(text);
  check(hex(seq.buffer) === seqHex, 'encodeSequence matches the vector');
  check(seq.frameCount === Number(seqCount), 'frame count matches the vector');
  check(
    Buffer.from(nayr.decodeSequence(seq.buffer, seq.frameCount)).toString('utf8') === text,
    'decodeSequence reassembles the text',
  );
}

// Optical path: frame -> pixels -> frame, inside the engine.
const long = 'NAYR'.repeat(200);
const seq = nayr.encodeSequence(long);
check(seq.frameCount > 1, 'long text splits into several frames');
const frames = splitFrames(seq.buffer);
check(frames.length === seq.frameCount, 'splitFrames returns every frame');
const firstFrame = frames[0];
const img = nayr.renderGray(firstFrame, 640);
check(img.width > 0 && img.height > 0 && img.pixels.length === img.width * img.height, 'renderGray');
const back = nayr.decodeGray(img.pixels, img.width, img.height);
check(hex(back) === hex(firstFrame), 'decodeGray recovers the same frame');
console.log(`  optical frame: ${img.width}x${img.height} px, ${firstFrame.length} bytes`);

check(nayr.opticalRoundtrip('مرحبا NAYR') === 'مرحبا NAYR', 'opticalRoundtrip');
check(nayr.selftest() === 0, 'engine selftest');
console.log(`  selftest: ${nayr.selftestChecks} checks, rc=${nayr.selftest()}`);

console.log(failures === 0 ? 'WASM BINDING OK' : `WASM BINDING FAILED (${failures})`);

// Payload types: bytes in, bytes + type + label out.
const card = 'BEGIN:VCARD\nFN:Ahmed\nEND:VCARD';
const frame2 = nayr.encodePayload(6, 'بطاقة أحمد', new TextEncoder().encode(card));
const p = nayr.decodePayload(frame2);
check(p.type === 6, 'vcard type survives');
check(p.label === 'بطاقة أحمد', 'label survives');
check(new TextDecoder().decode(p.data) === card, 'bytes survive');
const blob = nayr.decodePayload(nayr.encodePayload(2, null, Uint8Array.from([0, 1, 2, 250])));
check(blob.type === 2 && blob.label === null && blob.data[3] === 250, 'binary payload with no label');
console.log(failures === 0 ? 'PAYLOAD TYPES OK' : `PAYLOAD TYPES FAILED (${failures})`);
process.exit(failures === 0 ? 0 : 1);
