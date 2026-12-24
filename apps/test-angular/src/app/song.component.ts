import { ChangeDetectionStrategy, Component, computed, DestroyRef, inject, input, linkedSignal, resource, signal, viewChild } from '@angular/core';
import { RouterLink } from '@angular/router';
import { NotareViewerComponent, type Position } from '@notare/viewer-angular';
import { scoreInfo } from '@notare/viewer-core';
import { CountOff } from './count-off';
import { SettingsService } from './settings';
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
      <div class="music">
        <notare-ng-viewer
          [score]="score.value() ?? null"
          [showCursor]="settings.cursor()"
          [theme]="theme()"
          (position)="onPosition($event)"
          (ended)="playing.set(false)"
          (layoutError)="layoutFailed.set(true)"
        />
        @if (count.beat(); as beat) {
          <div class="count" aria-live="assertive">{{ beat }}</div>
        }
      </div>
      <footer>
        <button type="button" (click)="rewind()" title="Rewind">
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5 5h2v14H5zM20 5v14L8 12z" /></svg>
          <span class="label">Rewind</span>
        </button>
        <button type="button" class="primary" (click)="toggle()">
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <path [attr.d]="running() ? 'M6 5h4v14H6zM14 5h4v14h-4z' : 'M7 4v16l13-8z'" />
          </svg>
          {{ running() ? 'Pause' : 'Play' }}
        </button>
        <button type="button" title="Cursor" [attr.aria-pressed]="settings.cursor()" (click)="settings.cursor.set(!settings.cursor())">
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M2 7h20v1H2zM2 12h20v1H2zM2 17h20v1H2zM11 2h3v21h-3z" /></svg>
          <span class="label">Cursor</span>
        </button>
        @if (start()) {
          <button type="button" title="Count-off" [attr.aria-pressed]="settings.countOff()" (click)="toggleCountOff()">
            <span class="digits" aria-hidden="true">123</span>
            <span class="label">Count-off</span>
          </button>
        }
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
    .music { position: relative; flex: 1; min-height: 0; }
    notare-ng-viewer { height: 100%; }
    .count { position: absolute; inset: 0; display: grid; place-items: center; pointer-events: none; font-size: min(50vh, 50vw); font-weight: 700; line-height: 1; color: #808080; opacity: 0.6; }
    footer { justify-content: center; gap: 12px; padding: 8px 16px max(8px, env(safe-area-inset-bottom)); border-top: 1px solid var(--border); }
    button { display: flex; align-items: center; justify-content: center; gap: 8px; min-width: 108px; height: 44px; padding: 0 16px; border: 1px solid var(--border); border-radius: var(--notare-radius-panel); background: transparent; color: inherit; font: inherit; cursor: pointer; }
    button:hover { background: var(--hover); }
    button[aria-pressed] { min-width: 0; }
    button[aria-pressed='true'] { border-color: var(--accent); background: var(--accent-tint); color: var(--accent); }
    .digits { font-size: 14px; font-weight: 700; letter-spacing: 1px; }
    .primary, .primary:hover { border-color: transparent; background: var(--accent); color: var(--on-accent); }
    svg { width: 20px; height: 20px; fill: currentColor; }
    .bar { min-width: 64px; font-variant-numeric: tabular-nums; color: var(--text-secondary); }
    @media (max-width: 640px) {
      footer { gap: 8px; padding-left: 8px; padding-right: 8px; }
      button:not(.primary) { width: 48px; min-width: 0; padding: 0; }
      .label { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
    }
    .error { padding: 0 16px; color: var(--error); }
  `,
})
export class SongComponent {
  /** The song's id, from the address. */
  readonly id = input.required<string>();

  protected readonly settings = inject(SettingsService);
  protected readonly theme = inject(ThemeService).theme;
  private readonly viewer = viewChild(NotareViewerComponent);
  private readonly songs = resource({ loader: loadSongs });
  protected readonly score = resource({ params: () => this.id(), loader: ({ params }) => loadScore(params) });

  protected readonly title = computed(() =>
    this.songs.hasValue() ? (this.songs.value().find((song) => song.id === this.id())?.title ?? this.id()) : '',
  );
  protected readonly layoutFailed = linkedSignal({ source: this.id, computation: () => false });
  protected readonly failed = computed(() => this.layoutFailed() || this.score.error() !== undefined);
  private readonly info = resource({
    params: () => (this.score.hasValue() ? this.score.value() : undefined),
    loader: ({ params }) => scoreInfo(params),
  });

  /** The meter and tempo to count off, or `null` when the song has no tempo. */
  protected readonly start = computed(() => (this.info.hasValue() ? this.info.value().start : null));

  protected readonly playing = signal(false);
  protected readonly count = new CountOff();
  /** Playing, or about to: the button says Pause. */
  protected readonly running = computed(() => this.playing() || this.count.beat() !== null);
  /** The playing position in milliseconds. */
  private ms = 0;
  private readonly bar = signal<number | null>(null);
  /** A pickup bar is number 0. */
  protected readonly barLabel = computed(() => {
    const bar = this.bar();
    return bar === null ? '' : bar === 0 ? 'Pickup' : `Bar ${bar}`;
  });

  constructor() {
    inject(DestroyRef).onDestroy(() => this.count.stop());
  }

  protected toggle(): void {
    const viewer = this.viewer();
    // Nothing to play until the song is laid out.
    const layout = viewer?.currentLayout;
    if (!viewer || !layout) return;
    // After the end, Play starts over.
    const fromStart = this.ms === 0 || this.ms >= layout.timeline.totalMs;
    if (this.count.beat() !== null) this.count.stop();
    else if (viewer.playing) {
      viewer.pause();
      this.playing.set(false);
    } else if (fromStart && this.settings.countOff() && this.start()) {
      // The end of the song is still in view after it has ended.
      viewer.jumpTo({ ms: 0 });
      this.countIn();
    } else this.play();
  }

  /** Back to the very start, pickup bar included. A playing song plays on from there. */
  protected rewind(): void {
    this.viewer()?.jumpTo({ ms: 0 });
    if (this.count.beat() !== null) this.countIn();
  }

  protected toggleCountOff(): void {
    this.settings.countOff.set(!this.settings.countOff());
    // Turned off while counting: go.
    if (this.count.beat() !== null) this.play();
  }

  protected onPosition(position: Position): void {
    this.bar.set(position.bar);
    this.ms = position.ms;
    // Scrolled to another place while counting: play from there.
    if (this.ms > 0 && this.count.beat() !== null) this.play();
  }

  private countIn(): void {
    const start = this.start();
    if (start) this.count.start(start, () => this.play());
  }

  private play(): void {
    this.count.stop();
    this.viewer()?.play();
    this.playing.set(this.viewer()?.playing ?? false);
  }
}
