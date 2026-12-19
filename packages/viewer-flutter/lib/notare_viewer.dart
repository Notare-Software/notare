/// Read-only Notare score viewer for Flutter.
///
/// Phase 0 paints a ready display list. Calling the shared Rust core through
/// flutter_rust_bridge (`crates/notare-ffi`) arrives with the Phase 0 spike.
library;

export 'src/display_list.dart';
export 'src/painter.dart';
export 'src/viewer.dart';
