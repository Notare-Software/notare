import {
  ChangeDetectionStrategy,
  Component,
  type ElementRef,
  computed,
  effect,
  input,
  viewChild,
} from '@angular/core';
import { type DisplayList, paintDisplayList } from '@notare/viewer-core';

/**
 * Paints a Notare display list.
 *
 * Phase 0 takes a ready display list. The inputs and outputs from the renderer
 * API in the product spec (target, transpose, instrumentPitch, layout, zoom,
 * theme, and play, pause and jumpTo) arrive in Phase 1, when the component
 * calls the shared core through `@notare/viewer-core`.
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
  /** The display list to paint, from the shared core's layout. */
  readonly displayList = input<DisplayList | null>(null);
  /** Pixels per staff space. */
  readonly staffSpace = input(8);

  private readonly canvas = viewChild.required<ElementRef<HTMLCanvasElement>>('canvas');
  private readonly size = computed(() => {
    const list = this.displayList();
    const s = this.staffSpace();
    return { width: list ? list.width * s : 0, height: list ? list.height * s : 0 };
  });

  constructor() {
    effect(() => {
      const canvas = this.canvas().nativeElement;
      const list = this.displayList();
      const { width, height } = this.size();
      const ratio = globalThis.devicePixelRatio || 1;
      canvas.style.width = `${width}px`;
      canvas.style.height = `${height}px`;
      canvas.width = Math.ceil(width * ratio);
      canvas.height = Math.ceil(height * ratio);
      const ctx = canvas.getContext('2d');
      if (!ctx || !list) return;
      ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
      paintDisplayList(ctx, list, { staffSpace: this.staffSpace() });
    });
  }
}
