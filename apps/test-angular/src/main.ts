import { Component } from '@angular/core';
import { bootstrapApplication } from '@angular/platform-browser';
import { provideRouter, RouterOutlet, withComponentInputBinding, UrlSegment, type UrlMatchResult } from '@angular/router';
import { SongMenuComponent } from './app/song-menu.component';
import { SongComponent } from './app/song.component';

@Component({ selector: 'app-root', imports: [RouterOutlet], template: '<router-outlet />' })
class AppComponent {}

/** `songs/` and the id of a song, which has a `/` when the song is in a sub folder. */
function songPath(segments: UrlSegment[]): UrlMatchResult | null {
  const [first, ...id] = segments;
  if (first?.path !== 'songs' || id.length === 0) return null;
  return { consumed: segments, posParams: { id: new UrlSegment(id.map((s) => s.path).join('/'), {}) } };
}

bootstrapApplication(AppComponent, {
  providers: [
    provideRouter(
      [
        { path: '', component: SongMenuComponent },
        { matcher: songPath, component: SongComponent },
        { path: '**', redirectTo: '' },
      ],
      withComponentInputBinding(),
    ),
  ],
}).catch((error: unknown) => console.error(error));
