// Builds crates/notare-wasm and generates its JavaScript bindings into
// packages/viewer-core/src/wasm (git-ignored). Needs the Rust toolchain and
// wasm-bindgen-cli at the same version as the wasm-bindgen crate in Cargo.lock.
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
const run = (cmd, args) => execFileSync(cmd, args, { cwd: root, stdio: 'inherit' });

const lock = readFileSync(join(root, 'Cargo.lock'), 'utf8');
const wanted = lock.match(/name = "wasm-bindgen"\nversion = "([^"]+)"/)?.[1];
let installed;
try {
  installed = execFileSync('wasm-bindgen', ['--version'], { encoding: 'utf8' }).trim().split(' ')[1];
} catch {
  console.error('wasm-bindgen-cli is not installed.');
  console.error(`Install it with: cargo install wasm-bindgen-cli --version ${wanted} --locked`);
  process.exit(1);
}
if (wanted && installed !== wanted) {
  console.error(`wasm-bindgen-cli ${installed} does not match wasm-bindgen ${wanted} in Cargo.lock.`);
  console.error(`Install it with: cargo install wasm-bindgen-cli --version ${wanted} --locked`);
  process.exit(1);
}

run('cargo', ['build', '--locked', '-p', 'notare-wasm', '--target', 'wasm32-unknown-unknown', '--release']);
run('wasm-bindgen', [
  '--target', 'web',
  '--out-dir', 'packages/viewer-core/src/wasm',
  'target/wasm32-unknown-unknown/release/notare_wasm.wasm',
]);
