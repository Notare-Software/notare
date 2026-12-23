import { layoutScore, type LayoutOptions, type ScoreSource } from './core.js';
import type { DisplayList, Layout } from './display-list.js';
import { loadFonts } from './fonts.js';
import { paintDisplayList } from './paint.js';
import { autoScrollTarget, type JumpTarget, Playback, type PlaybackEvents, type Position } from './playback.js';
import { resolveTheme, type ThemeColors, withOverrides } from './theme.js';

/** How long an explicit jump glides, in milliseconds. */
const GLIDE_MS = 450;

/**
 * `<notare-viewer>`: lays out a score with the shared core, paints it, and
 * scrolls it along at the written tempo.
 *
 * Set the `score` property to `score.json` text, a score object, or the bytes
 * of a `.notare` file; or set `displayList` to paint a ready display list.
 *
 * Attributes, matching the renderer inputs of the product spec:
 * - `target`: a view or instrument id; omit for the full score.
 * - `concert-pitch`: present to show Concert Pitch.
 * - `multi-bar-rests`: `off` shows every empty bar in the part of one instrument.
 * - `transpose`: half steps up (+) or down (-).
 * - `layout`: `auto` (default, follows the viewer's orientation), `panorama` or `wrapped`.
 * - `zoom`: staff size multiplier.
 * - `staff-space`: pixels per staff space, overriding the automatic size and zoom.
 * - `theme`: `system` (default), `light`, `dark` or `sepia`.
 *
 * Theming: the host page can override the theme's colors with CSS custom
 * properties on the element or an ancestor: `--notare-ink`, `--notare-page` and
 * `--notare-accent` (the playback cursor). `tokens.css` in this package defines
 * every Notare design token as a `--notare-*` property.
 *
 * Give the element a height (for example `height: 100vh`): its width and
 * height pick the orientation, the device class and the line width.
 *
 * Playback: {@link play}, {@link pause}, {@link jumpTo} and
 * {@link setTempoScale}. Events: `position`, `sectionChange` and `ended`
 * (as DOM `CustomEvent`s whose `detail` is the payload, or through {@link on}),
 * and `error` when the score cannot be laid out.
 */
export class NotareViewerElement extends HTMLElement {
  #score: ScoreSource | null = null;
  #layout: Layout | null = null;
  #list: DisplayList | null = null;
  #request = 0;
  #playback: Playback | null = null;
  #tempoScale = 1;
  #frame = 0;
  #glide: { from: number; to: number; axis: 'left' | 'top'; start: number } | null = null;
  #lastLine = -1;
  /** Another score is being laid out: show it from its beginning. */
  #toStart = false;
  #viewportKey = '';
  #resize: ResizeObserver | null = null;
  readonly #canvas: HTMLCanvasElement;
  readonly #cursor: HTMLDivElement;
  readonly #themeStyle: HTMLStyleElement;

