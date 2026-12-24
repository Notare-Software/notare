import { DOCUMENT, effect, inject, Injectable, signal } from '@angular/core';

/** `system` follows the device. */
export type AppTheme = 'system' | 'light' | 'dark';

const KEY = 'notare-test-theme';

/** The theme of the app and the viewer, remembered in this browser. */
@Injectable({ providedIn: 'root' })
export class ThemeService {
  readonly theme = signal<AppTheme>(saved());

  constructor() {
    const root = inject(DOCUMENT).documentElement;
    effect(() => {
      root.dataset['theme'] = this.theme();
      localStorage.setItem(KEY, this.theme());
    });
  }
}

function saved(): AppTheme {
  const value = localStorage.getItem(KEY);
  return value === 'light' || value === 'dark' ? value : 'system';
}
