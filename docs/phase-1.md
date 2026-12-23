# Phase 1: core and viewers

From the roadmap: the model, transposition, Panorama and Wrapped layout;
Angular and Flutter viewers with orientation, transpose and views; play, pause
and jump with tempo-driven auto-scroll.

**Gate:** schema version 1 is frozen, and the fixture lead sheets pass golden
tests on phone, tablet and desktop.

The work landed in four stacked pull requests.

## 1. Schema, model and engine (#3)

- **Schema version 1 completed** in `schema/v1/score.schema.json` with the
  matching Rust types: key, time and tempo changes, clef changes, tuplets,
  barlines, Rehearsal Marks, Expression, Technique and plain text, stem and
  beam overrides, articulations, grace notes, accidental display, swing feel,
  the full list of line kinds, lyric extenders, brackets and braces, CCLI
  numbers and short instrument names. Validation checks the new references.
- **`.notare` archive**: ZIP with `score.json`, `meta.json`
  (`schema/v1/meta.schema.json`), an optional thumbnail and assets. Writing is
  deterministic; reading caps sizes and rejects unsafe asset names.
- **Engine**: bars through the whole song (a short last bar joins the next
  section's pick-up, decision 1), the tempo map (milliseconds for every
  moment, with tempo changes), and transposition by interval that respells
  keys, notes and Chord Symbols for the simpler key.
- A new fixture, `harbor-lights.notare.json`, uses every Phase 1 feature. See
  [File format](file-format.md).

## 2. Layout and painters (#4)

- **Engraving** in `notare-layout`: beams, stems, flags, ties, slurs, tuplets,
  grace notes, articulations, accidentals with per-bar state, clef, key and
  time changes, barlines, ottavas, hairpins, dynamics, Chord Symbols, lyrics
  with hyphens and extenders, tempo marks, Rehearsal Marks, section names,
  bar numbers, brackets, braces and instrument names.
- **Panorama and Wrapped.** `layout(score, options)` chooses the mode from the
  viewport, sizes the staff for phone, tablet or desktop, breaks and justifies
  lines, and hides empty staves in Wrapped. It returns the display list and a
  **timeline** that maps time to positions, lines, entries, bars and
  Rehearsal Marks.
- **Font metrics** are generated from the bundled fonts
  (`scripts/gen-metrics.py`), so native and WebAssembly builds lay out
  identically.
- **Display list version 2** adds paths, scaled glyphs and more text styles,
  painted by Vello, Canvas 2D and Flutter.

## 3. Viewers (#5)

- `<notare-viewer>`, `<notare-ng-viewer>` and `NotareViewer` follow their
  orientation, take every renderer input from the spec (target, Concert Pitch,
  transpose, layout, zoom, theme), read `.notare` bytes, and implement
  `play`, `pause`, `jumpTo`, `setTempoScale` with `position`, `sectionChange`
  and `ended` events. See [Using the viewers](viewers.md).
- `rit.` and `accel.` lines change the tempo gradually, and the layout draws
  them along with trill, pedal and glissando lines.
- Tests: the playback clock in TypeScript and Dart, Flutter widget tests, and
  `pnpm test:browser`, which drives `<notare-viewer>` in Chromium.

## 4. Freeze (this PR)

- Schema version 1 is final. `schema/frozen.json` records the hash of each
  v1 file and CI fails if one changes (`pnpm check:schemas`).
  [File format](file-format.md#changing-the-format) explains how to make a v2.
- This page and [Using the viewers](viewers.md).

## The gate

- **Schema v1 frozen.** See above. The freeze was lifted before Phase 3, since
  no scores existed outside this repository; see the
  [file format](file-format.md#changing-the-format).
- **Golden tests on phone, tablet and desktop.** `fixtures/goldens/devices.json`
  defines three presets: phone 390×844, tablet 820×1180 and desktop 1280×800,
  each at a pixel ratio of 2. For every fixture (the lead sheets
  `morning-song` and `harbor-lights`, plus `c-major-scale` and `two-endings`)
  and every preset, the core's layout is snapshotted in
  `fixtures/display-lists/` and the Vello reference image is in
  `fixtures/goldens/`. CI checks that native, WebAssembly and Dart produce the
  same layout, and that Chromium and Flutter paint images matching the
  references: 12 of 12 pass on each renderer.

**Gate met** once #6 merges with a green `ci-ok`.

## Known limits

- The viewers scroll only; sound comes with MIDI playback in Phase 3
  (decision 11).
- A `rit.` slows to 75 % of the tempo by the end of its line and an `accel.`
  speeds up to 125 %; the new tempo holds until the next tempo mark. Files
  cannot set other amounts yet.
- The desktop editor still shows the Panorama layout only; Phase 2 replaces it
  with the editor canvas.
- Trill, pedal and glissando lines are drawn plainly (no accidentals on
  trills, no pedal changes inside one line).
