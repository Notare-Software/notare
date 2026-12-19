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
    fillText: (text: string, x: number, y: number) => calls.push(`fillText ${text} ${x} ${y} ${ctx.font}`),
  };
  return { ctx: ctx as unknown as PaintContext, calls };
}

const list: DisplayList = {
  version: 1,
  width: 20,
  height: 10,
  items: [
    { kind: 'line', x1: 0, y1: 1, x2: 10, y2: 1, thickness: 0.125 },
    { kind: 'glyph', codepoint: 0xe0a4, x: 2, y: 3 },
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
      'fillText Verse 0 0 bold 12px Inter',
      'restore',
    ]);
  });

  it('refuses an unknown display list version', () => {
    const { ctx } = recorder();
    expect(() => paintDisplayList(ctx, { ...list, version: 99 }, { staffSpace: 8 })).toThrow(/version 99/);
  });
});
