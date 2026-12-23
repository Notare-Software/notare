import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:notare_viewer/notare_viewer.dart';

import 'support.dart';

/// Renders every fixture for every device preset through the core and the
/// painter, at staffSpace * pixelRatio pixels per staff space, into
/// `build/goldens/flutter/<fixture>-<device>.png`. `pnpm goldens:compare` compares
/// the images with the reference images in fixtures/goldens/.
void main() {
  setUpAll(() async {
    await initCoreForTests();
    await loadBundledFonts();
  });

  testWidgets('renders every fixture', (tester) async {
    final out = Directory('build/goldens/flutter')..createSync(recursive: true);
    for (final target in targets()) {
      for (final device in devices()) {
        final layout = NotareCore.layout(
          target.score.readAsStringSync(),
          target: target.target,
          viewport: device.viewport,
        );
        final painter = DisplayListPainter(
          displayList: layout.displayList,
          staffSpace: layout.staffSpace * device.pixelRatio,
        );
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

        File(
          '${out.path}/${target.name}-${device.name}.png',
        ).writeAsBytesSync(bytes!);
      }
    }
  });
}
