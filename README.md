# Notare

Notare is an open-source music notation editor and viewer, built for reading
music on screens first. A song is an **arrangement** of reusable **sections**:
the desktop editor edits sections on an endless horizontal canvas with no pages
or system breaks, and the viewers join the sections into one song laid out for
the device, as one long scrolling line in landscape or wrapped lines in
portrait.

> **Status: Phase 2 (editor MVP) is done.** The desktop editor enters lead
> sheets and choir scores with Sibelius or Finale Simple keys or the mouse, and
> runs without a GPU. The web, Angular and Flutter viewers show scores and
> scroll them at the written tempo. The file format, schema version 1, is
> frozen at the first public release; until then it grows in place.

The product spec, architecture, roadmap and decisions are in
[`docs/`](docs/README.md).

## What's in this repository

| Path | What it is |
| --- | --- |
| `crates/notare-model` | Score types, JSON load and save, schema migrations |
| `crates/notare-engine` | Editing commands, transposition, performance order, tempo map |
| `crates/notare-layout` | The shared renderer: score in, display list out |
| `crates/notare-interchange` | MusicXML and MIDI (Phase 3) |
| `crates/notare-playback` | MIDI sequencer and synth (Phase 3) |
| `crates/notare-wasm` | WebAssembly bindings for the web viewer |
| `crates/notare-ffi` | Dart bindings (flutter_rust_bridge) for the Flutter viewer |
| `crates/notare-vello` | Paints the display list with Vello, for the desktop editor and golden images |
| `apps/desktop` | The desktop editor: native Rust, Iced UI, Vello notation canvas |
| `apps/test-angular` | Test app: opens the songs in `samples/` with the Angular viewer |
| `packages/viewer-core` | `@notare/viewer-core`: framework-free web viewer and `<notare-viewer>` Web Component |
| `packages/viewer-angular` | `@notare/viewer-angular`: Angular component around the web viewer |
| `packages/viewer-flutter` | `notare_viewer`: Flutter viewer for Android, iOS and web |
| `schema/` | JSON Schema for each version of the `.notare` file format |
| `fixtures/` | Test scores, the display list the core lays out for each, and reference images (`fixtures/goldens/`) |
| `fonts/` | Bravura, the default SMuFL music font, and Inter for text (both SIL Open Font License) |
| `docs/` | Product spec, architecture, roadmap and developer notes |

One Rust core does all the music work. The desktop editor links it directly;
the web and mobile viewers reach the same core through WebAssembly and
flutter_rust_bridge and only paint the display list it returns, so the music
looks the same everywhere.

## Building

You need [Rust](https://rustup.rs) (the version is pinned in
`rust-toolchain.toml`), [Node.js](https://nodejs.org) 22 or later with
[pnpm](https://pnpm.io) (`corepack enable`), and
[Flutter](https://flutter.dev) 3.32 or later for the Flutter package.

```sh
# Rust core (the desktop app is left out of the default build)
cargo test

# Desktop editor; pass a .notare.json file to open it
cargo run -p notare-desktop -- fixtures/morning-song.notare.json

# Web packages. build:wasm needs wasm-bindgen-cli at the version in Cargo.lock:
#   cargo install wasm-bindgen-cli --version <version> --locked
pnpm install
pnpm build:wasm
pnpm build
pnpm test
pnpm validate:fixtures

# Flutter package (a Dart pub workspace rooted at the repository). The tests
# load the core from target/debug, so build it first.
cargo build -p notare-ffi
flutter pub get
cd packages/viewer-flutter && flutter analyze && flutter test
```

### Golden images

Every renderer draws each fixture at 10 pixels per staff space and the result
is compared with the reference images in `fixtures/goldens/`, which Vello
renders. Small anti-aliasing differences are allowed; a missing, extra or
moved symbol fails.

```sh
cargo run -p notare-vello --example render-goldens -- target/goldens/vello
pnpm goldens:web            # Chromium, after pnpm build
# flutter test writes packages/viewer-flutter/build/goldens/flutter
pnpm goldens:compare target/goldens/vello target/goldens/web packages/viewer-flutter/build/goldens/flutter
```

Vello needs a GPU, or a software Vulkan driver such as Mesa's lavapipe
(`mesa-vulkan-drivers` on Ubuntu). After an intended change to the layout or a
painter, render into `fixtures/goldens` and commit the new images.

## The file format

A `.notare` file is a ZIP holding `score.json`, a small `meta.json`, an
optional `thumbnail.png` and an `assets/` folder. `.notare.json` is the same
`score.json` uncompressed, which is what the fixtures use. The schema for each
version is in [`schema/`](schema/); see [the spec](docs/spec.md#versioning)
for the rules on versioning and migrations.

## Contributing

Contributions are welcome. Please read [CONTRIBUTING.md](CONTRIBUTING.md): every
commit needs a `Signed-off-by` line under the Developer Certificate of Origin.
Everyone taking part is expected to follow the
[Code of Conduct](CODE_OF_CONDUCT.md). To report a security problem, see
[SECURITY.md](SECURITY.md).

## License

Notare is licensed under the [Apache License, Version 2.0](LICENSE). The bundled
Bravura font is licensed separately under the SIL Open Font License 1.1; see
[NOTICE](NOTICE).
