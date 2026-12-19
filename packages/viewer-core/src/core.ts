import init, { layout, layoutPanorama, schemaVersion, version, type InitInput } from './wasm/notare_wasm.js';
import type { DisplayList, Layout } from './display-list.js';

/** Layout options, matching the renderer inputs in the product spec. */
export interface LayoutOptions {
  /** A view id or an instrument id; omit for the full score. */
  target?: string;
  /** `true` (default) shows each instrument at the pitch its player reads; `false` shows Concert Pitch. */
  instrumentPitch?: boolean;
  /** Half steps up (+) or down (-); keys and Chord Symbols are respelled. */
  transpose?: number;
  /** `auto` (default) follows the viewport's orientation. */
  layout?: 'auto' | 'panorama' | 'wrapped';
  /** The viewer's size in CSS pixels: sets orientation, device class and line width. */
  viewport?: { width: number; height: number };
  /** Device class; worked out from the viewport when omitted. */
  device?: 'phone' | 'tablet' | 'desktop';
  /** Staff size multiplier on top of the automatic size. */
  zoom?: number;
  /** Pixels per staff space, overriding the automatic size and zoom. */
  staffSpace?: number;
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

/** Lays a score out with the shared core: Panorama or Wrapped, plus the timeline. */
export async function layoutScore(score: string | object, options: LayoutOptions = {}): Promise<Layout> {
  await initCore();
  const json = typeof score === 'string' ? score : JSON.stringify(score);
  return JSON.parse(layout(json, JSON.stringify(options))) as Layout;
}

/** Lays a score out as one Panorama line and returns only the display list. */
export async function layoutPanoramaList(score: string | object, options: LayoutOptions = {}): Promise<DisplayList> {
  await initCore();
  const json = typeof score === 'string' ? score : JSON.stringify(score);
  return JSON.parse(layoutPanorama(json, JSON.stringify(options))) as DisplayList;
}

/** Versions of the loaded core. Call after {@link initCore}. */
export function coreInfo(): { version: string; schemaVersion: number } {
  return { version: version(), schemaVersion: schemaVersion() };
}
