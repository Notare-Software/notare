import { describe, expect, it } from 'vitest';
import { paintDisplayList, type PaintContext } from './paint.js';
import type { DisplayList } from './display-list.js';

function recorder() {
  const calls: string[] = [];
  const ctx = {
    font: '',
    fillStyle: '',
    strokeStyle: '',
    lineWidth: 1,
    lineCap: 'butt',
    textAlign: 'left',
    textBaseline: 'alphabetic',
    fontKerning: 'auto',
    save: () => calls.push('save'),
    restore: () => calls.push('restore'),
    beginPath: () => calls.push('beginPath'),
    moveTo: (x: number, y: number) => calls.push(`moveTo ${x} ${y}`),
    lineTo: (x: number, y: number) => calls.push(`lineTo ${x} ${y}`),
    stroke: () => calls.push(`stroke ${ctx.lineWidth}`),
    fill: () => calls.push('fill'),
    closePath: () => calls.push('closePath'),
    bezierCurveTo: (a: number, b: number, c: number, d: number, x: number, y: number) =>
      calls.push(`bezierCurveTo ${a} ${b} ${c} ${d} ${x} ${y}`),
    fillText: (text: string, x: number, y: number) => calls.push(`fillText ${text} ${x} ${y} ${ctx.font}`),
  };
  return { ctx: ctx as unknown as PaintContext, calls };
}

const list: DisplayList = {
  version: 2,
  width: 20,
  height: 10,
  items: [
    { kind: 'line', x1: 0, y1: 1, x2: 10, y2: 1, thickness: 0.125 },
    { kind: 'glyph', codepoint: 0xe0a4, x: 2, y: 3 },
    { kind: 'glyph', codepoint: 0xe0a4, x: 2, y: 3, scale: 0.5 },
    {
      kind: 'path',
      fill: true,
      ops: [
        { op: 'moveTo', x: 0, y: 0 },
        { op: 'cubicTo', x1: 1, y1: 1, x2: 2, y2: 1, x: 3, y: 0 },
        { op: 'lineTo', x: 0, y: 0 },
        { op: 'close' },
      ],
    },
    { kind: 'text', text: 'Verse', x: 0, y: 0, size: 1.5, align: 'start', style: 'sectionName' },
  ],
};

describe('paintDisplayList', () => {
  it('scales staff spaces to pixels', () => {
    const { ctx, calls } = recorder();
    paintDisplayList(ctx, list, { staffSpace: 8 });
    expect(calls).toEqual([
      'save',
      'beginPath',
      'moveTo 0 8',
      'lineTo 80 8',
      'stroke 1',
      'fillText \u{e0a4} 16 24 32px Bravura',
      'fillText \u{e0a4} 16 24 16px Bravura',
      'beginPath',
      'moveTo 0 0',
      'bezierCurveTo 8 8 16 8 24 0',
      'lineTo 0 0',
      'closePath',
      'fill',
      'fillText Verse 0 0 bold 12px Inter',
      'restore',
    ]);
  });

  it('refuses an unknown display list version', () => {
    const { ctx } = recorder();
    expect(() => paintDisplayList(ctx, { ...list, version: 99 }, { staffSpace: 8 })).toThrow(/version 99/);
  });
});
