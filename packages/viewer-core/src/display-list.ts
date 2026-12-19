/**
 * The display list and layout produced by the shared Rust core (`notare-layout`).
 *
 * Coordinates are in staff spaces, x to the right and y down. Glyphs are SMuFL
 * code points; one font em is 4 staff spaces (times the glyph's `scale`) and a
 * glyph's origin is on its baseline. Keep these types in step with
 * `crates/notare-layout/src/display.rs` and `lib.rs`.
 */

/** The display list format version these types describe. */
export const DISPLAY_LIST_VERSION = 2;

export interface DisplayList {
  version: number;
  width: number;
  height: number;
  items: DisplayItem[];
}

export type DisplayItem = GlyphItem | LineItem | PathItem | TextItem;

export interface GlyphItem {
  kind: 'glyph';
  codepoint: number;
  x: number;
  y: number;
  /** Size relative to the normal music font size; 1 when omitted. */
  scale?: number;
}

export interface LineItem {
  kind: 'line';
  x1: number;
  y1: number;
  x2: number;
  y2: number;
  thickness: number;
}

export type PathOp =
  | { op: 'moveTo'; x: number; y: number }
  | { op: 'lineTo'; x: number; y: number }
  | { op: 'cubicTo'; x1: number; y1: number; x2: number; y2: number; x: number; y: number }
  | { op: 'close' };

/** Beams, slurs and ties: filled, or stroked at `thickness`. */
export interface PathItem {
  kind: 'path';
  ops: PathOp[];
  fill: boolean;
  thickness?: number;
}

export type TextStyle =
  | 'sectionName'
  | 'chordSymbol'
  | 'lyric'
  | 'instrumentName'
  | 'tempo'
  | 'rehearsalMark'
  | 'expression'
  | 'technique'
  | 'plain'
  | 'barNumber';

/** Text styles set in bold. */
export const BOLD_STYLES: ReadonlySet<TextStyle> = new Set(['sectionName', 'tempo', 'rehearsalMark']);

export interface TextItem {
  kind: 'text';
  text: string;
  x: number;
  y: number;
  size: number;
  align: 'start' | 'center' | 'end';
  style: TextStyle;
}

/** A moment of the song and where it is drawn. */
export interface TimePoint {
  ms: number;
  x: number;
  line: number;
  entry: number;
  bar: number;
  beat: number;
}

export interface LineBox {
  top: number;
  bottom: number;
  left: number;
  right: number;
}

export interface EntryMark {
  id: string;
  sectionId: string;
  name: string;
  ms: number;
  endMs: number;
  bar: number;
}

/** Maps playback time to positions in the display list. */
export interface Timeline {
  totalMs: number;
  points: TimePoint[];
  lines: LineBox[];
  entries: EntryMark[];
  bars: { number: number; ms: number }[];
  rehearsalMarks: { text: string; ms: number }[];
}

/** A laid-out score. */
export interface Layout {
  /** Pixels per staff space the renderer should use. */
  staffSpace: number;
  mode: 'panorama' | 'wrapped';
  displayList: DisplayList;
  timeline: Timeline;
}
