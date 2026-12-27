# Contributing to Notare

Thanks for helping build Notare. This guide covers how to propose changes and
the sign-off every commit needs.

## Before you start

- For anything bigger than a small fix, open an issue first so we can agree on
  the approach. The product spec and decisions in
  [`docs/`](docs/README.md) describe where the project is going.
- Notare uses Sibelius vocabulary wherever Sibelius has a term (Bar, not
  Measure). New code, UI text and docs should use the [glossary](docs/spec.md#glossary).

## Developer Certificate of Origin (DCO)

Notare does not use a contributor license agreement. Instead, every commit must
be signed off under the [Developer Certificate of Origin 1.1](https://developercertificate.org).
Signing off certifies that you wrote the change, or otherwise have the right to
submit it under the project's open-source license (Apache-2.0).

Sign off by adding a line to each commit message, using your real name and an
email address you can be reached at:

```
Signed-off-by: Jane Doe <jane@example.com>
```

Git adds it for you with `git commit -s`. To sign off commits you already made
on a branch:

```sh
git rebase --signoff main
git push --force-with-lease
```

A CI check fails on pull requests that contain commits without a sign-off.

## Making a change

1. Fork the repository and create a branch from `main`.
2. Make your change, with tests. The parts of the repository each have their
   own checks:

   | You changed | Run |
   | --- | --- |
   | `crates/`, `apps/desktop/` | `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` |
   | `packages/viewer-core`, `packages/viewer-angular` | `pnpm build:wasm`, `pnpm build`, `pnpm test` |
   | `packages/viewer-flutter` | `cargo build -p notare-ffi`, then `dart format .`, `flutter analyze`, `flutter test` |
   | `crates/notare-ffi/src/api` | `flutter_rust_bridge_codegen generate` in `packages/viewer-flutter`, and commit the generated files |
   | `schema/`, `fixtures/` | `pnpm validate:fixtures`, `cargo test -p notare-model` |

3. If you changed the layout on purpose, refresh the display list snapshots
   with `UPDATE_SNAPSHOTS=1 cargo test -p notare-layout` and the reference
   images with `cargo run -p notare-vello --example render-goldens -- fixtures/goldens`,
   and commit both. The web and Flutter tests check against them (see the
   README for the golden image checks).
4. Open a pull request. CI validates only the parts you touched. The builds for
   each platform and the web, Flutter and GPU image checks are
   [started by hand](docs/development.md#builds).

## The file format

Schema version 1 grows in place until Notare's first public release, when it is
frozen. A change to the file format needs:

- the field in `schema/v1/score.schema.json` and in `crates/notare-model`, both
  optional, so that scores saved before it still open,
- a check in `crates/notare-model/src/validate/` if it can contradict another field,
- fixture coverage, since every fixture is loaded and round-tripped in CI,
- a line in the [file format](docs/file-format.md).

After the freeze a change needs a new `schemaVersion` with a migration instead.

Never drop unknown fields on load: older editors must not strip newer data.

## Code style

- Rust: `rustfmt` defaults, no `unsafe` (the workspace forbids it), public items
  documented. Clippy refuses a function of more than 150 lines. The few that
  were longer when the limit came in say so with
  `#[expect(clippy::too_many_lines)]`; split a new one instead of adding to
  them, unless it is one long list.
- The [code map](docs/code-map.md) says where things are and where to add a
  command, a marking, a key or a file version.
- TypeScript: strict mode, no `any` in public APIs.
- Dart: `dart format` and `flutter_lints`, public members documented.

## License

By contributing, you agree that your contributions are licensed under the
Apache License 2.0, as stated in your DCO sign-off.
