import { ChangeDetectionStrategy, Component, computed, resource } from '@angular/core';
import { RouterLink } from '@angular/router';
import { byFolder, loadSongs } from './songs';
import { ThemePickerComponent } from './theme-picker.component';

/** The list of songs, with those in sub folders under the name of their folder. */
@Component({
  selector: 'app-song-menu',
  imports: [RouterLink, ThemePickerComponent],
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <main>
      <header>
        <h1>Songs</h1>
        <app-theme-picker />
      </header>
      @if (songs.error()) {
        <p class="error" role="alert">The songs could not be loaded.</p>
      } @else {
        @for (folder of folders(); track folder.name) {
          @if (folder.name) {
            <h2>{{ folder.name }}</h2>
          }
          <ul>
            @for (song of folder.songs; track song.id) {
              <li>
                <a [routerLink]="['/songs'].concat(song.id.split('/'))">
                  <span class="title">{{ song.title }}</span>
                  <span class="composer">{{ song.composer }}</span>
                </a>
              </li>
            }
          </ul>
        }
      }
    </main>
  `,
  styles: `
    main { max-width: 640px; margin: 0 auto; padding: 24px 16px; }
    header { display: flex; align-items: center; justify-content: space-between; margin-bottom: 16px; }
    h1 { margin: 0; font-size: 24px; line-height: 32px; }
    h2 { margin: 24px 0 8px; font-size: 16px; line-height: 24px; }
    ul { margin: 0; padding: 0; list-style: none; border: 1px solid var(--border); border-radius: var(--notare-radius-floating); background: var(--raised); overflow: hidden; }
    li + li { border-top: 1px solid var(--border); }
    a { display: block; padding: 12px 16px; color: inherit; text-decoration: none; }
    a:hover { background: var(--hover); }
    a:focus-visible { outline-offset: -2px; }
    .title { display: block; font-weight: 700; }
    .composer { display: block; font-size: 14px; line-height: 20px; color: var(--text-secondary); }
    .error { color: var(--error); }
  `,
})
export class SongMenuComponent {
  protected readonly songs = resource({ loader: loadSongs });
  protected readonly folders = computed(() => byFolder(this.songs.hasValue() ? this.songs.value() : []));
}
