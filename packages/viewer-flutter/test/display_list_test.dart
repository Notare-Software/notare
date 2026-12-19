import 'dart:convert';
import 'dart:io';
import 'dart:ui';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:notare_viewer/notare_viewer.dart';

/// Layouts the Rust core produced for the fixture scores.
List<File> snapshots() {
  final dir = Directory('../../fixtures/display-lists');
  return dir
      .listSync()
      .whereType<File>()
      .where((f) => f.path.endsWith('.json'))
      .toList();
}

void main() {
  test('parses every display list snapshot from the core', () {
    final files = snapshots();
    expect(files, isNotEmpty);
    for (final file in files) {
      final list = NotareLayout.fromJson(
        jsonDecode(file.readAsStringSync()) as Map<String, dynamic>,
      ).displayList;
      expect(list.items, isNotEmpty, reason: file.path);
      expect(list.items.whereType<GlyphItem>(), isNotEmpty, reason: file.path);
    }
  });

  test('refuses an unknown version', () {
    expect(
      () => DisplayList.fromJson({
        'version': 99,
        'width': 1,
        'height': 1,
        'items': [],
      }),
      throwsFormatException,
    );
  });

  test('paints every snapshot', () {
    for (final file in snapshots()) {
      final list = NotareLayout.fromJson(
        jsonDecode(file.readAsStringSync()) as Map<String, dynamic>,
      ).displayList;
      final painter = DisplayListPainter(displayList: list, staffSpace: 8);
      final recorder = PictureRecorder();
      painter.paint(Canvas(recorder), painter.preferredSize);
      recorder.endRecording().dispose();
    }
  });

  testWidgets('NotareViewer sizes itself to the display list', (tester) async {
    final file = snapshots().first;
    final list = NotareLayout.fromJson(
      jsonDecode(file.readAsStringSync()) as Map<String, dynamic>,
    ).displayList;
    await tester.pumpWidget(
      Directionality(
        textDirection: TextDirection.ltr,
        child: NotareViewer.displayList(displayList: list, staffSpace: 10),
      ),
    );
    final box = tester.widget<SizedBox>(
      find.ancestor(
        of: find.byType(CustomPaint).last,
        matching: find.byType(SizedBox),
      ),
    );
    expect(
      Size(box.width!, box.height!),
      Size(list.width * 10, list.height * 10),
    );
  });
}
