import { effect, Injectable, signal, type WritableSignal } from '@angular/core';

/** The buttons of the song screen that stay as they were, remembered in this browser. */
@Injectable({ providedIn: 'root' })
export class SettingsService {
  /** The line at the playing beat. */
  readonly cursor = remembered('notare-test-cursor', false);
  /** Counting a bar before a song starts. */
  readonly countOff = remembered('notare-test-count-off', true);
}

function remembered(key: string, initial: boolean): WritableSignal<boolean> {
  const saved = localStorage.getItem(key);
  const value = signal(saved === null ? initial : saved === 'on');
  effect(() => localStorage.setItem(key, value() ? 'on' : 'off'));
  return value;
}
