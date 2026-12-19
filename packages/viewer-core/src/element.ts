import { layoutScore, type LayoutOptions } from './core.js';
import type { DisplayList } from './display-list.js';
import { loadFonts } from './fonts.js';
import { paintDisplayList } from './paint.js';

/**
 * `<notare-viewer>`: lays out a score with the shared core and paints it.
 *
 * Set the `score` property to a score object or `score.json` text, or set
 * `displayList` to paint a ready display list. Attributes: `staff-space`
 * (pixels per staff space, default 8), `target` (a view or instrument id) and
 * `concert-pitch` (present to show Concert Pitch).
 */
export class NotareViewerElement extends HTMLElement {
  #score: string | object | null = null;
  #list: DisplayList | null = null;
  #request = 0;
  readonly #canvas: HTMLCanvasElement;

  constructor() {
    super();
    const root = this.attachShadow({ mode: 'open' });
    root.innerHTML = '<style>:host{display:block;overflow:auto}canvas{display:block}</style>';
    this.#canvas = document.createElement('canvas');
    root.append(this.#canvas);
  }

  static get observedAttributes(): string[] {
    return ['staff-space', 'target', 'concert-pitch'];
  }

  /** Pixels per staff space, from the `staff-space` attribute. Defaults to 8. */
  get staffSpace(): number {
    const value = Number(this.getAttribute('staff-space'));
    return value > 0 ? value : 8;
  }

  /** The score to show: a score object or `score.json` text. */
  get score(): string | object | null {
    return this.#score;
  }

  set score(score: string | object | null) {
    this.#score = score;
    void this.#layout();
  }

  /** The display list being shown. Setting it paints it as is. */
  get displayList(): DisplayList | null {
    return this.#list;
  }

  set displayList(list: DisplayList | null) {
    this.#score = null;
    this.#request++;
    this.#list = list;
    void this.#paint();
  }

  attributeChangedCallback(name: string): void {
    if (name === 'staff-space' || this.#score === null) void this.#paint();
    else void this.#layout();
  }

  get #options(): LayoutOptions {
    const options: LayoutOptions = { instrumentPitch: !this.hasAttribute('concert-pitch') };
    const target = this.getAttribute('target');
    if (target) options.target = target;
    return options;
  }

  async #layout(): Promise<void> {
    const request = ++this.#request;
    if (this.#score === null) {
      this.#list = null;
    } else {
      try {
        const list = (await layoutScore(this.#score, this.#options)).displayList;
        if (request !== this.#request) return;
        this.#list = list;
      } catch (error) {
        if (request !== this.#request) return;
        this.#list = null;
        this.dispatchEvent(new CustomEvent('error', { detail: error }));
      }
    }
    await this.#paint();
  }

  async #paint(): Promise<void> {
    await loadFonts();
    const ctx = this.#canvas.getContext('2d');
    if (!ctx) return;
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
    if (list) paintDisplayList(ctx, list, { staffSpace: s });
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
