import type { EntryMark, Timeline } from './display-list.js';

/** Where the song is: a moment and where it is drawn. */
export interface Position {
  /** Milliseconds from the start of the song at the written tempo. */
  ms: number;
  /** x in staff spaces. */
  x: number;
  /** Index into {@link Timeline.lines}. */
  line: number;
  /** Index into {@link Timeline.entries}. */
  entry: number;
  /** Global bar number. */
  bar: number;
  /** Beat in the bar, from 1 (whole beats). */
  beat: number;
}

/** Where {@link Playback.jumpTo} goes. */
export type JumpTarget =
  /** An arrangement entry id, or a section id (its first entry). */
  | { section: string }
  /** A global bar number. */
  | { bar: number }
  /** A Rehearsal Mark's text. */
  | { rehearsalMark: string }
  /** Milliseconds from the start at the written tempo. */
  | { ms: number };

/** The events {@link Playback} emits. */
export interface PlaybackEvents {
  /** The position moved: every frame while playing, and after a jump. */
  position: Position;
  /** Playing moved into another arrangement entry. */
  sectionChange: EntryMark & { index: number };
  /** Playing reached the end of the song. */
  ended: undefined;
}

/** The position at `ms`: x moves evenly between the timeline's points. */
export function positionAt(timeline: Timeline, ms: number): Position | null {
  const points = timeline.points;
  if (points.length === 0) return null;
  const t = Math.min(Math.max(ms, 0), timeline.totalMs);
  // The last point at or before t.
  let lo = 0;
  let hi = points.length - 1;
  while (lo < hi) {
    const mid = (lo + hi + 1) >> 1;
    if (points[mid]!.ms <= t) lo = mid;
    else hi = mid - 1;
  }
  const a = points[lo]!;
  const b = points[lo + 1];
  let x = a.x;
  let beat = a.beat;
  if (b && b.line === a.line && b.ms > a.ms) {
    const f = (t - a.ms) / (b.ms - a.ms);
    x = a.x + (b.x - a.x) * f;
    if (b.bar === a.bar) beat = a.beat + (b.beat - a.beat) * f;
  }
  return { ms: t, x, line: a.line, entry: a.entry, bar: a.bar, beat: Math.floor(beat + 1e-9) };
}

/** Milliseconds where a jump target starts, or `undefined` when the song has no such place. */
export function jumpTargetMs(timeline: Timeline, target: JumpTarget): number | undefined {
  if ('ms' in target) return Math.min(Math.max(target.ms, 0), timeline.totalMs);
  if ('section' in target) {
    const entry =
      timeline.entries.find((e) => e.id === target.section) ??
      timeline.entries.find((e) => e.sectionId === target.section);
    return entry?.ms;
  }
  if ('bar' in target) return timeline.bars.find((b) => b.number === target.bar)?.ms;
  return timeline.rehearsalMarks.find((m) => m.text === target.rehearsalMark)?.ms;
}

/**
 * The playback clock behind auto-scroll: play, pause, jump and tempo scale
 * over a layout's timeline. It does not schedule frames; call {@link update}
 * from an animation frame loop. In v1 it makes no sound.
 */
export class Playback {
  #timeline: Timeline;
  #now: () => number;
  #playing = false;
  #ms = 0;
  #startedAt = 0;
  #startMs = 0;
  #tempoScale = 1;
  #entry = -1;
  #listeners: { [K in keyof PlaybackEvents]: Set<(e: PlaybackEvents[K]) => void> } = {
    position: new Set(),
    sectionChange: new Set(),
    ended: new Set(),
  };

  /** `now` returns milliseconds; it defaults to `performance.now`. */
  constructor(timeline: Timeline, now: () => number = () => performance.now()) {
    this.#timeline = timeline;
    this.#now = now;
  }

  get timeline(): Timeline {
    return this.#timeline;
  }

  /** Swaps in a new timeline (after a re-layout), keeping the time. */
  set timeline(timeline: Timeline) {
    this.#sync();
    this.#timeline = timeline;
    this.#ms = Math.min(this.#ms, timeline.totalMs);
    this.#restart();
  }

  get playing(): boolean {
    return this.#playing;
  }

  /** The current time in milliseconds at the written tempo. */
  get ms(): number {
    this.#sync();
    return this.#ms;
  }

  get tempoScale(): number {
    return this.#tempoScale;
  }

  /** The current position, or `null` for an empty song. */
  get position(): Position | null {
    return positionAt(this.#timeline, this.ms);
  }

  /** Listens to an event; returns a function that stops listening. */
  on<K extends keyof PlaybackEvents>(type: K, listener: (e: PlaybackEvents[K]) => void): () => void {
    this.#listeners[type].add(listener);
    return () => this.#listeners[type].delete(listener);
  }

  /** Starts moving from the current position; from the start when at the end. */
  play(): void {
    if (this.#playing) return;
    if (this.#ms >= this.#timeline.totalMs) this.#ms = 0;
    this.#playing = true;
    this.#restart();
    this.update();
  }

  pause(): void {
    this.#sync();
    this.#playing = false;
  }

  /** Moves to a target. Returns `false` when the song has no such place. */
  jumpTo(target: JumpTarget): boolean {
    const ms = jumpTargetMs(this.#timeline, target);
    if (ms === undefined) return false;
    this.#ms = ms;
    this.#restart();
    this.update();
    return true;
  }

  /** Plays at a share of the written tempo: 0.9 is 90 %. */
  setTempoScale(scale: number): void {
    if (!(scale > 0) || !Number.isFinite(scale)) throw new RangeError(`tempo scale must be positive, got ${scale}`);
    this.#sync();
    this.#tempoScale = scale;
    this.#restart();
  }

  /** Advances the clock and emits events. Call once per frame. */
  update(): Position | null {
    this.#sync();
    const position = positionAt(this.#timeline, this.#ms);
    if (!position) return null;
    if (position.entry !== this.#entry) {
      this.#entry = position.entry;
      const entry = this.#timeline.entries[position.entry];
      if (entry) this.#emit('sectionChange', { ...entry, index: position.entry });
    }
    this.#emit('position', position);
    if (this.#playing && this.#ms >= this.#timeline.totalMs) {
      this.#playing = false;
      this.#emit('ended', undefined);
    }
    return position;
  }

  #sync(): void {
    if (!this.#playing) return;
    const ms = this.#startMs + (this.#now() - this.#startedAt) * this.#tempoScale;
    this.#ms = Math.min(ms, this.#timeline.totalMs);
  }

  #restart(): void {
    this.#startMs = this.#ms;
    this.#startedAt = this.#now();
  }

  #emit<K extends keyof PlaybackEvents>(type: K, event: PlaybackEvents[K]): void {
    for (const listener of this.#listeners[type]) listener(event);
  }
}

/**
 * Where auto-scroll puts the view for a position, in pixels: Panorama keeps
 * the beat one third in from the left; Wrapped moves the current line into
 * the top third, so the next line is in view below it. `null` leaves that
 * axis alone. The result is clamped at 0.
 */
export function autoScrollTarget(
  mode: 'panorama' | 'wrapped',
  timeline: Timeline,
  position: Position,
  staffSpace: number,
  viewport: { width: number; height: number },
): { left: number | null; top: number | null } {
  if (mode === 'panorama') {
    return { left: Math.max(0, position.x * staffSpace - viewport.width / 3), top: null };
  }
  const line = timeline.lines[position.line];
  if (!line) return { left: null, top: null };
  return { left: null, top: Math.max(0, line.top * staffSpace - viewport.height / 6) };
}
