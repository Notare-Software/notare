# Phase 2.5: look and feel

From the roadmap: the [design system](design.md) built into the product.
Shared color, type and spacing tokens for Rust, Dart and CSS; the logo and app
icons; the editor's ribbon, menu bar, panels, Keypad, Command palette and dark
theme; the viewers themed from the same tokens.

**Gate:** the Phase 2 lead sheet and choir score are entered using only the
new ribbon, and the editor and both viewers are shown side by side in light
and dark.

No editing command changed. Every button, menu item and palette entry sends a
message the Phase 2 editor already had, or presses the key the engine already
binds, so both key maps behave exactly as before.

![The editor, the web viewer and the Flutter viewer, in light (top) and dark (bottom)](images/editor-and-viewers.png)

## 1. Design tokens

- `design/tokens.json` (W3C Design Tokens format) holds the brand colors, the
  chrome colors for light and dark, the three page themes (white, dark,
  sepia), score colors (voices, linked repeats, selection), type, spacing,
  sizes, radii and motion.
- `pnpm tokens` generates the `notare-theme` crate's `tokens.rs`, the Flutter
  package's `notare_theme.dart` (`NotareTokens`), and viewer-core's
  `tokens.ts` and `tokens.css` (`--notare-*` custom properties). CI fails when
  a generated file is out of date.
- `notare-theme` adds the editor's `Chrome` (light and dark) and `Page`
  palettes, and tests that text and accent colors meet WCAG contrast.
- The viewers now take their page colors from the tokens. The dark page is
  `#1E1E24` with `#E6E4EC` ink, as designed. The web component also reads
  `--notare-ink`, `--notare-page` and `--notare-accent` from the host page, so
  a site can theme it with CSS alone. The golden images are unchanged.

## 2. Brand assets

- The window icon on every platform is `design/icons/linux/notare-512.png`;
  the Windows executable also carries `design/icons/windows/notare.ico`
  (through `winresource` in `apps/desktop/build.rs`).
- The menu bar shows the N mark; About and the Start page show the full logo
  (its dark version in the dark theme).
- The Flutter example app and the website do not exist yet. When they are
  made they take their icons from `design/icons/` and their colors from the
  generated tokens.

## 3. Editor shell

- **Theme.** A custom Iced theme built from the chrome tokens, with Inter (4
  weights) for the interface and Bravura for note values on buttons.
- **Menu bar.** File, Edit, View, Sections and Help, drawn in the window with
  `iced_aw` on all three platforms for now (the native macOS menu is later
  work). Every item shows its shortcut and a check mark where it toggles.
- **Ribbon.** Seven tabs in Sibelius order (Home, Note Input, Notations, Text,
  Sections, Play, View), labelled groups of large, small and square buttons,
  and dropdowns for instruments, key, time, keyboard profile and Preview
  target. Note Input is the default tab. Ctrl+F1, a double-click on a tab or
  the chevron collapses it to tab names. Buttons for later phases (clipboard,
  clefs, barlines, slurs, hairpins, playback) are shown disabled, and their
  tooltip says which phase brings them.
- **Commands.** One table (`apps/desktop/src/commands.rs`) names every
  command with its icon, label, shortcut in each key map and whether it is
  enabled, and drives the ribbon, menus, Keypad, context menus and palette,
  so a tooltip always shows the shortcut that is really bound.
- **Panels.** The Arrangement panel (Arrangement, Views, Score) and the
  Inspector, resizable by dragging their edges (200 to 400 px) and hidden with
  F9 and F10. The status bar shows note input, voice, duration and mode, the
  section, concert pitch, zoom and the file.
- **Command palette.** Ctrl+Shift+K (Cmd+Shift+K on macOS) or the search box
  on the ribbon. Ctrl+K stays Chord Symbols, as in Phase 2, so the palette
  moved from the design's Ctrl+K to Ctrl+Shift+K. Rows show the shortcut and
  the ribbon tab.
- **Icons.** 56 Lucide icons (ISC, stroke 1.75) and 11 drawn for Notare
  (section, linked repeat, alternate ending, make independent, shelf,
  transpose section, Panorama, wrapped, Keypad, slur, hairpin), in
  `apps/desktop/icons/`.

## 4. Editor polish

- **Keypad.** Floats over the canvas, with Notes, Articulations and More
  layouts, drags by its title and closes or reopens from Note Input or View.
- **Note input.** An indigo caret, a shadow note under the pointer, the
  status bar's dot lit while input is on, and selections tinted by voice.
  Accidentals chosen on the ribbon or Keypad apply to the next mouse-entered
  note; otherwise mouse entry follows the key signature.
- **Toasts** confirm deleting a section or instrument with Undo, and show
  errors; they close after 4 s.
- **Start page** when the editor opens with no file: templates, Open,
  recent files and a tip.
- **Context menus** on the canvas for a section header, a note, Preview or
  empty space.
- **Themes.** System, Light or Dark chrome; White, Dark or Sepia page; and
  Compact density for small screens (smaller controls and ribbon). All are in
  View and Preferences, and are remembered.
- **Preferences and About** dialogs.

## How the gate was met

`apps/desktop/src/gate_ribbon.rs` enters both Phase 2 scores with no keyboard
shortcut at all. Every command comes from a ribbon button or dropdown, and the
test checks that the button is on its tab and enabled before pressing it.
Notes are placed with the mouse at the caret; text goes into the text box and
the side panels.

- **Lead sheet.** F major from Notations › Key signature, tempo and pick-up in
  the Inspector, 13 notes by mouse with durations and a flat from the ribbon,
  Chord Symbols, lyrics, a Rehearsal Mark, a grace note and an accent; a
  chorus from Sections › New section with a Shift-click chord; two alternate
  endings; the linked repeat's own lyrics; Undo and Redo.
- **Choir.** Finale Simple from Note Input › Keyboard, four parts by mouse, a
  second alto voice from Note Input › Voice, lyrics in two parts, a linked
  repeat, an Amen section and a women's view chosen in View › Target.

Both are saved, opened again, validated, and painted with the CPU renderer on
the board and in Preview, in the light and dark themes (`target/gate/`). The
Phase 2 key-driven gate (`gate.rs`) still passes unchanged.

The screenshots above are the editor at 1280 × 800 with
`fixtures/harbor-lights.notare.json`, the web component in Chromium and the
Flutter painter, each in light and dark.

## Known limits

- With the software renderer (tiny-skia, used with `--cpu-render` or without a
  GPU), the dimmed backdrop behind dialogs does not dim the score canvas, and
  shadows are left off dialog cards because tiny-skia drew them black under
  the backdrop.
- The native macOS menu bar, the viewers' floating control bar and a Material
  theme for Flutter hosts are left for later; Flutter hosts can build one from
  `NotareTokens` today.
