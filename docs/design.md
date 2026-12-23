# Notare design system

*Owner: Anthony · approved 2026-12-20. This page is the source of truth for how Notare looks; propose changes in an issue or edit this page.*

## Summary

This page sets one look for every Notare surface: the desktop editor, the Flutter and Angular viewers, the app icons and the website. The editor comes first because it has the most chrome; the viewers and website take the same tokens. The work is **Phase 2.5, Look and feel** in the [roadmap](spec.md#roadmap), after the Phase 2 editor works end to end and before Phase 3 adds MusicXML and playback.

What it decides:

- **Brand.** The flowing N built from two eighth notes is the mark. It is shaded indigo to teal and stands as the first letter of the wordmark, with “otare” in Poppins.
- **Personality.** Calm and paper-first: the score is the brightest thing on screen and the chrome stays quiet around it.
- **Tokens.** Every color, size and spacing value is a named token, defined once and exported to Rust, Dart and CSS, with light and dark themes and a sepia page.
- **Editor window.** A ribbon of seven tabs, a native menu bar, a left Arrangement panel, a right Inspector, a status bar and a floating Keypad, in Sibelius vocabulary.
- **Icons.** Lucide outlines (ISC license) for general commands and Bravura glyphs for anything musical, so buttons match the score exactly.

The current editor is a row of grey default buttons; Phase 2.5 replaces it with this design without changing any command.

## Design principles

Notare should feel like a well-lit desk with good paper on it: the music is the subject, and every control earns its place by being faster than the shortcut it replaces.

1. **The score is the brightest thing on screen.** Chrome uses quiet neutrals; only the canvas page is pure white (or the reader’s sepia). Color in the chrome is reserved for selection, the active input state and errors.
2. **Keyboard first, mouse obvious.** Every ribbon button shows its shortcut in the tooltip and in menus. A Sibelius or Finale user should be able to ignore the ribbon entirely; a new user should be able to do everything with it.
3. **Familiar vocabulary.** Sibelius and Finale names (Keypad, Inspector, Rehearsal Mark, Panorama) and the same ribbon tab order where it makes sense, so switching costs little.
4. **Modes are always visible.** Note input on or off, Insert or Overwrite, current voice, current duration and Concert pitch each have a fixed spot and a color, so the user never types into the wrong mode.
5. **One look everywhere.** Desktop, web and mobile share the same tokens, music font and text font, so a score shared from the editor looks the same on a phone.
6. **Calm, not decorative.** No gradients, glass or shadows beyond a single elevation for floating panels. Motion is short (120 to 180 ms) and only explains a change, such as the canvas scrolling to a section.

## Brand

The logo is the N mark followed by “otare”, so the mark is the first letter of the name. The N is two eighth notes whose stems form the uprights and whose beam is a folded ribbon, shaded from indigo at the lower left to teal at the upper right. Anthony’s two SVG files are the masters; every other version is exported from them.

![The Notare logo on light and dark, the app icons for macOS, iOS light and dark, and Android, the one-color N, and the N from 256 px down to 16 px](../design/logo/logo-preview.png)

### Logo files

| File | What it is | Use |
| --- | --- | --- |
| `notare-logo.svg` | Master: N mark plus “otare” | Website header, About box, README, store listings on light backgrounds |
| `notare-logo-dark.svg` | The logo with “otare” in #ECEBF0 | Dark backgrounds |
| `notare-logo-n.svg` | Master: the N mark alone | Large uses of the mark |
| `notare-logo-n-square.svg` | The N centred on a square canvas | Avatars, social profiles, Linux icon |
| `notare-logo-n-small.svg`, `notare-logo-n-small-square.svg` | The N with only its main gradient, no shade or highlight | 32 px and below, favicon |
| `notare-logo-n-mono.svg`, `notare-logo-n-mono-white.svg` | Solid indigo and solid white N | Monochrome uses: tray, menu bar, single-ink print |

All files are in the project’s `design/logo/` folder. The wordmark is already converted to outlines, so no file needs Poppins installed and the font never ships with the product. There is no subtitle version for now.

### Brand colors

Taken from the logo’s main gradient, lower left to upper right.

| Name | Hex | Contrast on white | Use |
| --- | --- | --- | --- |
| Notare indigo | #3E3BC0 | 8.1:1 | Gradient start, the “otare” wordmark, accent in every app |
| Notare blue | #315CC6 | 6.0:1 | Gradient, links on the website |
| Ocean | #2286BC | 4.0:1 | Gradient; large text only |
| Notare teal | #26BCB8 | 2.3:1 | Gradient end; decoration only on light backgrounds, fine on dark (7.4:1 on #1A1A20) |

The gradient appears only in the mark and in large brand moments (splash, website hero); app chrome stays flat.

### Wordmark

- “otare” is set in **Poppins** Regular in Notare indigo on light backgrounds and #ECEBF0 on dark ones, always as outlines (text converted to paths), so Poppins is never bundled.
- Apps keep **Inter** for interface text, titles and lyrics; Poppins appears only inside the logo files.
- Clear space around the logo equals the height of the N’s note head on every side.
- Don’t recolor the gradient, outline the mark, retype the wordmark in a live font, or stretch either file.

### App icons

Every app icon is exported from the N master and is in the project’s `design/icons/` folder, one subfolder per platform.

| Platform | Design | Files |
| --- | --- | --- |
| macOS | N on an off-white #F6F5F2 rounded square (824 px on Apple’s 1024 grid) with a soft shadow | `macos/notare.icns`, `macos/icon-macos.svg` |
| Windows | N on transparent; the small N at 16, 24 and 32 px, the full N from 48 to 256 px | `windows/notare.ico` |
| Linux | N on a transparent square | `linux/notare.svg`, `linux/notare-512.png` |
| iOS and iPadOS | Full-bleed #F6F5F2 square (the system rounds it), with a dark variant on #1A1A20 | `ios/ios-1024.png`, `ios/ios-dark-1024.png`, SVG sources |
| Android | Adaptive icon: N foreground inside the 66 dp safe zone, #F6F5F2 background, black monochrome layer for themed icons | `android/android-foreground.svg` and `.png`, `android/android-monochrome.svg` and `.png` |
| Web | Small N favicon, opaque 180 px touch icon | `web/favicon.svg`, `web/favicon.ico`, `web/apple-touch-icon.png` |

The Android SVGs still need converting to vector drawables in Android Studio when the Flutter app is set up. The `.notare` file-type icon is not made yet; it waits until the editor registers the file type.

## Editor window

The window has five fixed regions around the canvas, and at 1280 × 800 the canvas keeps about 60% of the screen. Panels collapse from the View tab or with the keyboard profile's panel keys (F9 and F10 in Notare's own defaults, Ctrl+Alt+letter in the Sibelius profile, Ctrl or Cmd+7 and 9 in the Dorico profile), and Ctrl or Cmd+F1 collapses the ribbon, giving a nearly full-screen score.

