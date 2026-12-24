import { signal } from '@angular/core';
import type { SongStart } from '@notare/viewer-core';

/**
 * The beats to count before a song, from the meter it starts with. A pickup
 * comes in on its own beat, so a song in 4/4 with a one-beat pickup is counted
 * "1, 2, 3". When that leaves less than half a bar, a whole bar goes before it.
 */
export function countOffBeats({ beats, pickupBeats }: SongStart): number {
  const lead = beats - pickupBeats;
  return lead < beats / 2 ? lead + beats : lead;
}

/** Counts a song in, at its own tempo. */
export class CountOff {
  /** The number to show, or `null` when not counting. */
  readonly beat = signal<number | null>(null);
  #timer: ReturnType<typeof setTimeout> | undefined;

  /** Counts, then calls `done` on the beat the song starts on. */
  start(song: SongStart, done: () => void): void {
    this.stop();
    const total = countOffBeats(song);
    const begin = performance.now();
    const step = (beat: number): void => {
      if (beat >= total) {
        this.beat.set(null);
        done();
        return;
      }
      this.beat.set((beat % song.beats) + 1);
      // From the first beat each time, so that late timers do not add up.
      const next = Math.min(beat + 1, total);
      this.#timer = setTimeout(() => step(next), begin + next * song.beatMs - performance.now());
    };
    step(0);
  }

  stop(): void {
    clearTimeout(this.#timer);
    this.beat.set(null);
  }
}
