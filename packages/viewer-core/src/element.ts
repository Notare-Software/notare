import { AutoScroll } from './autoscroll.js';
import { layoutScore, type LayoutOptions, type ScoreSource } from './core.js';
import type { DisplayList, Layout } from './display-list.js';
import { loadFonts } from './fonts.js';
import { paintDisplayList } from './paint.js';
import { type JumpTarget, Playback, type PlaybackEvents, type Position } from './playback.js';
import { resolveTheme, type ThemeColors, withOverrides } from './theme.js';

/** How long an explicit jump glides, in milliseconds. */
const GLIDE_MS = 450;

/** How long the view must be still before auto-scroll takes over from the reader, in milliseconds. */
const SETTLE_MS = 200;

/** Pixels for a wheel that counts in lines. */
const WHEEL_LINE = 33;

const SCROLL_KEYS = new Set(['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'PageUp', 'PageDown', 'Home', 'End', ' ']);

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
 * - `show-cursor`: present to show a thin line at the playing beat.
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
 * {@link setTempoScale}. The view scrolls at a steady pace (see
 * {@link AutoScroll}). When the reader scrolls by hand, auto-scroll stops and
 * goes on from the place they leave it at. Events: `position`, `sectionChange` and `ended`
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
  #glide: { from: number; start: number } | null = null;
  #autoScroll: AutoScroll | null = null;
  /** The offset auto-scroll last gave the view. Any other offset is the reader's. */
  #offset = 0;
  /** The reader is moving the music: `pressed` while a finger or the scroll bar is down. */
  #manual: { moved: boolean; pressed: boolean; timer: ReturnType<typeof setTimeout> | undefined } | null = null;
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
    this.#listenToReader();
  }

  static get observedAttributes(): string[] {
    return ['staff-space', 'target', 'concert-pitch', 'multi-bar-rests', 'transpose', 'layout', 'zoom', 'show-cursor', 'theme'];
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
    this.#endManual();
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
      this.#autoScroll = null;
      this.#glide = null;
      this.#endManual();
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
    this.#autoScroll = null;
    this.#glide = null;
    this.#endManual();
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
    const playback = this.#playback;
    if (!playback) return;
    if (!playback.playing && playback.ms >= playback.timeline.totalMs) this.jumpTo({ ms: 0 });
    playback.play();
    this.#tick();
  }

  pause(): void {
    this.#playback?.pause();
  }

  /** Moves the cursor to an arrangement entry, bar or Rehearsal Mark; the view glides there. */
  jumpTo(target: JumpTarget): boolean {
    const ok = this.#playback?.jumpTo(target) ?? false;
    if (ok) {
      this.#endManual();
      this.#autoScroll?.startAt(this.#playback!.ms);
      this.#glide = { from: this.#scrolled, start: performance.now() };
      this.#follow();
      this.#tick();
    }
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
    if (name === 'show-cursor') this.#moveCursor();
    else if (name === 'theme' || name === 'staff-space' || this.#score === null) void this.#paint();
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
    if (key === this.#viewportKey) {
      // The browser may have moved the view to fit the new height.
      if (!this.#manual) this.#offset = this.#scrolled;
      return;
    }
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
    this.#planScroll();
  }

  /** Plans auto-scroll for a new layout and shows the current place in it. */
  #planScroll(): void {
    const layout = this.#layout;
    this.#endManual();
    this.#glide = null;
    this.scrollTo({ left: 0, top: 0, behavior: 'instant' });
    this.#autoScroll = layout
      ? new AutoScroll(layout, this.staffSpace, layout.mode === 'panorama' ? this.clientWidth : this.clientHeight)
      : null;
    this.#autoScroll?.startAt(this.#playback?.ms ?? 0);
    this.#follow();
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
      this.#follow();
      if (playback.playing || this.#glide) this.#frame = requestAnimationFrame(step);
    };
    this.#frame = requestAnimationFrame(step);
  };

  /** Shows the cursor at the playing beat, when `show-cursor` asks for it. */
  #moveCursor(): void {
    const position = this.#playback?.position;
    const line = position && this.#layout?.timeline.lines[position.line];
    const visible = line && this.hasAttribute('show-cursor') && (this.playing || position.ms > 0);
    this.#cursor.style.display = visible ? 'block' : 'none';
    if (!visible) return;
    const s = this.staffSpace;
    this.#cursor.style.left = `${position.x * s - 1}px`;
    this.#cursor.style.top = `${line.top * s}px`;
    this.#cursor.style.height = `${(line.bottom - line.top) * s}px`;
  }

  /** How far the view is scrolled, in the direction the layout scrolls. */
  get #scrolled(): number {
    return this.#layout?.mode === 'wrapped' ? this.scrollTop : this.scrollLeft;
  }

  set #scrolled(offset: number) {
    if (this.#layout?.mode === 'wrapped') this.scrollTop = offset;
    else this.scrollLeft = offset;
    // Read back: the browser rounds it and stops at the end of the music.
    this.#offset = this.#scrolled;
  }

  /** Moves the cursor and the view to the current time, unless the reader is moving the view. */
  #follow(): void {
    this.#moveCursor();
    const playback = this.#playback;
    if (!this.#autoScroll || !playback || this.#manual) return;
    let offset = this.#autoScroll.offsetAt(playback.ms);
    if (this.#glide) {
      const t = Math.min(1, (performance.now() - this.#glide.start) / GLIDE_MS);
      offset = this.#glide.from + (offset - this.#glide.from) * (1 - (1 - t) ** 3);
      if (t >= 1) this.#glide = null;
    }
    this.#scrolled = offset;
  }

  /** Notices the reader scrolling: wheel, touch, scroll bar or keys. */
  #listenToReader(): void {
    this.addEventListener('scroll', () => this.#onScroll());
    this.addEventListener('wheel', (e) => this.#onWheel(e), { passive: false });
    this.addEventListener('keydown', (e) => {
      if (SCROLL_KEYS.has(e.key)) this.#beginManual(false);
    });
    this.addEventListener('touchstart', () => this.#beginManual(true), { passive: true });
    for (const type of ['touchend', 'touchcancel'] as const) {
      this.addEventListener(type, (e) => {
        if (e.touches.length === 0) this.#liftManual();
      });
    }
    this.addEventListener('pointerdown', (e) => {
      if (e.pointerType !== 'mouse') return;
      const box = this.getBoundingClientRect();
      const onScrollBar =
        e.clientX - box.left - this.clientLeft >= this.clientWidth || e.clientY - box.top - this.clientTop >= this.clientHeight;
      if (!onScrollBar) return;
      this.#beginManual(true);
      // Not every browser sends pointerup after a drag of the scroll bar.
      const lift = (event: PointerEvent): void => {
        if (event.type === 'pointermove' && event.buttons !== 0) return;
        for (const type of ['pointerup', 'pointercancel', 'pointermove'] as const) removeEventListener(type, lift, true);
        this.#liftManual();
      };
      for (const type of ['pointerup', 'pointercancel', 'pointermove'] as const) addEventListener(type, lift, true);
    });
  }

  /** A mouse wheel turns only up and down, so in Panorama it moves the music sideways. */
  #onWheel(event: WheelEvent): void {
    if (event.ctrlKey || !this.#autoScroll) return;
    if (this.#layout?.mode === 'panorama' && !event.shiftKey && Math.abs(event.deltaY) > Math.abs(event.deltaX)) {
      const unit = event.deltaMode === 1 ? WHEEL_LINE : event.deltaMode === 2 ? this.clientWidth : 1;
      const before = this.scrollLeft;
      this.scrollLeft += event.deltaY * unit;
      // At either end the wheel is left to the page around the viewer.
      if (this.scrollLeft === before) return;
      event.preventDefault();
    }
    this.#beginManual(false);
  }

  #onScroll(): void {
    if (!this.#autoScroll || !this.#playback || Math.abs(this.#scrolled - this.#offset) < 1) return;
    this.#beginManual(false);
    this.#manual!.moved = true;
    this.#offset = this.#scrolled;
    // The playing place goes along, so the host sees the bar change.
    this.#playback.jumpTo({ ms: this.#autoScroll.startFrom(this.#offset) });
    this.#moveCursor();
  }

  /** The reader takes over: the song stands still until the view does. */
  #beginManual(pressed: boolean): void {
    if (!this.#autoScroll) return;
    this.#glide = null;
    this.#playback?.hold();
    this.#manual ??= { moved: false, pressed: false, timer: undefined };
    this.#manual.pressed ||= pressed;
    this.#settleManual();
  }

  /** The finger or the scroll bar is let go. A flick may still be moving the view. */
  #liftManual(): void {
    if (!this.#manual) return;
    this.#manual.pressed = false;
    if (this.#manual.moved) this.#settleManual();
    else this.#endManual();
  }

  #settleManual(): void {
    const manual = this.#manual;
    if (!manual) return;
    clearTimeout(manual.timer);
    if (!manual.pressed) manual.timer = setTimeout(() => this.#endManual(), SETTLE_MS);
  }

  /** Auto-scroll goes on from here. */
  #endManual(): void {
    if (!this.#manual) return;
    clearTimeout(this.#manual.timer);
    this.#manual = null;
    this.#playback?.release();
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
    this.#moveCursor();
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
