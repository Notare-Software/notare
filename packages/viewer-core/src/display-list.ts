/**
 * The display list produced by the shared Rust core (`notare-layout`).
 *
 * Coordinates are in staff spaces, x to the right and y down. Glyphs are SMuFL
 * code points; one font em is 4 staff spaces and a glyph's origin is on its
 * baseline. Keep these types in step with `crates/notare-layout/src/display.rs`.
 */

/** The display list format version these types describe. */
export const DISPLAY_LIST_VERSION = 1;

export interface DisplayList {
  version: number;
  width: number;
  height: number;
  items: DisplayItem[];
}

export type DisplayItem = GlyphItem | LineItem | TextItem;

export interface GlyphItem {
  kind: 'glyph';
  codepoint: number;
  x: number;
  y: number;
}

export interface LineItem {
  kind: 'line';
  x1: number;
  y1: number;
  x2: number;
  y2: number;
  thickness: number;
}

export interface TextItem {
  kind: 'text';
  text: string;
  x: number;
  y: number;
  size: number;
  align: 'start' | 'center' | 'end';
  style: 'sectionName' | 'chordSymbol' | 'lyric' | 'instrumentName';
}
