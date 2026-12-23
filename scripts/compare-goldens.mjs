// Compares rendered images with the reference images in fixtures/goldens/.
//
//   node scripts/compare-goldens.mjs <folder of renders> [more folders...]
//
// Every renderer anti-aliases and positions text a little differently (by
// up to a pixel), so a pixel only counts as different when no pixel within
// SHIFT of it in the other image has a similar grey value, checked both ways.
// An image fails when more than MAX_MISMATCH of the reference's ink pixels
// differ, or when differences cluster: more than MAX_PER_CELL in any
// CELL x CELL square, which is what a missing, extra or moved symbol looks like.
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { basename, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { PNG } from 'pngjs';

/** Largest share of ink pixels allowed to differ. */
const MAX_MISMATCH = 0.02;
/** Side of the squares used to find clusters of differences, in pixels. */
const CELL = 16;
/** Most differing pixels allowed in one square. */
const MAX_PER_CELL = 32;
/** How far, in pixels, a matching pixel may be. */
const SHIFT = 1;
/** Largest grey difference (0 to 255) that still counts as the same. */
const TOLERANCE = 64;

const root = fileURLToPath(new URL('..', import.meta.url));
const goldens = join(root, 'fixtures/goldens');
const folders = process.argv.slice(2);
if (folders.length === 0) {
  console.error('usage: compare-goldens <folder of renders> [more folders...]');
  process.exit(2);
}

const read = (path) => PNG.sync.read(readFileSync(path));

/** Grey value of every pixel, composited on white. */
function grey(png) {
  const out = new Uint8Array(png.width * png.height);
  for (let i = 0; i < out.length; i++) {
    const [r, g, b, alpha] = png.data.subarray(i * 4, i * 4 + 4);
    const lum = 0.299 * r + 0.587 * g + 0.114 * b;
    out[i] = Math.round(255 - (alpha / 255) * (255 - lum));
  }
  return out;
}

/** Whether some pixel of `other` within SHIFT of (x, y) is close to `value`. */
function near(value, other, x, y, width, height) {
  for (let dy = -SHIFT; dy <= SHIFT; dy++) {
    const yy = y + dy;
    if (yy < 0 || yy >= height) continue;
    for (let dx = -SHIFT; dx <= SHIFT; dx++) {
      const xx = x + dx;
      if (xx < 0 || xx >= width) continue;
      if (Math.abs(other[yy * width + xx] - value) <= TOLERANCE) return true;
    }
  }
  return false;
}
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
    const a = grey(expected);
    const b = grey(actual);
    const diff = new PNG({ width, height });
    let mismatched = 0;
    let ink = 0;
    const cells = new Map();
    for (let y = 0; y < height; y++) {
      for (let x = 0; x < width; x++) {
        const i = y * width + x;
        if (a[i] < 200) ink++;
        const differs = !near(a[i], b, x, y, width, height) || !near(b[i], a, x, y, width, height);
        const v = 255 - ((255 - a[i]) >> 3);
        diff.data.set(differs ? [255, 0, 0, 255] : [v, v, v, 255], i * 4);
        if (differs) {
          mismatched++;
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
