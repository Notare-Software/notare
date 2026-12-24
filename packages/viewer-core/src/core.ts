import init, {
  layout,
  layoutBytes,
  layoutPanorama,
  schemaVersion,
  scoreInfo as wasmScoreInfo,
  version,
  type InitInput,
} from './wasm/notare_wasm.js';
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
  /**
   * `true` (default) draws the empty bars of one instrument's part as multi-bar
   * rests. The full score and views always show every bar.
   */
  multiBarRests?: boolean;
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

/**
 * A score: `score.json` text, a parsed score object, or the bytes of a
 * `.notare` package (or of `score.json`).
 */
export type ScoreSource = string | object | Uint8Array | ArrayBuffer;

function bytesOf(score: ScoreSource): Uint8Array | null {
  if (score instanceof Uint8Array) return score;
  if (score instanceof ArrayBuffer) return new Uint8Array(score);
  return null;
}

/** Lays a score out with the shared core: Panorama or Wrapped, plus the timeline. */
export async function layoutScore(score: ScoreSource, options: LayoutOptions = {}): Promise<Layout> {
  await initCore();
  const bytes = bytesOf(score);
  const json = bytes
    ? layoutBytes(bytes, JSON.stringify(options))
    : layout(typeof score === 'string' ? score : JSON.stringify(score), JSON.stringify(options));
  return JSON.parse(json) as Layout;
}

/** What a viewer shows around the music. */
export interface ScoreInfo {
  meta: {
    title?: string;
    subtitle?: string;
    composer?: string;
    arranger?: string;
    ccli?: string;
    bars?: number;
    durationSeconds?: number;
    [key: string]: unknown;
  };
  /** The concert key after `transpose`, as a major key's tonic such as `"Bb"`. */
  key: string;
  /** The meter and tempo the song starts with. `null` when no tempo is written there. */
  start: SongStart | null;
  views: { id: string; name: string }[];
  instruments: { id: string; name: string }[];
}

/** How a song starts, for example to count the players in. */
export interface SongStart {
  /** Beats in a bar: the upper number of the time signature. */
  beats: number;
  /** The note value of a beat: the lower number of the time signature. */
  beatType: number;
  /** Milliseconds per beat at the written tempo. */
  beatMs: number;
  /** Length of the pickup bar in beats; 0 without one. */
  pickupBeats: number;
}

/** The title block, key (after `transpose` half steps), views and instruments of a score. */
export async function scoreInfo(score: ScoreSource, transpose = 0): Promise<ScoreInfo> {
  await initCore();
  const bytes =
    bytesOf(score) ?? new TextEncoder().encode(typeof score === 'string' ? score : JSON.stringify(score));
  return JSON.parse(wasmScoreInfo(bytes, transpose)) as ScoreInfo;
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
