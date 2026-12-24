// Prepares apps/test-angular: builds @notare/viewer-core and
// @notare/viewer-angular, packs them as they would be published, installs them
// in the app, and copies the songs in samples/ and its sub folders with a list
// for its menu. The WebAssembly core is built only when it is missing or older
// than the Rust code.
import { execSync } from 'node:child_process';
import { copyFileSync, cpSync, existsSync, mkdirSync, readdirSync, readFileSync, realpathSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { basename, dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { sampleIds, samplesDir } from './samples.mjs';

const root = fileURLToPath(new URL('..', import.meta.url));
const app = join(root, 'apps/test-angular');
// Through the shell, because pnpm is a .cmd file on Windows.
const run = (command, cwd, stdio = 'inherit') => execSync(command, { cwd, stdio });
const quiet = ['ignore', 'ignore', 'inherit'];
const remove = (path) => rmSync(path, { recursive: true, force: true, maxRetries: 5 });

const wasm = join(root, 'packages/viewer-core/src/wasm/notare_wasm_bg.wasm');
const sources = readdirSync(join(root, 'crates'), { recursive: true }).filter((file) => /\.(rs|toml)$/.test(file));
const changed = Math.max(...['Cargo.lock', ...sources.map((file) => join('crates', file))].map((file) => statSync(join(root, file)).mtimeMs));
if (!existsSync(wasm) || statSync(wasm).mtimeMs < changed) run('pnpm build:wasm', root);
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
for (const id of sampleIds()) {
  const from = join(samplesDir, `${id}.notare`);
  const to = join(songsDir, `${id}.notare`);
  const { meta } = await scoreInfo(readFileSync(from));
  songs.push({ id, title: meta.title ?? basename(id), composer: meta.composer ?? '' });
  mkdirSync(dirname(to), { recursive: true });
  copyFileSync(from, to);
}
writeFileSync(join(songsDir, 'songs.json'), `${JSON.stringify(songs, null, 2)}\n`);
copyFileSync(join(root, 'design/icons/web/favicon.svg'), join(app, 'public/favicon.svg'));

// Windows can lock a new file for a moment, for example to scan it. pnpm goes
// on where it stopped, so try again.
const install = ['pnpm install', ...process.argv.slice(2)].join(' ');
for (let triesLeft = process.platform === 'win32' ? 2 : 0; ; triesLeft--) {
  try {
    run(install, app);
    break;
  } catch (error) {
    if (triesLeft === 0) throw error;
    console.log('pnpm install failed. Trying again in 3 seconds.');
    await new Promise((resolve) => setTimeout(resolve, 3000));
  }
}
// pnpm keeps the copy of a package it installed before, so put the new files in.
for (const name of ['viewer-core', 'viewer-angular']) {
  const installed = realpathSync(join(app, 'node_modules/@notare', name));
  for (const entry of readdirSync(installed)) {
    if (entry !== 'node_modules') remove(join(installed, entry));
  }
  cpSync(join(app, 'packages', name), installed, { recursive: true });
}
console.log(`apps/test-angular is ready with ${songs.length} songs.`);
