/// Read-only Notare score viewer for Flutter.
///
/// Scores are laid out by the shared Notare Rust core (`crates/notare-ffi`,
/// through flutter_rust_bridge) and painted with a [CustomPainter].
library;

export 'src/core.dart';
export 'src/display_list.dart';
export 'src/layout.dart';
export 'src/painter.dart';
export 'src/playback.dart';
export 'src/notare_theme.dart';
export 'src/theme.dart';
export 'src/viewer.dart';
