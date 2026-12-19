# Phase 0: foundations

From the roadmap: monorepo, CI, schema draft, Bravura font, fixture scores, and a
spike that draws one score in Iced, Angular and Flutter from one core.

**Gate:** the same display list paints matching images on all three platforms.

## Done in the repository skeleton

- **Monorepo.** Cargo workspace (`crates/`, `apps/desktop`), pnpm workspace for
  the `@notare` npm packages, and a Dart pub workspace for `notare_viewer`.
- **CI.** GitHub Actions with path filters: each job runs only when its part of
  the repository changed, a DCO sign-off check on pull requests, and one
  `ci-ok` job to require in branch protection.
- **Schema draft.** `schema/v1/score.schema.json` (JSON Schema 2020-12) and the
  matching Rust types in `notare-model`: load and save keep unknown fields at
  every level, newer files open read-only when `minReaderVersion` allows it, and
  the migration chain is in place (empty until v1 is frozen).
- **Fixture scores.** `fixtures/*.notare.json`: a lead sheet with a transposing
  trumpet, triplets, lyrics, a linked repeat with its own lyrics and a final
  chorus up a half step; a piano scale on two staves; and a tune with
  alternate endings and a Shelf section. Every fixture is schema-validated and
  round-tripped in CI.
- **Bravura** (OFL) with its SMuFL metadata, in `fonts/bravura/`.
- **Layout spike.** `notare-layout` turns a score into a JSON display list
  (glyphs, lines, text in staff spaces). The display list for each fixture is
  committed under `fixtures/display-lists/`, and the TypeScript and Dart
  painters are tested against those same files.

## Done for the gate (PR 2)

- **Desktop.** `notare-vello` paints a display list with Vello. The desktop
  editor shows the score in an Iced shader widget: scroll to move, Shift to
  scroll sideways, Ctrl or Cmd with the wheel to zoom around the cursor.
- **Web.** `notare-wasm` is built with wasm-bindgen. `<notare-viewer>` and the
  Angular component take a score and lay it out through the core; Bravura and
  Inter are bundled as woff2.
- **Flutter.** `notare-ffi` is bound with flutter_rust_bridge 2.13 and built by
  a cargokit plugin. `NotareViewer(score: ...)` lays out through the core;
  Bravura and Inter are bundled.
- **Text font.** Inter (OFL) for titles, section names and lyrics, set without
  kerning on every platform so the renderers agree.
- **Golden images.** `fixtures/goldens/` holds the Vello reference images, at
  10 pixels per staff space. CI renders every fixture on Vello (Mesa lavapipe),
  Chromium and Flutter and compares each with the reference.

**Gate met:** all three renderers match the references in CI.
