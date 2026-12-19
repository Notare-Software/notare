import { readdirSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { coreInfo, initCore, layoutScore } from './core.js';

const root = new URL('../../../', import.meta.url);
const fixtures = readdirSync(new URL('fixtures/', root)).filter((f) => f.endsWith('.notare.json'));

describe('the WebAssembly core', () => {
  it('loads', async () => {
    await initCore(readFileSync(new URL('./wasm/notare_wasm_bg.wasm', import.meta.url)));
    expect(coreInfo().schemaVersion).toBe(1);
  });

  it.each(fixtures)('lays out %s exactly like the native core', async (file) => {
    const score = readFileSync(new URL(`fixtures/${file}`, root), 'utf8');
    const snapshot = readFileSync(new URL(`fixtures/display-lists/${file.replace('.notare.json', '.json')}`, root), 'utf8');
    expect(await layoutScore(score)).toEqual(JSON.parse(snapshot));
  });

  it('reports a bad score', async () => {
    await expect(layoutScore('{"format":"other","schemaVersion":1}')).rejects.toThrow(/not a Notare score/);
  });
});
