// Prepares apps/test-angular: packs @notare/viewer-core and
// @notare/viewer-angular as they would be published, installs them in the app,
// and copies the songs in samples/ with a list for its menu. Build the packages
// first (pnpm build:wasm && pnpm build).
import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
const app = join(root, 'apps/test-angular');
const run = (cmd, args, cwd) => execFileSync(cmd, args, { cwd, stdio: ['ignore', 'ignore', 'inherit'] });

// Unpacked, because the lockfile would hold a checksum of a .tgz file, which
// changes with every build.
const packed = mkdtempSync(join(tmpdir(), 'notare-pack-'));
for (const name of ['viewer-core', 'viewer-angular']) {
  const tarball = join(packed, `${name}.tgz`);
  run('pnpm', ['pack', '--out', tarball], join(root, 'packages', name));
  const to = join(app, 'packages', name);
  rmSync(to, { recursive: true, force: true });
  mkdirSync(to, { recursive: true });
  run('tar', ['-xzf', tarball, '-C', to, '--strip-components=1'], root);
}
rmSync(packed, { recursive: true });

const { initCore, scoreInfo } = await import('../packages/viewer-core/dist/index.js');
await initCore(readFileSync(join(root, 'packages/viewer-core/dist/wasm/notare_wasm_bg.wasm')));
const songsDir = join(app, 'public/songs');
rmSync(songsDir, { recursive: true, force: true });
mkdirSync(songsDir, { recursive: true });
const songs = [];
for (const file of readdirSync(join(root, 'samples')).filter((f) => f.endsWith('.notare')).sort()) {
  const from = join(root, 'samples', file);
  const { meta } = await scoreInfo(readFileSync(from));
  const id = file.slice(0, -'.notare'.length);
  songs.push({ id, title: meta.title ?? id, composer: meta.composer ?? '' });
  copyFileSync(from, join(songsDir, file));
}
writeFileSync(join(songsDir, 'songs.json'), `${JSON.stringify(songs, null, 2)}\n`);
copyFileSync(join(root, 'design/icons/web/favicon.svg'), join(app, 'public/favicon.svg'));

// Without this, pnpm keeps the copy of a package it installed before.
rmSync(join(app, 'node_modules'), { recursive: true, force: true });
execFileSync('pnpm', ['install', ...process.argv.slice(2)], { cwd: app, stdio: 'inherit' });
console.log(`apps/test-angular is ready with ${songs.length} songs.`);