![Editor window wireframe: menu bar, ribbon tabs and groups across the top, Arrangement panel on the left, score canvas with a floating Keypad in the middle, Inspector on the right, status bar at the bottom](../design/editor-window.png)

The active ribbon tab and the selected section share the indigo accent, and the status bar’s dot turns indigo whenever note input is on. The Keypad floats over the canvas and can be dragged or closed.

## Ribbon, menus and shortcuts

The ribbon has seven tabs in Sibelius order, each split into labelled groups of large and small buttons. It can collapse to tab names only (Ctrl or Cmd+F1, or double-click a tab), and the canvas gains its 92 px back.

| Tab | Groups | Phase |
| --- | --- | --- |
| Home | Clipboard (cut, copy, paste, paste as linked repeat) · Instruments (add, remove, reorder) · Select (all, bar, section, more) · Undo history | 2.5 |
| Note Input | Input (on/off, Insert, Keypad toggle) · Durations · Accidentals · Voice 1 to 4 · Tuplets · Grace notes · Ties · Edit · Noteheads · Tie shape · Beams · Keyboard profile | 2.5 |
| Notations | Clefs · Key signature · Time signature · Barlines · Articulations · Holds · Slurs, hairpins and lines · Ornaments · Dynamics · Jazz · Tremolos · Arpeggios · Fingering | 2.5 |
| Text | Lyrics · Chord Symbols · Expression · Technique · Rehearsal Mark · Tempo · Text styles | 2.5 |
| Sections | New section · Linked repeat · Duplicate · Make independent · Alternate ending · Transpose section · Shelf | 2.5 |
| Play | Transport · Tempo · Mixer · MIDI input device | 3 |
| View | Edit or Preview · Target (score, view, instrument) · Device frame · Concert pitch · Zoom and Fit · Panels · Theme | 2.5 |

