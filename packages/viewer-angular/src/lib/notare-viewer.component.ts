import {
  ChangeDetectionStrategy,
  Component,
  type ElementRef,
  effect,
  input,
  output,
  signal,
  viewChild,
} from '@angular/core';
import { type DisplayList, layoutScore, loadFonts, paintDisplayList } from '@notare/viewer-core';

/**
 * Lays out a Notare score with the shared core and paints it.
 *
 * Give it a `score` (a score object or `score.json` text), or a ready
 * `displayList`. The remaining renderer inputs from the product spec
 * (transpose, layout, zoom, theme) and the playback API arrive in Phase 1.
 *
 * The selector is `notare-ng-viewer` so it never clashes with the
 * `<notare-viewer>` Web Component from `@notare/viewer-core`.
 */
@Component({
  selector: 'notare-ng-viewer',
  template: '<canvas #canvas></canvas>',
  styles: [':host { display: block; overflow: auto; } canvas { display: block; }'],
  changeDetection: ChangeDetectionStrategy.OnPush,
})
export class NotareViewerComponent {
  /** The score to show: a score object or `score.json` text. Takes precedence over `displayList`. */
  readonly score = input<string | object | null>(null);
  /** A ready display list, used when no `score` is given. */
  readonly displayList = input<DisplayList | null>(null);
  /** Pixels per staff space. */
  readonly staffSpace = input(8);
  /** A view id or an instrument id; `null` shows the full score. */
  readonly target = input<string | null>(null);
  /** `true` shows each instrument at the pitch its player reads; `false` shows Concert Pitch. */
  readonly instrumentPitch = input(true);

  /** Emits when the score cannot be laid out. */
  readonly layoutError = output<unknown>();

  private readonly canvas = viewChild.required<ElementRef<HTMLCanvasElement>>('canvas');
  private readonly laidOut = signal<DisplayList | null>(null);
  private request = 0;

  constructor() {
    effect(() => {
      const score = this.score();
      const target = this.target();
      const instrumentPitch = this.instrumentPitch();
      const request = ++this.request;
      if (score === null) {
        this.laidOut.set(null);
        return;
      }
      layoutScore(score, { instrumentPitch, ...(target ? { target } : {}) }).then(
        (layout) => {
          if (request === this.request) this.laidOut.set(layout.displayList);
        },
        (error: unknown) => {
          if (request !== this.request) return;
          this.laidOut.set(null);
          this.layoutError.emit(error);
        },
      );
    });

    effect(() => {
      const canvas = this.canvas().nativeElement;
      const list = this.laidOut() ?? this.displayList();
      const s = this.staffSpace();
      void loadFonts().then(() => paint(canvas, list, s));
    });
  }
}

function paint(canvas: HTMLCanvasElement, list: DisplayList | null, staffSpace: number): void {
  const width = list ? list.width * staffSpace : 0;
  const height = list ? list.height * staffSpace : 0;
  const ratio = globalThis.devicePixelRatio || 1;
  canvas.style.width = `${width}px`;
  canvas.style.height = `${height}px`;
  canvas.width = Math.ceil(width * ratio);
  canvas.height = Math.ceil(height * ratio);
  const ctx = canvas.getContext('2d');
  if (!ctx || !list) return;
  ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
  paintDisplayList(ctx, list, { staffSpace });
}
