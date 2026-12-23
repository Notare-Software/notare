import 'dart:convert';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart'
    show ExternalLibrary;

import 'display_list.dart';
import 'layout.dart';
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

  /// Lays a score (`score.json` text) out.
  ///
  /// [target] is a view id or an instrument id; `null` shows the full score.
  /// [instrumentPitch] `false` shows Concert Pitch. [transpose] moves the
  /// whole piece by half steps. [viewport] is the viewer's size in logical
  /// pixels: it picks Panorama (landscape) or Wrapped (portrait), the staff
  /// size and the line width, unless [mode] or [staffSpace] say otherwise.
  /// [multiBarRests] draws the empty bars of one instrument's part as
  /// multi-bar rests; the full score and views always show every bar.
  /// Throws a [FormatException] when the score cannot be read.
  static NotareLayout layout(
    String scoreJson, {
    String? target,
    bool instrumentPitch = true,
    int transpose = 0,
    LayoutMode mode = LayoutMode.auto,
    ({double width, double height})? viewport,
    double? zoom,
    double? staffSpace,
    bool multiBarRests = true,
  }) => _layout(
    (options) => api.layout(scoreJson: scoreJson, optionsJson: options),
    _options(
      target,
      instrumentPitch,
      transpose,
      mode,
      viewport,
      zoom,
      staffSpace,
      multiBarRests,
    ),
  );

  /// Lays out the bytes of a `.notare` package (or of `score.json`), like
  /// [layout].
  static NotareLayout layoutBytes(
    List<int> bytes, {
    String? target,
    bool instrumentPitch = true,
    int transpose = 0,
    LayoutMode mode = LayoutMode.auto,
    ({double width, double height})? viewport,
    double? zoom,
    double? staffSpace,
    bool multiBarRests = true,
  }) => _layout(
    (options) => api.layoutBytes(bytes: bytes, optionsJson: options),
    _options(
      target,
      instrumentPitch,
      transpose,
      mode,
      viewport,
      zoom,
      staffSpace,
      multiBarRests,
    ),
  );

  /// The title block, key (after [transpose] half steps), views and
  /// instruments of a score, given as `.notare` or `score.json` bytes.
  /// Throws a [FormatException] when the score cannot be read.
  static ScoreInfo scoreInfo(List<int> bytes, {int transpose = 0}) {
    final String json;
    try {
      json = api.scoreInfo(bytes: bytes, transpose: transpose);
    } on Object catch (error) {
      throw FormatException('Could not read the score: $error');
    }
    return ScoreInfo.fromJson(jsonDecode(json) as Map<String, dynamic>);
  }

  static String _options(
    String? target,
    bool instrumentPitch,
    int transpose,
    LayoutMode mode,
    ({double width, double height})? viewport,
    double? zoom,
    double? staffSpace,
    bool multiBarRests,
  ) => jsonEncode({
    'target': ?target,
    'instrumentPitch': instrumentPitch,
    'transpose': transpose,
    'layout': mode.name,
    if (viewport != null)
      'viewport': {'width': viewport.width, 'height': viewport.height},
    'zoom': ?zoom,
    'staffSpace': ?staffSpace,
    'multiBarRests': multiBarRests,
  });

  static NotareLayout _layout(
    String Function(String options) run,
    String options,
  ) {
    final String json;
    try {
      json = run(options);
    } on Object catch (error) {
      throw FormatException('Could not lay out the score: $error');
    }
    return NotareLayout.fromJson(jsonDecode(json) as Map<String, dynamic>);
  }

  /// Lays a score out as one Panorama line and returns its display list.
  static DisplayList layoutPanorama(
    String scoreJson, {
    String? target,
    bool instrumentPitch = true,
  }) => layout(
    scoreJson,
    target: target,
    instrumentPitch: instrumentPitch,
    mode: LayoutMode.panorama,
  ).displayList;
}

/// What a viewer shows around the music.
class ScoreInfo {
  /// Creates the info.
  const ScoreInfo({
    required this.meta,
    required this.key,
    required this.views,
    required this.instruments,
  });

  /// Reads the core's JSON.
  factory ScoreInfo.fromJson(Map<String, dynamic> json) {
    List<({String id, String name})> named(String key) => [
      for (final v in (json[key] as List).cast<Map<String, dynamic>>())
        (id: v['id'] as String, name: v['name'] as String),
    ];
    return ScoreInfo(
      meta: json['meta'] as Map<String, dynamic>,
      key: json['key'] as String,
      views: named('views'),
      instruments: named('instruments'),
    );
  }

  /// Title, composer, bars, length and so on, as in `meta.json`.
  final Map<String, dynamic> meta;

  /// The concert key after transposing, as a major key's tonic such as `Bb`.
  final String key;

  /// The views a reader can pick.
  final List<({String id, String name})> views;

  /// The instruments.
  final List<({String id, String name})> instruments;
}
