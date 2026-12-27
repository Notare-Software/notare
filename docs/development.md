# Development

## Tools

- Rust, pinned in `rust-toolchain.toml` (rustup installs it on first use), with
  `wasm-bindgen-cli` for the web build.
- Node.js 22 or later and pnpm (`corepack enable`; the version is pinned in
  `package.json`).
- Flutter 3.32 or later for `packages/viewer-flutter`.

## Commands

| Area | Commands |
| --- | --- |
| Rust core | `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --all` |
| Desktop editor | `cargo run -p notare-desktop -- fixtures/morning-song.notare.json` |
| Web packages | `pnpm install`, `pnpm build:wasm`, `pnpm build`, `pnpm typecheck`, `pnpm test`, then `pnpm test:browser` to drive `<notare-viewer>` in Chromium |
| Angular test app | `pnpm app:angular` to open it, `pnpm test:angular-app` to drive it in Chromium; see [below](#angular-test-app) |
| Flutter package | `cargo build -p notare-ffi`, `flutter pub get` at the root, then `flutter analyze` and `flutter test` in `packages/viewer-flutter` |
| Schema | `pnpm check:schemas` (frozen versions unchanged), `pnpm validate:fixtures` |
| Design tokens | `pnpm tokens` after editing `design/tokens.json`; `pnpm check:tokens` checks the generated files are current |

`cargo build` and `cargo test` at the root skip the desktop editor, which pulls
in the GPU stack; build it with `-p notare-desktop`.

`pnpm build:wasm` needs `wasm-bindgen-cli` at the version in `Cargo.lock`
(`cargo install wasm-bindgen-cli --version <version> --locked`). The Flutter
tests load the core from `target/debug`, so build `notare-ffi` first.

`pnpm tokens` writes `crates/notare-theme/src/tokens.rs`,
`packages/viewer-flutter/lib/src/notare_theme.dart`,
`packages/viewer-core/src/tokens.ts` and `packages/viewer-core/src/tokens.css`
from `design/tokens.json`. Never edit those four by hand; commit them with the
tokens change.

After changing `crates/notare-ffi/src/api`, run
`flutter_rust_bridge_codegen generate` in `packages/viewer-flutter` and commit
the generated files.

## Angular test app

`apps/test-angular` shows the songs in `samples/` with
`@notare/viewer-angular`: pick one from the menu, then Play, Pause and Rewind
it to try auto-scroll. The theme follows the device until you pick Light or
Dark. **Cursor** shows a line at the playing beat, and **Count-off** counts one
bar before a song that starts from its beginning. A pickup comes in on its own
beat, so 4/4 with a one-beat pickup is counted "1, 2, 3". A song without a
tempo offers no Count-off. Turn the device or resize the window to change
between Panorama and Wrapped. It is for testing and is not published.

```sh
pnpm install
pnpm app:angular            # http://localhost:4200
```

The first run builds the WebAssembly core, which needs Rust and
`wasm-bindgen-cli`. Later runs build it again only when the Rust code has
changed. When neither a viewer nor a song has changed, `ng serve` in
`apps/test-angular` (or `pnpm start` there) is enough.

To open it on a phone in the same network, run
`pnpm -C apps/test-angular start --host 0.0.0.0` and go to this computer's
address on port 4200.

The app does not link to the source of the viewers. `pnpm app:angular:prepare`,
which `pnpm app:angular` runs first, builds both packages, packs them as they
would be published and installs those, so the app also finds mistakes in the packaging.
After changing a viewer, stop the app and run `pnpm app:angular` again. The same
step copies the songs, so a file added to `samples/` appears in the menu. Songs
in a sub folder are listed under its name. Git ignores `samples/personal/`: keep
songs there that should stay on your computer, such as music under copyright. The
app has its own `pnpm-lock.yaml`; after changing its `package.json`, run
`pnpm app:angular:prepare --no-frozen-lockfile` and commit the lockfile.

If the app stops starting, for example after the computer crashed during a
build, delete `apps/test-angular/node_modules` and `apps/test-angular/.angular`
and run `pnpm app:angular` again. Angular's build cache is turned off in this
app, so it no longer writes the second folder.

`pnpm test:angular-app` builds the app and plays every song, sideways and
downwards.

## Display list snapshots

`fixtures/display-lists/<fixture>-<device>.json` holds the layout (display list
and timeline) the core produces for each fixture on each device preset in
`fixtures/goldens/devices.json`. The web and Flutter tests read these files, so
all renderers test the same input. After an intended layout change run
`UPDATE_SNAPSHOTS=1 cargo test -p notare-layout` and commit the changes; CI fails
if they are out of date.

## Font metrics

The layout engine measures SMuFL glyphs and Inter text with tables in
`crates/notare-layout/src/metrics.rs`, generated from the bundled fonts so that
every platform lays out identically without reading font files at run time.
After changing a font in `fonts/`, regenerate it and commit the result:

```sh
pip install fonttools
python3 scripts/gen-metrics.py .
```

A `notare-vello` test checks the tables against the fonts.

## Golden images

`fixtures/goldens/devices.json` defines three presets: phone (390×844),
tablet (820×1180) and desktop (1280×800), each at a pixel ratio of 2. Its
`parts` are single instruments of a fixture that are laid out alone as well, in
files called `<fixture>-<instrument>-<device>`. Every
renderer lays each fixture out for each preset's viewport, paints it at the
layout's staff space times the pixel ratio into `<fixture>-<device>.png`, and
the result is compared with the Vello reference images in `fixtures/goldens/`.

```sh
cargo run -p notare-vello --example render-goldens -- target/goldens/vello
pnpm goldens:web            # Chromium, after pnpm build
# flutter test writes packages/viewer-flutter/build/goldens/flutter
pnpm goldens:compare target/goldens/vello target/goldens/web packages/viewer-flutter/build/goldens/flutter
```

The comparison lets each pixel match anywhere within one pixel of its position,
since renderers anti-alias slightly differently. It fails if more than 2% of
ink pixels differ, or more than 32 inside any 16 pixel square, which is what a
missing or moved symbol looks like. Failed comparisons write diff images to
`target/goldens/diff/`, and the [Builds](#builds) workflow uploads them as an artifact.

Vello needs a GPU or a software Vulkan driver such as Mesa's lavapipe
(`mesa-vulkan-drivers` on Ubuntu). The CPU backend needs neither:
`cargo test -p notare-vello` renders every golden with `vello_cpu` into
`target/goldens/cpu` and compares it with the references by the same rule
(`render-goldens -- <dir> --cpu` writes the same images). Chromium is started with
`--font-render-hinting=none`, because its default hinting differs between
machines. After an intended change to the layout or a painter, render into
`fixtures/goldens` and commit the new images.

## CI

`.github/workflows/ci.yml` runs on pull requests and only validates: formatting,
lints, type checks and tests, all on Linux. It does not run again after a merge.
A `changes` job checks that every commit is signed off, then uses path filters
to decide which jobs run:

| Job | Runs when these change |
| --- | --- |
| `rust` | `crates/`, Cargo files, `fixtures/`, `schema/`, `fonts/`, `design/tokens.json`. Also lints and tests the editor when `crates/`, `apps/desktop/`, `design/logo/`, `design/icons/`, Cargo files or `fonts/` change |
| `web` | `packages/viewer-core/`, `packages/viewer-angular/`, pnpm files, `crates/`, `fixtures/`, `schema/`, `fonts/`, its scripts. Also checks the schemas, fixtures and design tokens |
| `flutter` | `packages/viewer-flutter/`, `pubspec.yaml`, `crates/`, `fixtures/`, `schema/`, `fonts/` |

`ci-ok` passes when every job that ran passed; make it the required check in
branch protection.

## Builds

`.github/workflows/builds.yml` holds the slow builds and rendering checks. It
never starts by itself. In the repository's Actions tab choose **Builds**, then
**Run workflow**, and pick a branch and a target:

| Target | What it does |
| --- | --- |
| `desktop-linux`, `desktop-windows`, `desktop-macos` | builds and tests the editor on that system and starts it once |
| `web` | compares the reference images in Chromium, drives `<notare-viewer>` and plays every sample in the Angular test app |
| `web-windows` | sets up and builds the Angular test app on Windows |
| `flutter` | compares the reference images drawn by Flutter |
| `goldens` | compares the reference images drawn by Vello on a software GPU |
| `everything` | all of the above |

Run `everything` before a release, and the target that fits after a change to a
painter, the layout or platform code. GitHub often has no macOS runner free, so
that job may fail without starting.

## Rendering backends in the editor

The desktop editor paints its canvas with Vello on the GPU, or with
`vello_cpu` when there is no usable GPU. Both paint the same frame
(`notare_vello::Frame`), so they draw identically. At startup the editor
logs its choice (`notare: renderer: ...`) and shows it under About:

- `--cpu-render`, `NOTARE_RENDERER=cpu` or the Force CPU rendering preference
  skip the GPU. Iced's own UI then uses tiny-skia; the editor restarts itself
  with `ICED_BACKEND=tiny-skia` to tell Iced.
- Otherwise the editor asks wgpu for a hardware adapter and checks that Vello
  can run on it. No adapter, a failing device, or only a software adapter
  (lavapipe, WARP) means the CPU backend. `NOTARE_RENDERER=gpu` accepts a
  software adapter, which is how the GPU path can be tried on a machine
  without a GPU.

`cargo run -p notare-desktop -- --smoke-test --cpu-render` starts the editor,
checks a screenshot of its window for painted music, and exits; the Builds workflow runs it on
Linux (under `xvfb-run`), macOS and Windows. Preferences live in
`preferences.json` in the platform's config folder (`~/.config/notare` on
Linux).

## Using the editor

`cargo run -p notare-desktop` opens a new lead sheet;
`cargo run -p notare-desktop -- path/to/song.notare` opens a file. Press **N**
(Sibelius keys) to start note input at the selected section, or choose a
value with keypad **1** to **8** (Finale) or **0** to **8** (Finale Laptop),
or press **Shift+N** (Dorico);
switch key maps in **Note Input › Keyboard** on the ribbon or in Preferences.

Every command is also on the ribbon, in the menus and in the **Command
palette** (Ctrl+Shift+K, or Cmd+Shift+K on macOS; Ctrl+K stays Chord
Symbols), which shows each command's shortcut and ribbon tab. F9 and F10 show
or hide the Arrangement panel and the Inspector, Ctrl+F1 (or a double-click on
a tab) collapses the ribbon, and right-click offers the commands for what is
under the pointer. Theme (System, Light, Dark), page color and Compact density
are in **View** and Preferences.

| | Sibelius | Finale (Full keyboard) | Dorico |
| --- | --- | --- | --- |
| Note value | Keypad 1–6 (32nd to whole) | Keypad 1–8 (64th to double whole) | 1–9 on the number row (128th to double whole) |
| Dot, rest, tie | Keypad . , 0, Enter | . , 0 or Tab, T | . , T (the comma turns rests on) |
| Natural, sharp, flat | Keypad 7, 8, 9 | N, =, − | 0, =, − before the note |
| Note | A–G (Shift adds to the chord) | A–G, or Enter at the caret | A–G (Q stacks a chord) |
| Interval | 1–9 above (Shift: below) | 1–8 above (Shift: below) | Shift+I, then 3 or -6 |
| Move pitch | Up, Down; Ctrl for an octave | Alt+Up, Alt+Down | Alt+Up, Alt+Down; Ctrl+Alt for an octave |
| Triplet | Ctrl+3 | 9 | `;`, then Return |

[Finale keys](finale-keys.md) lists every key of both Finale sets, and
[Dorico keys](dorico-keys.md) every key of the Dorico map.

Time and key signatures, clefs, dynamics, tempo and most other markings are
typed into a **popover**, a small field at the caret or selection. It is the
same in every key map, and opens from the ribbon, the menus, the palette or
the key map's own key: Shift and a letter in Dorico, such as Shift+D for
dynamics. **Force Duration** (Note Input tab, Preferences) is off by default
in every key map: Notare splits and ties notes the standard way for the meter.
On, they are written exactly as typed.

In the **Chord Symbols** popover, Space goes to the next note or rest and Tab
to the next bar, with Shift back. An empty bar has two stops, its first beat
and its middle one; Dorico's key map stops on every beat as well. Space in the
empty field moves on without writing anything. Roots can be typed in lower
case: `gm`, `bb`, `c#m7`, `f/a`.

While typing notes, an **accidental** holds for the rest of the bar on its own
line or space, as it reads on the page: after C sharp, C types C sharp again,
until a natural or flat is chosen. Typing a note's own letter over it keeps its
accidental, and during note input the accidental buttons (Sibelius and Dorico)
show the one on the note at the caret: turn it off, or choose another, to
change it. Left and Right move the caret to the next note or rest. Outside note input, the accidental buttons
show the one printed on the selected note. Pressing a lit button takes the
accidental off, and pressing another puts it on. A note that has the pitch
already, from the key signature or earlier in the bar, then shows it as well.
The Sibelius map's Keypad 7, 8 and 9 do the same.

A duration on the Keypad or the ribbon, with an **empty bar** selected outside
note input, starts note input on the bar's first beat and puts a rest of that
value there. The Sibelius map's own duration keys do the same.

Voices are Alt+1–4 (Finale: Shift+Alt+1–4; Dorico: V) and a grace note is `;`
(Finale: Ctrl+G; Dorico: `/`). Sibelius and Finale: Ctrl+L lyrics, Ctrl+K Chord Symbols, Ctrl+E expression, Ctrl+T
technique, Ctrl+R Rehearsal Mark, Delete, Left and Right to move, Escape to
stop, Ctrl+Z and Ctrl+Y to undo and redo. With the mouse: in note input, click on the staff
to place the shadow note and Shift-click to add to a chord; scroll to pan,
Ctrl-scroll to zoom, and hold Space or the middle button to drag.

`cargo test -p notare-desktop gate` enters a lead sheet and a choir score
through the editor with the CPU renderer, once with the keys
(`gate.rs`, and `gate_popovers.rs` for the popovers and the Dorico choir score)
and once with only ribbon buttons and the mouse (`gate_ribbon.rs`);
pictures of the result, in light and dark, are written to `target/gate/`.

## Adding a key map

Each key map owns all of its keys, so adding or changing one never moves a key
in another. A key map is two files:

- `crates/notare-engine/src/input/<name>.rs` says what each note input key
  does. It calls actions every key map shares: `lines.rs`, `tuplets.rs`,
  `graces.rs`, `passage.rs`, `gallery.rs` and `popover.rs` beside it, and
  `input.rs` itself.
- `apps/desktop/src/keymaps/<name>.rs` holds a `KeyMap`: its name, window keys
  (panels, Find, the palette), the shortcuts shown in menus and tooltips, its
  Keypad and its preferences.

To add one:

1. Add it to `Profile` in `input/profile.rs`, and to `Profile::ALL`. The
   compiler then points at every question the new key map has to answer.
2. Write the two files. The ribbon, Preferences and the Command palette list
   the key map from `Profile::ALL`.
3. Run `UPDATE_SNAPSHOTS=1 cargo test -p notare-engine --test key_maps`. It
   writes what every key does to `crates/notare-engine/tests/key-maps/`, one
   file for each key map. Commit the new file; the others should not change.

Buttons, menus and the palette do not press keys. They run an `Action`
(`input/action.rs`), which works the same in every key map. Where key maps
differ, such as whether a dot is for the next note or the last one, an
`Action` does what the chosen key map's own key does.

Popovers belong to no key map. `input/popover.rs` in the engine reads what is
typed and writes it to the score, `apps/desktop/src/popovers.rs` opens, places
and closes the field, and a key map only says which key opens which popover.
