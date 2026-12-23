import 'dart:convert';
import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:notare_viewer/notare_viewer.dart';

/// The fixture scores at the repository root.
List<File> fixtureScores() =>
    Directory('../../fixtures')
        .listSync()
        .whereType<File>()
        .where((f) => f.path.endsWith('.notare.json'))
        .toList()
      ..sort((a, b) => a.path.compareTo(b.path));

/// A golden device preset from `fixtures/goldens/devices.json`.
typedef Device = ({
  String name,
  ({double width, double height}) viewport,
  double pixelRatio,
});

/// What is laid out of a fixture: the full score, or one instrument on its
/// own. [name] is what its files are called.
typedef Target = ({File score, String? target, String name});

/// Every fixture, then the parts in `fixtures/goldens/devices.json`.
List<Target> targets() {
  final json =
      jsonDecode(File('../../fixtures/goldens/devices.json').readAsStringSync())
          as Map<String, dynamic>;
  final parts = (json['parts'] as List).cast<Map<String, dynamic>>();
  return [
    for (final score in fixtureScores()) ...[
      (score: score, target: null, name: fixtureName(score)),
      for (final p in parts.where((p) => p['fixture'] == fixtureName(score)))
        (
          score: score,
          target: p['target'] as String,
          name: '${fixtureName(score)}-${p['target']}',
        ),
    ],
  ];
}

/// The golden device presets: phone, tablet and desktop.
List<Device> devices() {
  final json =
      jsonDecode(File('../../fixtures/goldens/devices.json').readAsStringSync())
          as Map<String, dynamic>;
  return [
    for (final d in (json['devices'] as List).cast<Map<String, dynamic>>())
      (
        name: d['name'] as String,
        viewport: (
          width: ((d['viewport'] as Map)['width'] as num).toDouble(),
          height: ((d['viewport'] as Map)['height'] as num).toDouble(),
        ),
        pixelRatio: (d['pixelRatio'] as num).toDouble(),
      ),
  ];
}

/// The fixture's name without `.notare.json`.
String fixtureName(File score) =>
    score.uri.pathSegments.last.replaceAll('.notare.json', '');

/// The layout the native core produced for a target on a device.
File snapshotFor(Target target, Device device) =>
    File('../../fixtures/display-lists/${target.name}-${device.name}.json');

/// Loads the core from the library built by `cargo build -p notare-ffi`.
Future<void> initCoreForTests() {
  final name = switch (Platform.operatingSystem) {
    'macos' => 'libnotare_ffi.dylib',
    'windows' => 'notare_ffi.dll',
    _ => 'libnotare_ffi.so',
  };
  final profile = Platform.environment['NOTARE_FFI_PROFILE'] ?? 'debug';
  return NotareCore.init(
    library: ExternalLibrary.open('../../target/$profile/$name'),
  );
}

/// Registers the bundled fonts, which `flutter test` does not load on its own.
Future<void> loadBundledFonts() async {
  Future<ByteData> read(String path) async =>
      ByteData.sublistView(await File(path).readAsBytes());
  await (FontLoader(
    'packages/notare_viewer/Bravura',
  )..addFont(read('fonts/Bravura.otf'))).load();
  await (FontLoader('packages/notare_viewer/Inter')
        ..addFont(read('fonts/Inter-Regular.ttf'))
        ..addFont(read('fonts/Inter-Bold.ttf')))
      .load();
}
