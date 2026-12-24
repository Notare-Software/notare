import { Component } from '@angular/core';
import { bootstrapApplication } from '@angular/platform-browser';
import { provideRouter, RouterOutlet, withComponentInputBinding } from '@angular/router';
import { SongMenuComponent } from './app/song-menu.component';
import { SongComponent } from './app/song.component';

@Component({ selector: 'app-root', imports: [RouterOutlet], template: '<router-outlet />' })
class AppComponent {}

bootstrapApplication(AppComponent, {
  providers: [
    provideRouter(
      [
        { path: '', component: SongMenuComponent },
        { path: 'songs/:id', component: SongComponent },
        { path: '**', redirectTo: '' },
      ],
      withComponentInputBinding(),
    ),
  ],
}).catch((error: unknown) => console.error(error));
