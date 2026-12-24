// The songs in samples/ and its sub folders, for apps/test-angular.
import { readdirSync } from 'node:fs';
import { join, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

export const samplesDir = fileURLToPath(new URL('../samples', import.meta.url));

/**
 * The path of each song without `.notare`, such as `joy-to-the-world` or
 * `personal/my-song`, with `/` on Windows too. The songs outside sub folders
 * come first.
 */
export function sampleIds(dir = samplesDir) {
  const ids = readdirSync(dir, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile() && entry.name.endsWith('.notare'))
    .map((entry) => join(entry.parentPath, entry.name).slice(dir.length + 1, -'.notare'.length).split(sep).join('/'));
  return ids.sort((a, b) => Number(a.includes('/')) - Number(b.includes('/')) || (a < b ? -1 : 1));
}
