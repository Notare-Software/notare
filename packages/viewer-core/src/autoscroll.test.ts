import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { AutoScroll } from './autoscroll.js';
import type { Layout } from './display-list.js';
import { positionAt } from './playback.js';

const root = new URL('../../../', import.meta.url);
const load = (name: string): Layout =>
  JSON.parse(readFileSync(new URL(`fixtures/display-lists/${name}.json`, root), 'utf8')) as Layout;

describe('AutoScroll in Panorama', () => {
  const layout = load('harbor-lights-desktop');
  const { timeline } = layout;
  const width = 900;
  const x = (ms: number) => positionAt(timeline, ms)!.x * 10;

  it('waits until the beat is halfway across, then keeps one pace', () => {
    const scroll = new AutoScroll(layout, 10, width);
    let start = 0;
    while (x(start) < width / 2) start += 10;
    expect(scroll.offsetAt(0)).toBe(0);
    expect(scroll.offsetAt(start - 20)).toBe(0);
    const steps: number[] = [];
    for (let ms = start; ms + 100 <= timeline.totalMs; ms += 100) steps.push(scroll.offsetAt(ms + 100) - scroll.offsetAt(ms));
    for (const step of steps) expect(step).toBeCloseTo(steps[0]!, 5);
    expect(steps[0]).toBeGreaterThan(0);
  });

  it('has the end of the song at the focal point as it ends', () => {
    const scroll = new AutoScroll(layout, 10, width);
    expect(scroll.offsetAt(timeline.totalMs)).toBeCloseTo(x(timeline.totalMs) - width / 2, 5);
  });

  it('puts a jump at the focal point and paces the rest from there', () => {
    const scroll = new AutoScroll(layout, 10, width);
    const ms = timeline.totalMs / 2;
    expect(scroll.startAt(ms)).toBeCloseTo(x(ms) - width / 2, 5);
    expect(scroll.offsetAt(timeline.totalMs)).toBeCloseTo(x(timeline.totalMs) - width / 2, 5);
    expect(scroll.startAt(0)).toBe(0);
  });

  it('goes on from where the reader scrolls to, or from the very start', () => {
    const scroll = new AutoScroll(layout, 10, width);
    const ms = scroll.startFrom(800);
    expect(x(ms)).toBeCloseTo(800 + width / 2, 1);
    expect(scroll.offsetAt(ms)).toBe(800);
    expect(scroll.offsetAt(ms + 1000)).toBeGreaterThan(800);
    expect(scroll.startFrom(0)).toBe(0);
    expect(scroll.offsetAt(0)).toBe(0);
  });

  it('stands still when the whole song fits before the focal point', () => {
    const scroll = new AutoScroll(layout, 10, 10_000);
    expect(scroll.offsetAt(timeline.totalMs)).toBe(0);
  });
});

describe('AutoScroll in Wrapped', () => {
  it('waits for the middle of the view, then moves down at one pace', () => {
    const layout = load('harbor-lights-phone');
    const { timeline } = layout;
    const scroll = new AutoScroll(layout, 6, 600);
    expect(scroll.offsetAt(0)).toBe(0);
    const end = timeline.lines.at(-1)!.bottom * 6 - 300;
    expect(scroll.offsetAt(timeline.totalMs)).toBeCloseTo(end, 5);
    const [a, b, c] = [0.6, 0.7, 0.8].map((t) => scroll.offsetAt(timeline.totalMs * t));
    expect(b! - a!).toBeCloseTo(c! - b!, 5);
    expect(b).toBeGreaterThan(a!);
  });
});
