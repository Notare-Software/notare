import init, { layoutPanorama, schemaVersion, version, type InitInput } from './wasm/notare_wasm.js';
import type { DisplayList } from './display-list.js';

/** Layout options, matching the renderer inputs in the product spec. */
export interface LayoutOptions {
  /** A view id or an instrument id; omit for the full score. */
  target?: string;
  /** `true` (default) shows each instrument at the pitch its player reads; `false` shows Concert Pitch. */
  instrumentPitch?: boolean;
}

let ready: Promise<void> | undefined;

/**
 * Loads the shared Rust core (WebAssembly). Called for you by {@link layoutScore};
 * call it early to start the download, or pass the module bytes yourself (in
 * Node.js, or when you serve the `.wasm` file from somewhere else).
 */
export function initCore(source?: InitInput | Promise<InitInput>): Promise<void> {
  ready ??= init(source === undefined ? undefined : { module_or_path: source }).then(() => undefined);
  return ready;
}

/** Lays a score out as one Panorama line with the shared core. */
export async function layoutScore(score: string | object, options: LayoutOptions = {}): Promise<DisplayList> {
  await initCore();
  const json = typeof score === 'string' ? score : JSON.stringify(score);
  return JSON.parse(layoutPanorama(json, JSON.stringify(options))) as DisplayList;
}

/** Versions of the loaded core. Call after {@link initCore}. */
export function coreInfo(): { version: string; schemaVersion: number } {
  return { version: version(), schemaVersion: schemaVersion() };
}
