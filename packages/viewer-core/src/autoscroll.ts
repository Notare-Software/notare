import type { Layout, Timeline } from './display-list.js';

/** A moment and how far along the scrolling direction its music is, in staff spaces. */
interface TrackPoint {
  ms: number;
  at: number;
}

/** Where the music is at each moment, along the direction the layout scrolls. */
function trackOf(mode: Layout['mode'], timeline: Timeline): TrackPoint[] {
  if (mode === 'panorama') return timeline.points.map((p) => ({ ms: p.ms, at: p.x }));
  // Wrapped: down through each line in the time that line lasts.
  const track: TrackPoint[] = [];
  let line = -1;
  for (const p of timeline.points) {
    if (p.line === line) continue;
    line = p.line;
    track.push({ ms: p.ms, at: timeline.lines[line]?.top ?? 0 });
  }
  const last = timeline.lines[line];
  if (last) track.push({ ms: timeline.totalMs, at: last.bottom });
  return track;
}

/** Reads `to` where `from` is `value`, evenly between the points and clamped to their ends. */
function interpolate(track: TrackPoint[], from: 'ms' | 'at', to: 'ms' | 'at', value: number): number {
  const first = track[0];
  if (!first) return 0;
  if (value <= first[from]) return first[to];
  for (let i = 1; i < track.length; i++) {
    const a = track[i - 1]!;
    const b = track[i]!;
    if (value < b[from]) return a[to] + ((b[to] - a[to]) * (value - a[from])) / (b[from] - a[from]);
  }
  return track[track.length - 1]![to];
}

/**
 * Auto-scroll at one steady pace.
 *
 * The focal point is halfway across the view (halfway down in Wrapped). The
 * view waits at the start until the music reaches the focal point, then moves
 * evenly, so that the end of the song would reach the focal point as the song
 * ends. The pace is worked out again from each place the reader jumps or
 * scrolls to. The view itself stops at the end of the content.
 *
 * Offsets are in pixels, times in milliseconds at the written tempo.
 */
export class AutoScroll {
  readonly #track: TrackPoint[];
  readonly #scale: number;
  readonly #focal: number;
  readonly #totalMs: number;
  /** The view stands at `offset` until `ms`, then moves by `pace` pixels per millisecond. */
  #plan = { ms: 0, offset: 0, pace: 0 };

  /** `viewLength` is the view's width (Panorama) or height (Wrapped) in pixels. */
  constructor(layout: Pick<Layout, 'mode' | 'timeline'>, staffSpace: number, viewLength: number) {
    this.#track = trackOf(layout.mode, layout.timeline);
    this.#scale = staffSpace;
    this.#focal = viewLength / 2;
    this.#totalMs = layout.timeline.totalMs;
    this.startAt(0);
  }

  /** Plans the pace from a moment, with its music at the focal point. Returns the offset there. */
  startAt(ms: number): number {
    const waitUntil = this.#msAtFocal(0);
    if (ms <= waitUntil) this.#planFrom(waitUntil, 0);
    else this.#planFrom(ms, interpolate(this.#track, 'ms', 'at', ms) * this.#scale - this.#focal);
    return this.offsetAt(ms);
  }

  /**
   * Plans the pace from where the reader scrolled to. Returns the moment of
   * the music at the focal point there, or 0 at the start of the song.
   */
  startFrom(offset: number): number {
    if (offset < 1) {
      this.startAt(0);
      return 0;
    }
    const ms = this.#msAtFocal(offset);
    this.#planFrom(ms, offset);
    return ms;
  }

  /** Where the view is at a moment. The end of the content may come earlier. */
  offsetAt(ms: number): number {
    const { ms: from, offset, pace } = this.#plan;
    return Math.max(0, offset + Math.max(0, ms - from) * pace);
  }

  #msAtFocal(offset: number): number {
    return interpolate(this.#track, 'at', 'ms', (offset + this.#focal) / this.#scale);
  }

  #planFrom(ms: number, offset: number): void {
    const end = (this.#track[this.#track.length - 1]?.at ?? 0) * this.#scale - this.#focal;
    const left = this.#totalMs - ms;
    this.#plan = { ms, offset, pace: left > 0 ? Math.max(0, end - offset) / left : 0 };
  }
}
