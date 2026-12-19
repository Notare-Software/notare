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

/// The display list the native core produced for a fixture.
File snapshotFor(File score) => File(
  '../../fixtures/display-lists/'
  '${score.uri.pathSegments.last.replaceAll('.notare.json', '.json')}',
);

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
