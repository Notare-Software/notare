import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:notare_viewer/notare_viewer.dart';

import 'support.dart';

/// Renders every fixture through the core and the painter, at 10 pixels per
/// staff space, into build/goldens/flutter/. `pnpm goldens:compare` compares
/// the images with the reference images in fixtures/goldens/.
void main() {
  setUpAll(() async {
    await initCoreForTests();
    await loadBundledFonts();
  });

  testWidgets('renders every fixture', (tester) async {
    final out = Directory('build/goldens/flutter')..createSync(recursive: true);
    for (final score in fixtureScores()) {
      final list = NotareCore.layout(score.readAsStringSync());
      final painter = DisplayListPainter(displayList: list, staffSpace: 10);
      final size = painter.preferredSize;
      final width = size.width.round();
      final height = size.height.round();

      final recorder = ui.PictureRecorder();
      final canvas = Canvas(recorder)
        ..drawRect(
          Rect.fromLTWH(0, 0, width.toDouble(), height.toDouble()),
          Paint()..color = const Color(0xFFFFFFFF),
        );
      painter.paint(canvas, size);
      final picture = recorder.endRecording();

      final bytes = await tester.runAsync(() async {
        final image = await picture.toImage(width, height);
        final data = await image.toByteData(format: ui.ImageByteFormat.png);
        image.dispose();
        return data!.buffer.asUint8List();
      });
      picture.dispose();

      final name = score.uri.pathSegments.last.replaceAll('.notare.json', '');
      File('${out.path}/$name.png').writeAsBytesSync(bytes!);
    }
  });
}
