// Compares rendered images with the reference images in fixtures/goldens/.
//
//   node scripts/compare-goldens.mjs <folder of renders> [more folders...]
//
// Every renderer anti-aliases text and curves a little differently, so the
// check ignores anti-aliasing pixels (pixelmatch's detection) and small colour
// differences. It fails when more than MAX_MISMATCH of the reference's ink
// pixels differ, or when differences cluster: more than MAX_PER_CELL in any
// CELL x CELL square, which is what a missing, extra or moved symbol looks like.
// Diff images go to target/goldens/diff/<folder>/<name>.png.
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { basename, join, resolve } from 'node:path';
import pixelmatch from 'pixelmatch';
import { PNG } from 'pngjs';

/** Largest share of ink pixels allowed to differ. */
const MAX_MISMATCH = 0.02;
/** Side of the squares used to find clusters of differences, in pixels. */
const CELL = 16;
/** Most differing pixels allowed in one square. */
const MAX_PER_CELL = 32;
/** pixelmatch colour threshold, 0 to 1. */
const THRESHOLD = 0.3;

const root = new URL('..', import.meta.url).pathname;
const goldens = join(root, 'fixtures/goldens');
const folders = process.argv.slice(2);
if (folders.length === 0) {
  console.error('usage: compare-goldens <folder of renders> [more folders...]');
  process.exit(2);
}

const read = (path) => PNG.sync.read(readFileSync(path));
let failed = false;
for (const folder of folders.map((f) => resolve(f))) {
  const label = basename(folder);
  const diffDir = join(root, 'target/goldens/diff', label);
  mkdirSync(diffDir, { recursive: true });
  for (const file of readdirSync(goldens).filter((f) => f.endsWith('.png')).sort()) {
    const expected = read(join(goldens, file));
    let actual;
    try {
      actual = read(join(folder, file));
    } catch {
      console.log(`FAIL ${label}/${file}: not rendered`);
      failed = true;
      continue;
    }
    if (actual.width !== expected.width || actual.height !== expected.height) {
      console.log(`FAIL ${label}/${file}: size ${actual.width}x${actual.height}, expected ${expected.width}x${expected.height}`);
      failed = true;
      continue;
    }
    const { width, height } = expected;
    const diff = new PNG({ width, height });
    const mismatched = pixelmatch(expected.data, actual.data, diff.data, width, height, {
      threshold: THRESHOLD,
      includeAA: false,
    });
    let ink = 0;
    for (let i = 0; i < expected.data.length; i += 4) {
      if (expected.data[i] < 200) ink++;
    }
    const cells = new Map();
    for (let y = 0; y < height; y++) {
      for (let x = 0; x < width; x++) {
        const i = (y * width + x) * 4;
        // pixelmatch marks differing pixels in pure red.
        if (diff.data[i] === 255 && diff.data[i + 1] === 0 && diff.data[i + 2] === 0) {
          const key = `${(x / CELL) | 0},${(y / CELL) | 0}`;
          cells.set(key, (cells.get(key) ?? 0) + 1);
        }
      }
    }
    const worst = Math.max(0, ...cells.values());
    const share = mismatched / Math.max(ink, 1);
    const ok = share <= MAX_MISMATCH && worst <= MAX_PER_CELL;
    failed ||= !ok;
    writeFileSync(join(diffDir, file), PNG.sync.write(diff));
    if (!ok) {
      const top = [...cells.entries()].sort((a, b) => b[1] - a[1]).slice(0, 8);
      console.log(`     worst squares (x,y in ${CELL}px units: pixels): ${top.map(([k, n]) => `${k}: ${n}`).join(', ')}`);
    }
    console.log(
      `${ok ? 'ok  ' : 'FAIL'} ${label}/${file}: ${mismatched} of ${ink} ink pixels differ ` +
        `(${(share * 100).toFixed(2)}%), at most ${worst} in one ${CELL}px square`,
    );
  }
}
process.exit(failed ? 1 : 0);
