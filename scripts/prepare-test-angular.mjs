// Prepares apps/test-angular: builds @notare/viewer-core and
// @notare/viewer-angular, packs them as they would be published, installs them
// in the app, and copies the songs in samples/ with a list for its menu. The
// WebAssembly core is built only when it is missing; run `pnpm build:wasm` after
// changing the Rust code.
import { execSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
const app = join(root, 'apps/test-angular');
// Through the shell, because pnpm is a .cmd file on Windows.
const run = (command, cwd, stdio = 'inherit') => execSync(command, { cwd, stdio });
const quiet = ['ignore', 'ignore', 'inherit'];
const remove = (path) => rmSync(path, { recursive: true, force: true, maxRetries: 5 });

if (!existsSync(join(root, 'packages/viewer-core/src/wasm/notare_wasm_bg.wasm'))) run('pnpm build:wasm', root);
run('pnpm build', root);

// Unpacked, because the lockfile would hold a checksum of a .tgz file, which
// changes with every build.
remove(join(app, 'packages'));
for (const name of ['viewer-core', 'viewer-angular']) {
  const to = join(app, 'packages', name);
  mkdirSync(to, { recursive: true });
  run(`pnpm pack --out "${to}.tgz"`, join(root, 'packages', name), quiet);
  run(`tar -xzf ../${name}.tgz --strip-components=1`, to, quiet);
  remove(`${to}.tgz`);
}

const { initCore, scoreInfo } = await import('../packages/viewer-core/dist/index.js');
await initCore(readFileSync(join(root, 'packages/viewer-core/dist/wasm/notare_wasm_bg.wasm')));
const songsDir = join(app, 'public/songs');
remove(songsDir);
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
remove(join(app, 'node_modules'));
run(['pnpm install', ...process.argv.slice(2)].join(' '), app);
console.log(`apps/test-angular is ready with ${songs.length} songs.`);
