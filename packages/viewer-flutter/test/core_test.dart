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

  for (final target in targets()) {
    for (final device in devices()) {
      final name = '${target.name} on ${device.name}';
      test('lays out $name exactly like the native core', () {
        final json = api.layout(
          scoreJson: target.score.readAsStringSync(),
          optionsJson: jsonEncode({
            'target': ?target.target,
            'viewport': {
              'width': device.viewport.width,
              'height': device.viewport.height,
            },
          }),
        );
        expect(
          jsonDecode(json),
          jsonDecode(snapshotFor(target, device).readAsStringSync()),
        );
        final layout = NotareCore.layout(
          target.score.readAsStringSync(),
          target: target.target,
          viewport: device.viewport,
        );
        expect(layout.displayList.items, isNotEmpty);
        expect(layout.timeline.points, isNotEmpty);
      });
    }
  }

  test('portrait wraps and landscape stays on one line', () {
    final score = fixtureScores()
        .firstWhere((f) => f.path.endsWith('harbor-lights.notare.json'))
        .readAsStringSync();
    final phone = NotareCore.layout(score, viewport: (width: 390, height: 844));
    final wide = NotareCore.layout(score, viewport: (width: 1280, height: 800));
    expect(phone.mode, LayoutMode.wrapped);
    expect(phone.timeline.lines.length, greaterThan(1));
    expect(wide.mode, LayoutMode.panorama);
    expect(wide.timeline.lines.length, 1);
  });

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
    final full = NotareCore.layoutPanorama(score);
    final brass = NotareCore.layoutPanorama(score, target: 'v-brass');
    expect(brass.height, lessThan(full.height));
  });
}
