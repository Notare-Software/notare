import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:notare_viewer/notare_viewer.dart';
import 'package:notare_viewer/src/rust/api.dart' as api;

import 'support.dart';

void main() {
  setUpAll(initCoreForTests);

  test('loads the core', () {
    expect(NotareCore.isReady, isTrue);
    expect(NotareCore.schemaVersion, 1);
  });

  for (final score in fixtureScores()) {
    final name = score.uri.pathSegments.last;
    test('lays out $name exactly like the native core', () {
      final json = api.layoutPanorama(
        scoreJson: score.readAsStringSync(),
        optionsJson: '{}',
      );
      expect(
        jsonDecode(json),
        jsonDecode(snapshotFor(score).readAsStringSync()),
      );
      expect(NotareCore.layout(score.readAsStringSync()).items, isNotEmpty);
    });
  }

  test('reports a bad score', () {
    expect(
      () => NotareCore.layout('{"format":"other","schemaVersion":1}'),
      throwsFormatException,
    );
  });

  test('views filter staves', () {
    final score = fixtureScores()
        .firstWhere((f) => f.path.endsWith('morning-song.notare.json'))
        .readAsStringSync();
    final full = NotareCore.layout(score);
    final brass = NotareCore.layout(score, target: 'v-brass');
    expect(brass.height, lessThan(full.height));
  });
}
