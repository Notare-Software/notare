import {
  ChangeDetectionStrategy,
  Component,
  CUSTOM_ELEMENTS_SCHEMA,
  type ElementRef,
  effect,
  input,
  output,
  viewChild,
} from '@angular/core';
import type {
  DisplayList,
  EntryMark,
  JumpTarget,
  Layout,
  Position,
  ScoreSource,
  Theme,
} from '@notare/viewer-core';
import type { NotareViewerElement } from '@notare/viewer-core/element';
import '@notare/viewer-core/element';

/**
 * Shows a Notare score: lays it out with the shared core, paints it and
 * scrolls it along at the written tempo. It wraps the `<notare-viewer>` Web
 * Component from `@notare/viewer-core`, so both behave the same.
 *
 * Give it a height (for example `height: 100vh`): its size picks the
 * orientation (landscape shows Panorama, portrait Wrapped), the device class
 * and the line width.
 *
 * The selector is `notare-ng-viewer` so it never clashes with the
 * `<notare-viewer>` Web Component.
 */
@Component({
  selector: 'notare-ng-viewer',
  template: '<notare-viewer #viewer></notare-viewer>',
  styles: [
    ':host { display: block; overflow: hidden; } notare-viewer { width: 100%; height: 100%; }',
  ],
  schemas: [CUSTOM_ELEMENTS_SCHEMA],
  changeDetection: ChangeDetectionStrategy.OnPush,
})
export class NotareViewerComponent {
  /** The score: `score.json` text, a score object or `.notare` bytes. Takes precedence over `displayList`. */
  readonly score = input<ScoreSource | null>(null);
  /** A ready display list, painted as is when no `score` is given. */
  readonly displayList = input<DisplayList | null>(null);
  /** A view id or an instrument id; `null` shows the full score. */
  readonly target = input<string | null>(null);
  /** `true` shows each instrument at the pitch its player reads; `false` shows Concert Pitch. */
  readonly instrumentPitch = input(true);
  /** `true` draws the empty bars of one instrument's part as multi-bar rests. */
  readonly multiBarRests = input(true);
  /** Half steps up (+) or down (-) for the whole piece. */
  readonly transpose = input(0);
  /** `auto` follows the orientation; `panorama` or `wrapped` force one. */
  readonly layout = input<'auto' | 'panorama' | 'wrapped'>('auto');
  /** Staff size multiplier; `null` for the automatic size. */
  readonly zoom = input<number | null>(null);
  /** Pixels per staff space, overriding the automatic size and zoom. */
  readonly staffSpace = input<number | null>(null);
  /** `true` shows a thin line at the playing beat. */
  readonly showCursor = input(false);
  /** `system`, `light`, `dark` or `sepia`. */
  readonly theme = input<Theme>('system');

  /** The playing position: every frame while playing, and after a jump. */
  readonly position = output<Position>();
  /** Playing moved into another arrangement entry. */
  readonly sectionChange = output<EntryMark & { index: number }>();
  /** Playing reached the end of the song. */
  readonly ended = output<void>();
  /** The score could not be laid out. */
  readonly layoutError = output<unknown>();

  private readonly viewer = viewChild.required<ElementRef<NotareViewerElement>>('viewer');

  constructor() {
    effect((onCleanup) => {
      const el = this.viewer().nativeElement;
      const listeners: [string, (e: Event) => void][] = [
        ['position', (e) => this.position.emit((e as CustomEvent<Position>).detail)],
        ['sectionChange', (e) => this.sectionChange.emit((e as CustomEvent<EntryMark & { index: number }>).detail)],
        ['ended', () => this.ended.emit()],
        ['error', (e) => this.layoutError.emit((e as CustomEvent<unknown>).detail)],
      ];
      for (const [type, fn] of listeners) el.addEventListener(type, fn);
      onCleanup(() => {
        for (const [type, fn] of listeners) el.removeEventListener(type, fn);
      });
    });

    effect(() => {
      const el = this.viewer().nativeElement;
      setAttribute(el, 'target', this.target());
      setAttribute(el, 'concert-pitch', this.instrumentPitch() ? null : '');
      setAttribute(el, 'multi-bar-rests', this.multiBarRests() ? null : 'off');
      setAttribute(el, 'transpose', this.transpose() ? String(this.transpose()) : null);
      setAttribute(el, 'layout', this.layout() === 'auto' ? null : this.layout());
      setAttribute(el, 'zoom', this.zoom() === null ? null : String(this.zoom()));
      setAttribute(el, 'staff-space', this.staffSpace() === null ? null : String(this.staffSpace()));
      setAttribute(el, 'show-cursor', this.showCursor() ? '' : null);
      setAttribute(el, 'theme', this.theme());
    });

    effect(() => {
      const el = this.viewer().nativeElement;
      const score = this.score();
      if (score !== null) el.score = score;
      else el.displayList = this.displayList();
    });
  }

  /** The latest layout (display list and timeline), or `null`. */
  get currentLayout(): Layout | null {
    return this.viewer().nativeElement.layout;
  }

  /** True while auto-scroll is running. */
  get playing(): boolean {
    return this.viewer().nativeElement.playing;
  }

  /** Starts auto-scroll at the cursor. */
  play(): void {
    this.viewer().nativeElement.play();
  }

  pause(): void {
    this.viewer().nativeElement.pause();
  }

  /** Moves to an arrangement entry, bar or Rehearsal Mark. Returns `false` when there is no such place. */
  jumpTo(target: JumpTarget): boolean {
    return this.viewer().nativeElement.jumpTo(target);
  }

  /** Plays at a share of the written tempo: 0.9 is 90 %. */
  setTempoScale(scale: number): void {
    this.viewer().nativeElement.setTempoScale(scale);
  }
}

function setAttribute(el: HTMLElement, name: string, value: string | null): void {
  if (value === null) el.removeAttribute(name);
  else if (el.getAttribute(name) !== value) el.setAttribute(name, value);
}
