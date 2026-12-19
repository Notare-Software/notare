import type { DisplayList } from './display-list.js';
import { paintDisplayList } from './paint.js';

/**
 * `<notare-viewer>`: paints a display list on a canvas.
 *
 * Phase 0 takes a ready display list. Taking a score and calling the shared core
 * through WebAssembly arrives with the Phase 0 spike.
 */
export class NotareViewerElement extends HTMLElement {
  #list: DisplayList | null = null;
  readonly #canvas: HTMLCanvasElement;

  constructor() {
    super();
    const root = this.attachShadow({ mode: 'open' });
    root.innerHTML = '<style>:host{display:block;overflow:auto}canvas{display:block}</style>';
    this.#canvas = document.createElement('canvas');
    root.append(this.#canvas);
  }

  static get observedAttributes(): string[] {
    return ['staff-space'];
  }

  /** Pixels per staff space, from the `staff-space` attribute. Defaults to 8. */
  get staffSpace(): number {
    const value = Number(this.getAttribute('staff-space'));
    return value > 0 ? value : 8;
  }

  get displayList(): DisplayList | null {
    return this.#list;
  }

  set displayList(list: DisplayList | null) {
    this.#list = list;
    this.#paint();
  }

  attributeChangedCallback(): void {
    this.#paint();
  }

  #paint(): void {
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
