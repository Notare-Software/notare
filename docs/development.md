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
| Web packages | `pnpm install`, `pnpm build:wasm`, `pnpm build`, `pnpm typecheck`, `pnpm test` |
| Flutter package | `cargo build -p notare-ffi`, `flutter pub get` at the root, then `flutter analyze` and `flutter test` in `packages/viewer-flutter` |
| Schema | `pnpm validate:fixtures` |

`cargo build` and `cargo test` at the root skip the desktop editor, which pulls
in the GPU stack; build it with `-p notare-desktop`.

`pnpm build:wasm` needs `wasm-bindgen-cli` at the version in `Cargo.lock`
(`cargo install wasm-bindgen-cli --version <version> --locked`). The Flutter
tests load the core from `target/debug`, so build `notare-ffi` first.

After changing `crates/notare-ffi/src/api`, run
`flutter_rust_bridge_codegen generate` in `packages/viewer-flutter` and commit
the generated files.

## Display list snapshots

`fixtures/display-lists/` holds the display list the core lays out for each
fixture. The web and Flutter tests read these files, so all renderers test the
same input. After an intended layout change run
`UPDATE_SNAPSHOTS=1 cargo test -p notare-layout` and commit the changes; CI fails
if they are out of date.

## Golden images

Every renderer draws each fixture at 10 pixels per staff space and the result
is compared with the Vello reference images in `fixtures/goldens/`.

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
`target/goldens/diff/`, and CI uploads them as an artifact.

Vello needs a GPU or a software Vulkan driver such as Mesa's lavapipe
(`mesa-vulkan-drivers` on Ubuntu). Chromium is started with
`--font-render-hinting=none`, because its default hinting differs between
machines. After an intended change to the layout or a painter, render into
`fixtures/goldens` and commit the new images.

## CI

One workflow, `.github/workflows/ci.yml`. A `changes` job uses path filters to
decide which jobs run:

| Job | Runs when these change |
| --- | --- |
| `rust` | `crates/`, `apps/desktop/`, Cargo files, `fixtures/`, `schema/`, `fonts/` |
| `desktop` (Linux, macOS, Windows) | `crates/`, `apps/desktop/`, Cargo files, `fonts/` |
| `web` | `packages/viewer-core/`, `packages/viewer-angular/`, pnpm files, `crates/`, `fixtures/`, `schema/`, `fonts/`, its scripts |
| `flutter` | `packages/viewer-flutter/`, `pubspec.yaml`, `crates/`, `fixtures/`, `schema/`, `fonts/` |
| `schema` | `schema/`, `fixtures/`, `fonts/` |
| `dco` | every pull request |

`ci-ok` passes when every job that ran passed; make it the required check in
branch protection.
