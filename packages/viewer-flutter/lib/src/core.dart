import 'dart:convert';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart'
    show ExternalLibrary;

import 'display_list.dart';
import 'rust/api.dart' as api;
import 'rust/frb_generated.dart';

/// The shared Notare Rust core, reached through flutter_rust_bridge.
abstract final class NotareCore {
  static Future<void>? _ready;

  /// Loads the core. Call once before laying out scores, for example in
  /// `main()` before `runApp`. Tests pass the library built by
  /// `cargo build -p notare-ffi` as [library].
  static Future<void> init({ExternalLibrary? library}) =>
      _ready ??= RustLib.init(externalLibrary: library);

  /// Whether [init] has finished.
  static bool get isReady => RustLib.instance.initialized;

  /// The core's version.
  static String get version => api.version();

  /// The newest score schema version the core reads.
  static int get schemaVersion => api.schemaVersion();

  /// Lays a score (`score.json` text) out as one Panorama line.
  ///
  /// [target] is a view id or an instrument id; `null` shows the full score.
  /// [instrumentPitch] `false` shows Concert Pitch. Throws a [FormatException]
  /// when the score cannot be read.
  static DisplayList layout(
    String scoreJson, {
    String? target,
    bool instrumentPitch = true,
  }) {
    final options = jsonEncode({
      'target': ?target,
      'instrumentPitch': instrumentPitch,
    });
    final String json;
    try {
      json = api.layoutPanorama(scoreJson: scoreJson, optionsJson: options);
    } on Object catch (error) {
      throw FormatException('Could not lay out the score: $error');
    }
    return DisplayList.fromJson(jsonDecode(json) as Map<String, dynamic>);
  }
}
