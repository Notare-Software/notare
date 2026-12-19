//! Dart bindings for the `notare_viewer` Flutter package.
//!
//! The public functions in [`api`] are what flutter_rust_bridge (v2) exposes to
//! Dart. `frb_generated.rs` here and `lib/src/rust/` in the Flutter package are
//! generated: after changing [`api`], run `flutter_rust_bridge_codegen generate`
//! in `packages/viewer-flutter` and commit both.

pub mod api;

#[allow(missing_docs, clippy::all)]
mod frb_generated;
