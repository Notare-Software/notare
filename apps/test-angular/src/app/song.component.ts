import { ChangeDetectionStrategy, Component, computed, inject, input, linkedSignal, resource, signal, viewChild } from '@angular/core';
import { RouterLink } from '@angular/router';
import { NotareViewerComponent, type Position } from '@notare/viewer-angular';
import { loadScore, loadSongs } from './songs';
import { ThemeService } from './theme';
import { ThemePickerComponent } from './theme-picker.component';

/** One song in the viewer, with Play, Pause and Rewind to try auto-scroll. */
@Component({
  selector: 'app-song',
  imports: [NotareViewerComponent, RouterLink, ThemePickerComponent],
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <header>
      <a routerLink="/">‹ Songs</a>
      <h1>{{ title() }}</h1>
      <app-theme-picker />
    </header>
    @if (failed()) {
      <p class="error" role="alert">This song could not be opened.</p>
    } @else {
      <notare-ng-viewer
        [score]="score.value() ?? null"
        [showCursor]="true"
        [theme]="theme()"
        (position)="onPosition($event)"
        (ended)="playing.set(false)"
        (layoutError)="layoutFailed.set(true)"
      />
      <footer>
        <button type="button" (click)="rewind()">
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5 5h2v14H5zM20 5v14L8 12z" /></svg>
          Rewind
        </button>
        <button type="button" class="primary" (click)="toggle()">
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <path [attr.d]="playing() ? 'M6 5h4v14H6zM14 5h4v14h-4z' : 'M7 4v16l13-8z'" />
          </svg>
          {{ playing() ? 'Pause' : 'Play' }}
        </button>
        <span class="bar">{{ barLabel() }}</span>
      </footer>
    }
  `,
  styles: `
    :host { display: flex; flex-direction: column; height: 100dvh; }
    header, footer { flex: none; display: flex; align-items: center; background: var(--raised); }
    header { gap: 16px; padding: 8px max(16px, env(safe-area-inset-right)) 8px max(16px, env(safe-area-inset-left)); border-bottom: 1px solid var(--border); }
    header a { flex: none; padding: 4px 0; color: var(--accent); text-decoration: none; }
    h1 { flex: 1; margin: 0; font-size: 16px; line-height: 24px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
    notare-ng-viewer { flex: 1; min-height: 0; }
    footer { justify-content: center; gap: 12px; padding: 8px 16px max(8px, env(safe-area-inset-bottom)); border-top: 1px solid var(--border); }
    button { display: flex; align-items: center; justify-content: center; gap: 8px; min-width: 108px; height: 44px; padding: 0 16px; border: 1px solid var(--border); border-radius: var(--notare-radius-panel); background: transparent; color: inherit; font: inherit; cursor: pointer; }
    button:hover { background: var(--hover); }
    .primary, .primary:hover { border-color: transparent; background: var(--accent); color: var(--on-accent); }
    svg { width: 20px; height: 20px; fill: currentColor; }
    .bar { min-width: 64px; font-variant-numeric: tabular-nums; color: var(--text-secondary); }
    .error { padding: 0 16px; color: var(--error); }
  `,
})
export class SongComponent {
  /** The song's id, from the address. */
  readonly id = input.required<string>();

  protected readonly theme = inject(ThemeService).theme;
  private readonly viewer = viewChild(NotareViewerComponent);
  private readonly songs = resource({ loader: loadSongs });
  protected readonly score = resource({ params: () => this.id(), loader: ({ params }) => loadScore(params) });

  protected readonly title = computed(() =>
    this.songs.hasValue() ? (this.songs.value().find((song) => song.id === this.id())?.title ?? this.id()) : '',
  );
  protected readonly layoutFailed = linkedSignal({ source: this.id, computation: () => false });
  protected readonly failed = computed(() => this.layoutFailed() || this.score.error() !== undefined);
  protected readonly playing = signal(false);
  private readonly bar = signal<number | null>(null);
  /** A pickup bar is number 0. */
  protected readonly barLabel = computed(() => {
    const bar = this.bar();
    return bar === null ? '' : bar === 0 ? 'Pickup' : `Bar ${bar}`;
  });

  protected toggle(): void {
    const viewer = this.viewer();
    if (!viewer) return;
    if (viewer.playing) viewer.pause();
    else viewer.play();
    // Play does nothing until the song is laid out, so ask the viewer.
    this.playing.set(viewer.playing);
  }

  /** Back to the very start, pickup bar included. A playing song plays on from there. */
  protected rewind(): void {
    this.viewer()?.jumpTo({ ms: 0 });
  }

  protected onPosition(position: Position): void {
    this.bar.set(position.bar);
  }
}
