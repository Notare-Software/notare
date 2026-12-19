import { BOLD_STYLES, DISPLAY_LIST_VERSION, type DisplayList } from './display-list.js';
import { MUSIC_FONT, TEXT_FONT } from './fonts.js';

/** The parts of `CanvasRenderingContext2D` the painter uses. */
export type PaintContext = Pick<
  CanvasRenderingContext2D,
  | 'save'
  | 'restore'
  | 'beginPath'
  | 'moveTo'
  | 'lineTo'
  | 'stroke'
  | 'fill'
  | 'bezierCurveTo'
  | 'closePath'
  | 'fillText'
  | 'font'
  | 'fillStyle'
  | 'strokeStyle'
  | 'lineWidth'
  | 'lineCap'
  | 'textAlign'
  | 'textBaseline'
  | 'fontKerning'
>;

export interface PaintOptions {
  /** Pixels per staff space. */
  staffSpace: number;
  /** Ink colour. Defaults to black. */
  color?: string;
  /** CSS font family of the SMuFL music font. Defaults to Bravura. */
  musicFont?: string;
  /** CSS font family for section names, Chord Symbols and lyrics. Defaults to Inter. */
  textFont?: string;
}

/** Paints a display list onto a 2D canvas context, with (0, 0) at the top left. */
export function paintDisplayList(ctx: PaintContext, list: DisplayList, options: PaintOptions): void {
  if (list.version !== DISPLAY_LIST_VERSION) {
    throw new Error(`Unsupported display list version ${list.version}; expected ${DISPLAY_LIST_VERSION}`);
  }
  const s = options.staffSpace;
  const color = options.color ?? '#000';
  const musicFamily = options.musicFont ?? MUSIC_FONT;
  const musicFont = `${4 * s}px ${musicFamily}`;
  const textFont = options.textFont ?? TEXT_FONT;

  ctx.save();
  ctx.fillStyle = color;
  ctx.strokeStyle = color;
  ctx.lineCap = 'butt';
  ctx.textBaseline = 'alphabetic';
  // Every renderer sets text glyph by glyph without kerning, so they all match.
  ctx.fontKerning = 'none';
  for (const item of list.items) {
    switch (item.kind) {
      case 'line':
        ctx.lineWidth = item.thickness * s;
        ctx.beginPath();
        ctx.moveTo(item.x1 * s, item.y1 * s);
        ctx.lineTo(item.x2 * s, item.y2 * s);
        ctx.stroke();
        break;
      case 'path':
        ctx.beginPath();
        for (const op of item.ops) {
          switch (op.op) {
            case 'moveTo':
              ctx.moveTo(op.x * s, op.y * s);
              break;
            case 'lineTo':
              ctx.lineTo(op.x * s, op.y * s);
              break;
            case 'cubicTo':
              ctx.bezierCurveTo(op.x1 * s, op.y1 * s, op.x2 * s, op.y2 * s, op.x * s, op.y * s);
              break;
            case 'close':
              ctx.closePath();
              break;
          }
        }
        if (item.fill) {
          ctx.fill();
        } else {
          ctx.lineWidth = (item.thickness ?? 0) * s;
          ctx.stroke();
        }
        break;
      case 'glyph':
        ctx.font = item.scale === undefined || item.scale === 1 ? musicFont : `${4 * s * item.scale}px ${musicFamily}`;
        ctx.textAlign = 'left';
        ctx.fillText(String.fromCodePoint(item.codepoint), item.x * s, item.y * s);
        break;
      case 'text': {
        const weight = BOLD_STYLES.has(item.style) ? 'bold ' : '';
        ctx.font = `${weight}${item.size * s}px ${textFont}`;
        ctx.textAlign = item.align === 'start' ? 'left' : item.align === 'end' ? 'right' : 'center';
        ctx.fillText(item.text, item.x * s, item.y * s);
        break;
      }
    }
  }
  ctx.restore();
}
