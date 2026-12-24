// Copies the WebAssembly core and the bundled fonts into packages/viewer-core/dist.
import { cpSync, mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
const pkg = join(root, 'packages/viewer-core');

mkdirSync(join(pkg, 'dist/wasm'), { recursive: true });
for (const file of ['notare_wasm.js', 'notare_wasm.d.ts', 'notare_wasm_bg.wasm', 'notare_wasm_bg.wasm.d.ts']) {
  cpSync(join(pkg, 'src/wasm', file), join(pkg, 'dist/wasm', file));
}
cpSync(join(pkg, 'src/tokens.css'), join(pkg, 'dist/tokens.css'));
mkdirSync(join(pkg, 'dist/fonts'), { recursive: true });
for (const [from, to] of [
  ['fonts/bravura/Bravura.woff2', 'Bravura.woff2'],
  ['fonts/bravura/OFL.txt', 'Bravura-OFL.txt'],
  ['fonts/inter/Inter-Regular.woff2', 'Inter-Regular.woff2'],
  ['fonts/inter/Inter-Bold.woff2', 'Inter-Bold.woff2'],
  ['fonts/inter/OFL.txt', 'Inter-OFL.txt'],
]) {
  cpSync(join(root, from), join(pkg, 'dist/fonts', to));
}
