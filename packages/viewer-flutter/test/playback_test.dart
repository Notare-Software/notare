import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:notare_viewer/notare_viewer.dart';

NotareLayout load(String name) => NotareLayout.fromJson(
  jsonDecode(File('../../fixtures/display-lists/$name.json').readAsStringSync())
      as Map<String, dynamic>,
);

void main() {
  final desktop = load('harbor-lights-desktop');
  final timeline = desktop.timeline;

  test('positionAt clamps and moves evenly between points', () {
    expect(positionAt(timeline, -5)!.ms, 0);
    expect(positionAt(timeline, -5)!.beat, 1);
    final end = positionAt(timeline, timeline.totalMs + 1000)!;
    expect(end.ms, timeline.totalMs);
    expect(end.x, timeline.points.last.x);
    final a = timeline.points[1];
    final b = timeline.points[2];
    expect(
      positionAt(timeline, (a.ms + b.ms) / 2)!.x,
      closeTo((a.x + b.x) / 2, 1e-6),
    );
    var last = double.negativeInfinity;
    for (var ms = 0.0; ms <= timeline.totalMs; ms += 50) {
      final x = positionAt(timeline, ms)!.x;
      expect(x, greaterThanOrEqualTo(last - 1e-6));
      last = x;
    }
  });

  test('Wrapped positions visit every line', () {
    final wrapped = load('harbor-lights-phone');
    expect(wrapped.mode, LayoutMode.wrapped);
    final lines = <int>{};
    for (var ms = 0.0; ms <= wrapped.timeline.totalMs; ms += 100) {
      lines.add(positionAt(wrapped.timeline, ms)!.line);
    }
    expect(lines.length, wrapped.timeline.lines.length);
  });

  test('jump targets', () {
    expect(
      jumpTargetMs(timeline, const JumpTarget.section('a-verse2')),
      timeline.entries[3].ms,
    );
    expect(
      jumpTargetMs(timeline, const JumpTarget.section('sec-verse')),
      timeline.entries[1].ms,
    );
    expect(jumpTargetMs(timeline, const JumpTarget.bar(3)), timeline.bars[3]);
    expect(
      jumpTargetMs(timeline, const JumpTarget.rehearsalMark('B')),
      timeline.entries[2].ms,
    );
    expect(jumpTargetMs(timeline, const JumpTarget.section('nope')), isNull);
    expect(jumpTargetMs(timeline, const JumpTarget.ms(-1)), 0);
  });

  test('Playback plays, pauses, scales the tempo and emits events', () {
    var now = 0.0;
    final p = Playback(timeline, now: () => now);
    final sections = <String>[];
    var ended = 0;
    p
      ..onSectionChange = ((e, _) => sections.add(e.id))
      ..onEnded = (() => ended++);
    p.play();
    now += 1000;
    expect(p.ms, 1000);
    p.pause();
    now += 1000;
    expect(p.ms, 1000);
    p.setTempoScale(0.5);
    p.play();
    now += 1000;
    expect(p.ms, 1500);
    expect(() => p.setTempoScale(0), throwsRangeError);
    p.setTempoScale(1);
    while (p.playing) {
      now += 250;
      p.update();
    }
    expect(sections, timeline.entries.map((e) => e.id).toList());
    expect(ended, 1);
    p.play();
    expect(p.ms, 0);
  });

  test('Playback keeps its time across a new timeline', () {
    final p = Playback(timeline, now: () => 0);
    expect(p.jumpTo(const JumpTarget.rehearsalMark('B')), isTrue);
    expect(p.position!.entry, 2);
    expect(p.jumpTo(const JumpTarget.bar(9999)), isFalse);
    final ms = p.ms;
    p.timeline = load('harbor-lights-phone').timeline;
    expect(p.ms, ms);
    expect(p.position!.bar, positionAt(timeline, ms)!.bar);
  });

  test('auto-scroll offsets', () {
    final pos = positionAt(timeline, timeline.totalMs / 2)!;
    expect(
      autoScrollOffset(LayoutMode.panorama, timeline, pos, 10, (
        width: 900,
        height: 600,
      )),
      closeTo(pos.x * 10 - 300, 1e-6),
    );
    final phone = load('harbor-lights-phone');
    final last = positionAt(phone.timeline, phone.timeline.totalMs)!;
    expect(
      autoScrollOffset(LayoutMode.wrapped, phone.timeline, last, 6, (
        width: 390,
        height: 600,
      )),
      closeTo(phone.timeline.lines[last.line].top * 6 - 100, 1e-6),
    );
  });
}