The **Note Input** tab is the default when a file opens. The **File** commands live in the menu bar and a File backstage page, not in a ribbon tab, so the ribbon stays about music.

### Menu bar

On macOS the menu bar will be the system one (through the `muda` crate); until then, and on Windows and Linux, it is a slim 28 px in-window bar drawn with the `iced_aw` menu widget ([iced\_aw 0.14 menu](https://docs.rs/crate/iced_aw/0.14.1/source/src/widget/menu/README.md)). Menus: **File** (New, Open, Open recent, Save, Save as, Import, Export, Score Info, Preferences, Quit), **Edit** (Undo, Redo, Cut, Copy, Paste, Select, Find bar), **View** (mirrors the View tab), **Notations** (opens each popover), **Sections**, **Help** (Shortcuts, Report a bug, About with the renderer in use). Every menu item shows its shortcut.

### Context menus

Right-click shows commands for what is under the pointer only, at most 12 items, grouped by separators: a note (Respell, Flip stem, Add to chord, Voice, Delete), a bar (Cut, Copy, Paste, Insert bar, Delete bars), a section header (Rename, Linked repeat, Duplicate, Add alternate ending, Transpose, Collapse, Delete), an Arrangement entry (the same, plus Make independent), and empty canvas (Paste, Add section, Fit).

### Shortcuts

Shortcuts come from the keyboard profile (Sibelius, Finale, Dorico or custom) chosen in Preferences, and the ribbon reads them from the same table, so a tooltip always shows the shortcut that is really bound. The selected profile's keys win; only the short app-wide list in the [spec](spec.md#note-input) (file, undo, clipboard, zoom, Esc, the ribbon toggle and F6) works the same in every profile. A searchable **Command palette** runs any command by name and shows its shortcut and ribbon tab; it is how new users learn the keys. Its key belongs to the profile: Ctrl or Cmd+Shift+K in Notare's own defaults and the Finale profile, `,` (comma) in the Sibelius profile, like Sibelius's Command Search, and J in the Dorico profile, like Dorico's jump bar. The search box on the ribbon opens it in every profile.

## Color system

One accent, **Notare indigo #3E3BC0**, carries brand, selection and the active input state; everything else in the chrome is a warm neutral. Colors are named tokens (`surface.canvas`, `accent.default`), never hex values in widget code, so a theme is just a different token table.

### Chrome tokens

| Token | Light | Dark | Use |
| --- | --- | --- | --- |
| `surface.window` | #F6F5F2 | #1A1A20 | Window, panels, ribbon |
| `surface.raised` | #FFFFFF | #24242C | Floating panels, menus, Keypad |
| `surface.canvas` | #E9E8EE | #121217 | Desk behind the score strips |
| `surface.page` | #FFFFFF | #FFFFFF (or dark page, see below) | Score strip background |
| `border.subtle` | #E2E0E8 | #33333D | Panel and group dividers |
| `text.primary` | #1C1B22 | #ECEBF0 | Labels and values |
| `text.secondary` | #5C5A66 | #A3A0B0 | Group names, hints, shortcuts |
| `accent.default` | #3E3BC0 | #8F95F0 | Selection, active toggle, focus ring |
| `accent.tint` | #3E3BC0 at 12% | #8F95F0 at 16% | Selected row, hovered section |
| `status.error` | #B3261E | #F2B8B5 | Errors, a bar that does not add up |
| `status.warning` | #A15C00 | #FFB869 | Warnings |

Contrast checked against WCAG 2.2: text.primary on surface.window is 15.7:1, text.secondary 6.2:1, and white text on accent.default 8.1:1, all above the 4.5:1 minimum. In dark mode text.secondary is 6.8:1 and accent 6.4:1.

### Score colors

| Token | Value | Use |
| --- | --- | --- |
| `score.ink` | #1C1B22 | Notes, staves, text on the page |
| `score.voice1` to `voice4` | #1F5FCC, #1F8A4C, #C25E00, #C2338A | Selected notes per voice, as Sibelius colours them; all at least 4.2:1 on white |
| `score.selection` | accent.default | Selection box, selected objects in voice 1 |
| `score.linked` | ink at 40% | Greyed source notes in an expanded linked repeat |
| `score.shadow` | accent at 50% | Shadow note under the pointer in mouse entry |
| `score.caret` | accent.default, 2 px | Input caret |
| `score.outofrange` | #B3261E | Notes outside the instrument’s range |

### Themes

- **Light** and **Dark** for the chrome, following the system setting by default (View tab and Preferences can force one).
- In dark chrome the page stays white by default, as in Dorico and Sibelius, because engravers judge spacing on paper. A **Dark page** option inverts the page (#1E1E24 page, #E6E4EC ink) for night work and is the same dark page the viewers use.
- **Sepia** is a page option only (#F4ECD8 page, #2B2622 ink, 12.7:1), matching the viewer’s `theme: sepia`.

## Typography and spacing

The UI uses **Inter**, the same font already bundled for titles and lyrics, so the editor needs no second text font. Music in the UI (duration buttons, Keypad, clef pickers) is set in **Bravura**, so a button shows exactly the glyph the score will draw.

| Token | Size / line height | Weight | Use |
| --- | --- | --- | --- |
| `type.title` | 18 / 24 px | 600 | Inspector header (“Verse”), dialog titles |
| `type.heading` | 13 / 18 px | 600 | Panel section names, ribbon tab names |
| `type.body` | 13 / 18 px | 400 | Labels, menu items, fields |
| `type.caption` | 11 / 14 px | 500 | Ribbon group names, shortcuts, status bar |
| `type.mono` | 12 / 16 px | 400 | Values that must line up: bar:beat positions, tempo |
| `type.glyph` | 20 px Bravura | n/a | Note, rest and accidental buttons |

Sizes follow the system text scale: at 125% Windows scaling or a larger macOS text size, every token scales together.

### Spacing and sizing

All spacing is a multiple of 4 px: `space.1` 4, `space.2` 8, `space.3` 12, `space.4` 16, `space.6` 24, `space.8` 32.

| Element | Size |
| --- | --- |
| Menu bar (Windows, Linux) | 28 px tall |
| Ribbon tabs row | 32 px |
| Ribbon body | 92 px: large buttons 64 × 72, small buttons 24 px tall with 20 px icons |
| Panel width | Arrangement 240 px, Inspector 280 px, both resizable 200 to 400 px and collapsible |
| Status bar | 24 px |
| Controls | 28 px tall (fields, dropdowns, buttons in panels); 32 px hit target minimum |
| Corner radius | 6 px controls, 8 px panels and score strips, 12 px floating panels |
| Panel padding | 12 px; 8 px between related rows, 16 px between groups |

A **Compact** density in Preferences drops controls to 24 px and the ribbon body to 76 px for small laptop screens.

## Iconography

Icons come from two sources with one look: **Lucide** for general commands and **Bravura glyphs** for anything musical, plus a small set of custom icons drawn on Lucide’s grid for Notare-only ideas.

| Source | Covers | License | How it ships |
| --- | --- | --- | --- |
| [Lucide](https://lucide.dev/license) | Open, save, undo, cut, copy, paste, zoom, panels, play, settings, search, about | ISC | SVGs compiled into the binary with `iced`’s svg widget; only the icons used are vendored |
| Bravura (SMuFL) | Durations, rests, dots, accidentals, clefs, articulations, dynamics, barlines, tuplets | SIL OFL, already in `fonts/bravura/` | Drawn as text in Bravura, scaled to the button |
| Notare custom | Section, linked repeat, alternate ending, shelf, make independent, Panorama, Wrapped, device frames | Apache-2.0 (ours) | SVG on the Lucide grid |

Rules for every non-glyph icon:

- 24 px grid drawn at 20 px in small buttons and 32 px in large ones, 1.75 px stroke, round caps and joins, no fills except for a dot or a filled note head.
- `currentColor` only, so icons follow `text.primary`, `text.secondary` or `accent.default` with the theme.
- Every icon button has a text label (large buttons) or a tooltip with name and shortcut (small buttons). No icon is the only way to find a command.
- Custom icons are reviewed side by side with neighbouring Lucide icons at 100% and 200% before merging.

Nine custom icons are needed for Phase 2.5: section, linked repeat, alternate ending, make independent, shelf, transpose section, Panorama, Wrapped and Keypad.

## Viewers and website

The viewers have almost no chrome, so their look is mostly the page: the same ink, page colors, music font and text font as the editor, from the same tokens. Their controls follow each platform’s conventions, tinted with Notare indigo.

### Shared tokens

Tokens live in one file, `design/tokens.json` (W3C Design Tokens format), and a build step generates `notare-theme` for Rust, `notare_theme.dart` for Flutter and `tokens.css` custom properties for the web. Changing a color is one edit that every client picks up, and the golden tests catch any drift in score colors.

### Flutter viewer

- Material 3 `ThemeData` built from the tokens: `colorScheme.primary` is Notare indigo, surfaces use the neutral tokens, Inter is the text theme.
- The package exposes `NotareTheme.light`, `.dark` and `.sepia` so host apps can match or override it.
- Controls (play, transpose, target picker) float in a pill-shaped bar over the music, `surface.raised` with 12 px radius, and fade out 3 s after the last touch so the music has the whole screen.

### Angular viewer and web component

- Styling is only through CSS custom properties (`--notare-accent`, `--notare-page`, `--notare-ink` and so on) so any host site can theme it without touching internals.
- The same floating control bar as Flutter, built with plain HTML buttons and Lucide icons.
- `theme="system"` follows `prefers-color-scheme`; sepia is opt-in.

### Website and docs

- The website and wiki use the horizontal lockup in the header, Inter for text, `surface.window` as the page background and Notare indigo for links and buttons.
- The hero is the one place the full gradient appears at large size, beside a live `<notare-viewer>` playing a fixture score, so the first thing a visitor sees is real music drawn by the product.
- Screenshots in docs are taken in the light theme at 2×, 1280 × 800 window.

## Editor workflows and interaction

The editor’s interaction design rests on one rule: the user can always see what the next keypress will do.

### Note input

- **Input on** paints a 2 px accent caret, tints the active section header with `accent.tint`, and shows “Note input · Voice 1 · Quarter · Overwrite” in the status bar. Esc turns it off and the tint clears.
- The **caret** shows how notes will be typed: a bar across each end for Insert, a plus at the top for chords, a block in the middle for rests, dots for re-input pitches, half the height for grace notes, and a ring at the foot when Force Duration is on. The status bar says the same in words. The selected note is not highlighted while the caret shows.
- A **popover** is one text field with a title, a hint and a Done button on `surface.raised`, under the caret, note or marking it belongs to. Choices, where there are any, are listed under the field. A mistake replaces the hint with the reason and keeps the text. Return writes the entry and Esc closes it.
- The **Keypad** is a floating 4 × 5 grid in Bravura glyphs, laid out as Sibelius’s numeric keypad, with layout tabs (common notes, more notes, beams and tremolos, articulations, accidentals). It docks to the lower right by default and remembers its position.
- Mouse entry shows the shadow note at 50% accent; Shift adds a small + badge beside it to show it will join the chord.

### Selection and editing

- Selected notes take their voice color; a selection box is a 1 px accent outline with 8% fill.
- Hovering a section strip raises its border to `accent.default` at 40%; clicking a section header selects the section and shows it in the Inspector.
- Linked repeats draw as a slim 32 px row with a link icon and “Verse 2, linked to Verse”; the expand chevron reveals greyed source notes and an active lyric line.

### Feedback

- Errors appear as a toast above the status bar for 4 s with an Undo button where it applies, never as modal dialogs.
- Unsaved changes show a dot in the window title and the status bar says “Edited”. Autosave state appears there too.
- Long work (import, export) shows a determinate progress bar in the status bar, not a blocking dialog.

### First run

Opening Notare with no file shows a **Start** page on the canvas: New score (choose instruments from templates: lead sheet, choir SATB, rhythm section, piano), Open, Recent files with thumbnails from the `.notare` file’s built-in thumbnail, and a one-line hint to try Ctrl or Cmd+K.

## Accessibility and platform conventions

Every surface meets WCAG 2.2 AA: 4.5:1 for text, 3:1 for icons and focus rings, and nothing communicated by color alone.

- **Keyboard.** Every command is reachable without a mouse; F6 cycles focus between ribbon, panels, canvas and status bar; the focus ring is 2 px `accent.default` with 2 px offset.
- **Color alone.** Voice colors are backed by the voice number in the status bar and Inspector; out-of-range notes also get a small warning mark in the margin.
- **Screen readers.** Iced’s accessibility support is still limited, so the editor’s panels expose labels where Iced allows and the viewers (Flutter and web, which have mature accessibility) announce section names and bar numbers during playback. Revisit the editor when Iced’s AccessKit work lands.
- **Motion.** Honor the system Reduce motion setting: auto-scroll still moves, but panel transitions are instant.
- **Platform conventions.** macOS gets the system menu bar, Cmd shortcuts and the traffic-light buttons; Windows and Linux get the in-window menu bar and Ctrl shortcuts. Dialogs use native file pickers (`rfd`). The ribbon and panels look the same on all three, so docs and screenshots apply everywhere.

## Implementation plan

Phase 2.5 is four pull requests, in this order, none of which changes an editing command:

1. **Tokens.** `design/tokens.json`, the generator, and the generated Rust, Dart and CSS files. Viewers switch to the tokens; golden images must not change.
2. **Brand assets.** The refined N as SVG masters (full, flat, one-color), lockups, and every app and file icon in `design/brand/`, wired into the desktop bundle, Flutter example app and website.
3. **Editor shell.** Custom Iced theme from the tokens, menu bar, ribbon with all seven tabs, panels, status bar, Lucide and custom icons, Command palette.
4. **Editor polish.** Keypad, note-input states, toasts, Start page, dark theme and Compact density, plus screenshots for the wiki.

Gate: the Phase 2 lead sheet and choir score are entered end to end using only the new ribbon, with screenshots of the editor and both viewers in light and dark side by side.

In the event the four parts landed together; [Phase 2.5](phase-2.5.md) records what was built and where it differs from this plan.

### Decisions

Anthony approved the design on 2026-12-20 and agreed every recommendation below.

| # | Decision | Recommendation |
| --- | --- | --- |
| 1 | Add Phase 2.5 to the roadmap? | Yes, between Phase 2 and Phase 3 |
| 2 | Is the N concept the final mark? | Decided: Anthony’s SVG files are the masters |
| 3 | Wordmark case | Decided: the N mark followed by “otare” in Poppins |
| 4 | App icon tile on macOS and iOS | Off-white tile so the gradient N reads clearly; indigo tile as the alternative |
| 5 | Ribbon or toolbar? | Ribbon, as you asked, collapsible to tab names |
| 6 | Page color in dark theme | White by default, Dark page as an option |
| 7 | General icon set | Lucide (ISC); Phosphor (MIT) is the fallback if Lucide lacks something |
