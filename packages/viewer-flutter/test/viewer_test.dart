import 'dart:io';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:notare_viewer/notare_viewer.dart';

import 'support.dart';

void main() {
  setUpAll(initCoreForTests);

  final score = File(
    '../../fixtures/harbor-lights.notare.json',
  ).readAsStringSync();

  Future<void> show(WidgetTester tester, Size size, Widget viewer) async {
    await tester.binding.setSurfaceSize(size);
    tester.view.physicalSize = size;
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      Directionality(textDirection: TextDirection.ltr, child: viewer),
    );
    await tester.pump();
  }

  ScrollController scrollOf(WidgetTester tester) => tester
      .widget<SingleChildScrollView>(find.byType(SingleChildScrollView))
      .controller!;

  testWidgets('portrait wraps and scrolls down; landscape is Panorama', (
    tester,
  ) async {
    final controller = NotareViewerController();
    await show(
      tester,
      const Size(390, 844),
      NotareViewer(score: score, controller: controller),
    );
    expect(controller.layout!.mode, LayoutMode.wrapped);
    expect(
      tester
          .widget<SingleChildScrollView>(find.byType(SingleChildScrollView))
          .scrollDirection,
      Axis.vertical,
    );
    controller.jumpTo(const JumpTarget.rehearsalMark('B'));
    final bar = controller.position!.bar;

    await show(
      tester,
      const Size(844, 390),
      NotareViewer(score: score, controller: controller),
    );
    expect(controller.layout!.mode, LayoutMode.panorama);
    expect(
      tester
          .widget<SingleChildScrollView>(find.byType(SingleChildScrollView))
          .scrollDirection,
      Axis.horizontal,
    );
    // Rotating keeps the place in the song.
    expect(controller.position!.bar, bar);
  });

  testWidgets('play follows the tempo, pause stops, jump glides', (
    tester,
  ) async {
    var now = 0.0;
    final controller = NotareViewerController(clock: () => now);
    final sections = <String>[];
    var ended = 0;
    await show(
      tester,
      const Size(844, 390),
      NotareViewer(
        score: score,
        controller: controller,
        onSectionChange: (e, _) => sections.add(e.id),
        onEnded: () => ended++,
      ),
    );
    controller.play();
    for (var i = 0; i < 40; i++) {
      now += 100;
      await tester.pump(const Duration(milliseconds: 100));
    }
    expect(controller.playing, isTrue);
    expect(controller.position!.ms, closeTo(4000, 1));
    final scroll = scrollOf(tester);
    final s = controller.layout!.staffSpace;
    expect(controller.position!.x * s - scroll.offset, closeTo(844 / 3, 1));

    controller.pause();
    now += 1000;
    await tester.pump(const Duration(milliseconds: 100));
    expect(controller.position!.ms, closeTo(4000, 1));

    expect(controller.jumpTo(const JumpTarget.section('a-verse2')), isTrue);
    await tester.pumpAndSettle();
    expect(controller.position!.x * s - scroll.offset, closeTo(844 / 3, 1));
    expect(controller.jumpTo(const JumpTarget.bar(9999)), isFalse);

    controller.setTempoScale(4);
    controller.play();
    while (controller.playing) {
      now += 250;
      await tester.pump(const Duration(milliseconds: 16));
    }
    expect(ended, 1);
    expect(sections, ['a-intro', 'a-verse1', 'a-verse2']);
  });

  testWidgets('views, transpose, zoom and theme', (tester) async {
    final controller = NotareViewerController();
    Future<NotareLayout> layout({
      String? target,
      int transpose = 0,
      double? zoom,
      NotareTheme theme = NotareTheme.system,
    }) async {
      await show(
        tester,
        const Size(844, 390),
        NotareViewer(
          score: score,
          controller: controller,
          target: target,
          transpose: transpose,
          zoom: zoom,
          theme: theme,
        ),
      );
      return controller.layout!;
    }

    final full = await layout();
    final horns = await layout(target: 'v-horns');
    expect(horns.displayList.height, lessThan(full.displayList.height));
    final down = await layout(transpose: -2);
    expect(
      down.displayList.items.whereType<GlyphItem>().any(
        (g) => g.codepoint == 0xE260,
      ),
      isTrue,
    );
    final zoomed = await layout(zoom: 1.5);
    expect(zoomed.staffSpace, closeTo(full.staffSpace * 1.5, 1e-6));
    await layout(theme: NotareTheme.dark);
    expect(
      tester.widget<ColoredBox>(find.byType(ColoredBox).first).color,
      NotareColors.dark.paper,
    );
  });

  testWidgets('reads .notare bytes and reports info', (tester) async {
    final bytes = File(
      '../../fixtures/harbor-lights.notare.json',
    ).readAsBytesSync();
    final controller = NotareViewerController();
    await show(
      tester,
      const Size(844, 390),
      NotareViewer.bytes(scoreBytes: bytes, controller: controller),
    );
    expect(controller.layout, isNotNull);
    final info = NotareCore.scoreInfo(bytes, transpose: -2);
    expect(info.key, 'F');
    expect(info.views.map((v) => v.id), ['v-rhythm', 'v-horns']);
  });

  testWidgets('shows the error builder for a bad score', (tester) async {
    await show(
      tester,
      const Size(844, 390),
      NotareViewer(
        score: '{"format":"x"}',
        errorBuilder: (context, error) => const Text('bad'),
      ),
    );
    expect(find.text('bad'), findsOneWidget);
  });
}
