import { readdirSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { coreInfo, initCore, layoutScore, scoreInfo } from './core.js';

const root = new URL('../../../', import.meta.url);
const fixtures = readdirSync(new URL('fixtures/', root)).filter((f) => f.endsWith('.notare.json'));

describe('the WebAssembly core', () => {
  it('loads', async () => {
    await initCore(readFileSync(new URL('./wasm/notare_wasm_bg.wasm', import.meta.url)));
    expect(coreInfo().schemaVersion).toBe(1);
  });

  const { devices, parts } = JSON.parse(readFileSync(new URL('fixtures/goldens/devices.json', root), 'utf8')) as {
    devices: { name: string; viewport: { width: number; height: number } }[];
    parts: { fixture: string; target: string }[];
  };
  const targets = [
    ...fixtures.map((file) => ({ fixture: file.replace('.notare.json', ''), target: undefined })),
    ...parts,
  ];
  const cases = targets.flatMap(({ fixture, target }) =>
    devices.map((device) => [target ? `${fixture}-${target}` : fixture, device.name, fixture, target, device.viewport] as const),
  );

  it.each(cases)('lays out %s for %s exactly like the native core', async (name, device, fixture, target, viewport) => {
    const score = readFileSync(new URL(`fixtures/${fixture}.notare.json`, root), 'utf8');
    const snapshot = readFileSync(new URL(`fixtures/display-lists/${name}-${device}.json`, root), 'utf8');
    expect(await layoutScore(score, { viewport, ...(target ? { target } : {}) })).toEqual(JSON.parse(snapshot));
  });

  it('reads score bytes and reports score info', async () => {
    const text = readFileSync(new URL('fixtures/harbor-lights.notare.json', root), 'utf8');
    const bytes = new TextEncoder().encode(text);
    expect(await layoutScore(bytes)).toEqual(await layoutScore(text));
    expect(await layoutScore(bytes.buffer)).toEqual(await layoutScore(text));
    const info = await scoreInfo(text);
    expect(info.key).toBe('G');
    expect(info.start).toMatchObject({ beats: 4, beatType: 4, pickupBeats: 0 });
    expect(info.start?.beatMs).toBeCloseTo(60_000 / 132, 6);
    expect((await scoreInfo(bytes, -2)).key).toBe('F');
    expect(info.views.map((v) => v.id)).toEqual(['v-rhythm', 'v-horns']);
    expect(info.meta.bars).toBeGreaterThan(10);
  });

  it('reports a bad score', async () => {
    await expect(layoutScore('{"format":"other","schemaVersion":1}')).rejects.toThrow(/not a Notare score/);
  });
});
