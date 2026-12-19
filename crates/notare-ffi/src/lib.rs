//! Dart bindings for the `notare_viewer` Flutter package.
//!
//! The public functions in [`api`] are what flutter_rust_bridge (v2) exposes to
//! Dart. The generated glue (`frb_generated.rs` here and `lib/src/rust/` in the
//! Flutter package) is added with the Phase 0 spike, by running
//! `flutter_rust_bridge_codegen generate` in `packages/viewer-flutter`.

pub mod api;
