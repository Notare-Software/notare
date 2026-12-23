# Using the viewers

Three viewers show a score the same way, because each one asks the shared
Rust core for the layout and only paints what it gets back:

| Platform | Package | Widget |
| --- | --- | --- |
| Web, any framework | `@notare/viewer-core` | `<notare-viewer>` Web Component |
| Angular | `@notare/viewer-angular` | `<notare-ng-viewer>` component |
| Flutter (Android, iOS, web) | `notare_viewer` | `NotareViewer` widget |

All three take a score as `score.json` text or as the bytes of a `.notare`
file, follow the viewer's orientation, and scroll the music at the written
tempo. In v1 they make no sound.

## Orientation and size

The viewer's own size decides the layout, so give it one (for example the
full screen, or `height: 100vh` on the web):

- **Landscape** shows **Panorama**: the whole song on one line, scrolling sideways.
- **Portrait** shows **Wrapped**: as many bars per line as fit, scrolling down.

The staff size comes from the device class (phone, tablet or desktop, from
the shorter side of the viewer) and the number of staves. Turning the device
lays the song out again and keeps the current place.

## Inputs

| Input | Web attribute | Angular input | Flutter parameter | Default |
| --- | --- | --- | --- | --- |
| View or instrument to show | `target` | `target` | `target` | Full score |
| Concert Pitch | `concert-pitch` (present) | `instrumentPitch` (`false`) | `instrumentPitch: false` | Instrument Pitch |
| Transpose, half steps | `transpose` | `transpose` | `transpose` | 0 |
| Multi-bar rests in the part of one instrument | `multi-bar-rests`: `off` for none | `multiBarRests` | `multiBarRests` | On |
| Layout | `layout`: `auto`, `panorama`, `wrapped` | `layout` | `mode: LayoutMode.…` | `auto` |
| Staff size multiplier | `zoom` | `zoom` | `zoom` | Automatic |
| Pixels per staff space | `staff-space` | `staffSpace` | `staffSpace` | Automatic |
| Theme | `theme`: `system`, `light`, `dark`, `sepia` | `theme` | `theme: NotareTheme.…` | `system` |

With an instrument as the `target`, its empty bars are joined into multi-bar
rests. The full score and views always show every bar. Auto-scroll crosses a
rest in its real time, `position` counts its bars, and `jumpTo` finds a bar
inside it.

`scoreInfo` (web) and `NotareCore.scoreInfo` (Flutter) return the title
block, the key after transposing, and the views and instruments a reader can
pick, for building menus around the viewer.

## Playback and auto-scroll

| Command | What it does |
| --- | --- |
| `play()` | Starts scrolling from the cursor (from the start after the end) |
| `pause()` | Stops |
| `jumpTo({ section })` | An arrangement entry id, or a section id (its first entry) |
| `jumpTo({ bar })` | A bar number, counted through the whole song |
| `jumpTo({ rehearsalMark })` | A Rehearsal Mark's text |
| `setTempoScale(0.9)` | Plays at 90 % of the written tempo |

| Event | Payload |
| --- | --- |
| `position` | `ms`, `x`, `line`, `entry`, `bar`, `beat`: every frame while playing, and after a jump |
| `sectionChange` | The arrangement entry: `id`, `sectionId`, `name`, `index` |
| `ended` | Playing reached the end |

Scrolling follows the written tempo, including tempo changes and `rit.` and
`accel.` lines. Panorama keeps the playing beat one third in from the left.
Wrapped moves the current line into the top third, so the next line is in
view. A jump glides to its target instead of snapping, and a thin cursor marks
the beat. On the web, giving the viewer another score starts that one at its
beginning, paused.

## Web Component

```html
<script type="module">
  import '@notare/viewer-core/element';
</script>
<notare-viewer id="viewer" style="height: 100vh" transpose="-2"></notare-viewer>
<script type="module">
  const viewer = document.getElementById('viewer');
  viewer.score = await (await fetch('/songs/morning-song.notare')).arrayBuffer();
  viewer.addEventListener('sectionChange', (e) => console.log(e.detail.name));
  viewer.jumpTo({ rehearsalMark: 'B' });
  viewer.play();
</script>
```

The package serves its WebAssembly core and fonts from its own `dist/`
folder. Call `initCore(url)` first to load the `.wasm` file from somewhere else,
and `loadFonts(url)` for the folder with the fonts.

## Angular

```ts
import { NotareViewerComponent } from '@notare/viewer-angular';

@Component({
  imports: [NotareViewerComponent],
  template: `
    <notare-ng-viewer #viewer [score]="score" [transpose]="transpose" theme="dark"
      (sectionChange)="section = $event.name" style="height: 100vh" />
    <button (click)="viewer.play()">Play</button>
  `,
})
export class SongPage {}
```

The Angular CLI does not copy the WebAssembly core and the fonts into an app by
itself. Add them to `assets` in the app's `angular.json`:

```json
{ "glob": "*.wasm", "input": "node_modules/@notare/viewer-core/dist/wasm" },
{ "glob": "*", "input": "node_modules/@notare/viewer-core/dist/fonts", "output": "fonts" }
```

and leave the viewers out of the dev server's prebundling, in the options of
`serve`:

```json
"prebundle": { "exclude": ["@notare/viewer-angular", "@notare/viewer-core"] }
```

[`apps/test-angular`](../apps/test-angular) is a complete example; see
[Development](development.md#angular-test-app) for running it.

## Flutter

```dart
await NotareCore.init();
final controller = NotareViewerController();

NotareViewer.bytes(
  scoreBytes: await File(path).readAsBytes(),
  controller: controller,
  transpose: -2,
  theme: NotareTheme.system,
  onSectionChange: (entry, index) => print(entry.name),
);

controller.jumpTo(const JumpTarget.rehearsalMark('B'));
controller.play();
```
