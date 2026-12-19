import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import type { Layout } from './display-list.js';
import { autoScrollTarget, jumpTargetMs, Playback, positionAt } from './playback.js';

const root = new URL('../../../', import.meta.url);
const load = (name: string): Layout =>
  JSON.parse(readFileSync(new URL(`fixtures/display-lists/${name}.json`, root), 'utf8')) as Layout;

describe('positionAt', () => {
  const { timeline } = load('harbor-lights-desktop');

  it('starts at the first point and ends at the last', () => {
    const first = timeline.points[0]!;
    expect(positionAt(timeline, -5)).toMatchObject({ ms: 0, x: first.x, bar: first.bar, beat: 1 });
    const end = positionAt(timeline, timeline.totalMs + 1000)!;
    expect(end.ms).toBe(timeline.totalMs);
    expect(end.x).toBe(timeline.points.at(-1)!.x);
  });

  it('moves x evenly between points and only forward on a line', () => {
    const [a, b] = [timeline.points[1]!, timeline.points[2]!];
    const mid = positionAt(timeline, (a.ms + b.ms) / 2)!;
    expect(mid.x).toBeCloseTo((a.x + b.x) / 2, 5);
    let last = -Infinity;
    for (let ms = 0; ms <= timeline.totalMs; ms += 50) {
      const p = positionAt(timeline, ms)!;
      expect(p.x).toBeGreaterThanOrEqual(last - 1e-6);
      last = p.x;
    }
  });

  it('follows the lines of a wrapped layout', () => {
    const wrapped = load('harbor-lights-phone');
    expect(wrapped.mode).toBe('wrapped');
    const lines = new Set<number>();
    for (let ms = 0; ms <= wrapped.timeline.totalMs; ms += 100) lines.add(positionAt(wrapped.timeline, ms)!.line);
    expect(lines.size).toBe(wrapped.timeline.lines.length);
  });
});

describe('jumpTargetMs', () => {
  const { timeline } = load('harbor-lights-desktop');

  it('finds entries, sections, bars and Rehearsal Marks', () => {
    expect(jumpTargetMs(timeline, { section: 'a-verse2' })).toBe(timeline.entries[3]!.ms);
    expect(jumpTargetMs(timeline, { section: 'sec-verse' })).toBe(timeline.entries[1]!.ms);
    expect(jumpTargetMs(timeline, { bar: 3 })).toBe(timeline.bars.find((b) => b.number === 3)!.ms);
    expect(jumpTargetMs(timeline, { rehearsalMark: 'B' })).toBe(timeline.entries[2]!.ms);
    expect(jumpTargetMs(timeline, { section: 'nope' })).toBeUndefined();
    expect(jumpTargetMs(timeline, { ms: -1 })).toBe(0);
  });
});

describe('Playback', () => {
  const { timeline } = load('harbor-lights-desktop');

  function clock() {
    let now = 0;
    return { now: () => now, advance: (ms: number) => (now += ms) };
  }

  it('plays, pauses and scales the tempo', () => {
    const c = clock();
    const p = new Playback(timeline, c.now);
    p.play();
    c.advance(1000);
    expect(p.ms).toBe(1000);
    p.pause();
    c.advance(1000);
    expect(p.ms).toBe(1000);
    p.setTempoScale(0.5);
    p.play();
    c.advance(1000);
    expect(p.ms).toBe(1500);
    expect(() => p.setTempoScale(0)).toThrow(RangeError);
  });

  it('emits position, sectionChange and ended', () => {
    const c = clock();
    const p = new Playback(timeline, c.now);
    const sections: string[] = [];
    let positions = 0;
    let ended = 0;
    p.on('sectionChange', (e) => sections.push(e.id));
    const stop = p.on('position', () => positions++);
    p.on('ended', () => ended++);
    p.play();
    for (let t = 0; t < timeline.totalMs + 500; t += 250) {
      c.advance(250);
      p.update();
    }
    expect(sections).toEqual(timeline.entries.map((e) => e.id));
    expect(ended).toBe(1);
    expect(p.playing).toBe(false);
    stop();
    const before = positions;
    p.update();
    expect(positions).toBe(before);
    // Play again from the start after the end.
    p.play();
    expect(p.ms).toBe(0);
  });

  it('jumps and keeps its time across a new timeline', () => {
    const c = clock();
    const p = new Playback(timeline, c.now);
    expect(p.jumpTo({ rehearsalMark: 'B' })).toBe(true);
    expect(p.position!.entry).toBe(2);
    expect(p.jumpTo({ bar: 999 })).toBe(false);
    const ms = p.ms;
    p.timeline = load('harbor-lights-phone').timeline;
    expect(p.ms).toBe(ms);
    expect(p.position!.bar).toBe(positionAt(timeline, ms)!.bar);
  });
});

describe('autoScrollTarget', () => {
  it('keeps the beat one third in on Panorama', () => {
    const layout = load('harbor-lights-desktop');
    const pos = positionAt(layout.timeline, layout.timeline.totalMs / 2)!;
    const t = autoScrollTarget('panorama', layout.timeline, pos, 10, { width: 900, height: 600 });
    expect(t.left).toBeCloseTo(pos.x * 10 - 300, 5);
    expect(t.top).toBeNull();
    expect(autoScrollTarget('panorama', layout.timeline, positionAt(layout.timeline, 0)!, 10, { width: 900, height: 600 }).left).toBe(0);
  });

  it('moves the current line into the top third on Wrapped', () => {
    const layout = load('harbor-lights-phone');
    const pos = positionAt(layout.timeline, layout.timeline.totalMs)!;
    const t = autoScrollTarget('wrapped', layout.timeline, pos, 6, { width: 390, height: 600 });
    expect(t.top).toBeCloseTo(layout.timeline.lines[pos.line]!.top * 6 - 100, 5);
    expect(t.left).toBeNull();
  });
});