  constructor() {
    super();
    const root = this.attachShadow({ mode: 'open' });
    root.innerHTML =
      '<style>:host{display:block;overflow:auto;position:relative}' +
      '.page{position:relative;width:max-content}canvas{display:block}' +
      '.cursor{position:absolute;width:2px;pointer-events:none;display:none}</style>' +
      '<div class="page"><canvas></canvas><div class="cursor"></div></div>';
    this.#canvas = root.querySelector('canvas')!;
    this.#cursor = root.querySelector('.cursor')!;
    this.#themeStyle = document.createElement('style');
    root.append(this.#themeStyle);
  }

  static get observedAttributes(): string[] {
    return ['staff-space', 'target', 'concert-pitch', 'multi-bar-rests', 'transpose', 'layout', 'zoom', 'theme'];
  }

  connectedCallback(): void {
    if (typeof ResizeObserver !== 'undefined') {
      this.#resize = new ResizeObserver(() => this.#onResize());
      this.#resize.observe(this);
    }
  }

  disconnectedCallback(): void {
    this.#resize?.disconnect();
    this.#resize = null;
    cancelAnimationFrame(this.#frame);
    this.#frame = 0;
    this.#playback?.pause();
  }

  /** Pixels per staff space: the `staff-space` attribute, else the layout's automatic size. */
  get staffSpace(): number {
    const value = Number(this.getAttribute('staff-space'));
    return value > 0 ? value : (this.#layout?.staffSpace ?? 8);
  }

  /** The score to show: `score.json` text, a score object or `.notare` bytes. */
  get score(): ScoreSource | null {
    return this.#score;
  }

  /** Another score starts at its beginning, paused. Setting the same one again keeps the place. */
  set score(score: ScoreSource | null) {
    if (score !== this.#score) {
      this.#playback?.pause();
      this.#playback = null;
      this.#glide = null;
      this.#toStart = true;
    }
    this.#score = score;
    void this.#relayout();
  }

  /** The latest layout (display list and timeline), or `null`. */
  get layout(): Layout | null {
    return this.#layout;
  }

  /** The display list being shown. Setting it paints it as is, without playback. */
  get displayList(): DisplayList | null {
    return this.#list;
  }

  set displayList(list: DisplayList | null) {
    this.#score = null;
    this.#request++;
    this.#layout = null;
    this.#playback = null;
    this.#list = list;
    void this.#paint();
  }

  /** True while auto-scroll is running. */
  get playing(): boolean {
    return this.#playback?.playing ?? false;
  }

  /** The current position, or `null` before a score is laid out. */
  get position(): Position | null {
    return this.#playback?.position ?? null;
  }

  /** Starts auto-scroll at the cursor. */
  play(): void {
    if (!this.#playback) return;
    this.#playback.play();
    this.#tick();
  }

  pause(): void {
    this.#playback?.pause();
  }

  /** Moves the cursor to an arrangement entry, bar or Rehearsal Mark; the view glides there. */
  jumpTo(target: JumpTarget): boolean {
    const ok = this.#playback?.jumpTo(target) ?? false;
    if (ok) this.#follow(true);
    return ok;
  }

  /** Plays at a share of the written tempo: 0.9 is 90 %. */
  setTempoScale(scale: number): void {
    this.#playback?.setTempoScale(scale);
    this.#tempoScale = scale;
  }

  /** Listens to `position`, `sectionChange` or `ended`; returns a function that stops listening. */
  on<K extends keyof PlaybackEvents>(type: K, listener: (e: PlaybackEvents[K]) => void): () => void {
    const handler = (event: Event) => listener((event as CustomEvent<PlaybackEvents[K]>).detail);
    this.addEventListener(type, handler);
    return () => this.removeEventListener(type, handler);
  }

  attributeChangedCallback(name: string): void {
    if (name === 'theme' || name === 'staff-space' || this.#score === null) void this.#paint();
    else void this.#relayout();
  }

  get #viewport(): { width: number; height: number } {
    const width = this.clientWidth || globalThis.innerWidth || 1024;
    const inner = globalThis.innerHeight || 768;
    const height = this.clientHeight > 0 ? Math.min(this.clientHeight, inner) : inner;
    return { width, height };
  }

  get #options(): LayoutOptions {
    const options: LayoutOptions = {
      instrumentPitch: !this.hasAttribute('concert-pitch'),
      multiBarRests: this.getAttribute('multi-bar-rests') !== 'off',
      viewport: this.#viewport,
    };
    const target = this.getAttribute('target');
    if (target) options.target = target;
    const transpose = Number(this.getAttribute('transpose'));
    if (Number.isInteger(transpose) && transpose !== 0) options.transpose = transpose;
    const layout = this.getAttribute('layout');
    if (layout === 'panorama' || layout === 'wrapped') options.layout = layout;
    const zoom = Number(this.getAttribute('zoom'));
    if (zoom > 0) options.zoom = zoom;
    return options;
  }

  #onResize(): void {
    const { width, height } = this.#viewport;
    // Only the width and the orientation change the layout.
    const key = `${Math.round(width)}:${width >= height ? 'l' : 'p'}`;
    if (key === this.#viewportKey) return;
    this.#viewportKey = key;
    if (this.#score !== null) void this.#relayout();
  }

  async #relayout(): Promise<void> {
    const request = ++this.#request;
    if (this.#score === null) {
      this.#layout = null;
      this.#list = null;
      this.#playback?.pause();
      this.#playback = null;
    } else {
      try {
        const layout = await layoutScore(this.#score, this.#options);
        if (request !== this.#request) return;
        this.#layout = layout;
        this.#list = layout.displayList;
        if (this.#playback) {
          // Keep the time, so the current bar stays in view after a rotation.
          this.#playback.timeline = layout.timeline;
        } else {
          this.#playback = this.#newPlayback(layout);
        }
      } catch (error) {
        if (request !== this.#request) return;
        this.#layout = null;
        this.#list = null;
        this.#playback = null;
        this.dispatchEvent(new CustomEvent('error', { detail: error }));
      }
    }
    await this.#paint();
    if (request !== this.#request) return;
    if (this.#toStart) {
      this.#toStart = false;
      this.scrollTo({ left: 0, top: 0, behavior: 'instant' });
    }
    this.#lastLine = -1;
    this.#follow(false);
  }

  #newPlayback(layout: Layout): Playback {
    const playback = new Playback(layout.timeline);
    playback.setTempoScale(this.#tempoScale);
    for (const type of ['position', 'sectionChange', 'ended'] as const) {
      playback.on(type, (detail) => this.dispatchEvent(new CustomEvent(type, { detail })));
    }
    return playback;
  }

  #tick = (): void => {
    if (this.#frame) return;
    const step = (): void => {
      this.#frame = 0;
      const playback = this.#playback;
      if (!playback) return;
      playback.update();
      this.#follow(false);
      if (playback.playing || this.#glide) this.#frame = requestAnimationFrame(step);
    };
    this.#frame = requestAnimationFrame(step);
  };

  /** Moves the cursor, and the view when playing or after a jump. */
  #follow(jump: boolean): void {
    const layout = this.#layout;
    const playback = this.#playback;
    const position = playback?.position;
    if (!layout || !playback || !position) {
      this.#cursor.style.display = 'none';
      return;
    }
    const s = this.staffSpace;
    const line = layout.timeline.lines[position.line];
    const visible = playback.playing || position.ms > 0;
    this.#cursor.style.display = visible && line ? 'block' : 'none';
    if (line) {
      this.#cursor.style.left = `${position.x * s - 1}px`;
      this.#cursor.style.top = `${line.top * s}px`;
      this.#cursor.style.height = `${(line.bottom - line.top) * s}px`;
    }
    if (!playback.playing && !jump && !this.#glide) return;
    const target = autoScrollTarget(layout.mode, layout.timeline, position, s, {
      width: this.clientWidth,
      height: this.clientHeight,
    });
    const axis = target.left !== null ? 'left' : 'top';
    const to = target.left ?? target.top;
    if (to === null) return;
    const now = performance.now();
    // Glide on a jump, and in Wrapped layout when the line changes.
    if (jump || (layout.mode === 'wrapped' && position.line !== this.#lastLine && this.#lastLine >= 0)) {
      this.#glide = { from: axis === 'left' ? this.scrollLeft : this.scrollTop, to, axis, start: now };
      this.#tick();
    }
    this.#lastLine = position.line;
    let value = to;
    if (this.#glide) {
      const g = this.#glide;
      g.to = to;
      const t = Math.min(1, (now - g.start) / GLIDE_MS);
      const eased = 1 - (1 - t) ** 3;
      value = g.from + (g.to - g.from) * eased;
      if (t >= 1) this.#glide = null;
    }
    if (layout.mode === 'panorama' || axis === 'left') this.scrollLeft = value;
    else if (layout.mode === 'wrapped') this.scrollTop = value;
  }

  async #paint(): Promise<void> {
    await loadFonts();
    const ctx = this.#canvas.getContext('2d');
    if (!ctx) return;
    const colors: ThemeColors = withOverrides(resolveTheme(this.getAttribute('theme')), getComputedStyle(this));
    this.#themeStyle.textContent = `:host{background:${colors.paper}}`;
    this.#cursor.style.background = colors.cursor;
    const list = this.#list;
    const s = this.staffSpace;
    const ratio = globalThis.devicePixelRatio || 1;
    const width = list ? list.width * s : 0;
    const height = list ? list.height * s : 0;
    this.#canvas.style.width = `${width}px`;
    this.#canvas.style.height = `${height}px`;
    this.#canvas.width = Math.ceil(width * ratio);
    this.#canvas.height = Math.ceil(height * ratio);
    ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
    if (list) paintDisplayList(ctx, list, { staffSpace: s, color: colors.ink });
    this.#follow(false);
  }
}

if (typeof customElements !== 'undefined' && !customElements.get('notare-viewer')) {
  customElements.define('notare-viewer', NotareViewerElement);
}

declare global {
  interface HTMLElementTagNameMap {
    'notare-viewer': NotareViewerElement;
  }
}
