/// A laid-out score from the shared core: the display list plus the timeline
/// that auto-scroll and jumps use. Keep in step with
/// `crates/notare-layout/src/lib.rs`.
library;

import 'display_list.dart';

/// Panorama (one endless line) or Wrapped (lines that fit the width).
enum LayoutMode {
  /// Panorama in landscape, Wrapped in portrait.
  auto,

  /// One endless line of music, scrolled sideways.
  panorama,

  /// Lines that fit the viewport width, scrolled down.
  wrapped,
}

/// A laid-out score.
class NotareLayout {
  /// Creates a layout.
  const NotareLayout({
    required this.staffSpace,
    required this.mode,
    required this.displayList,
    required this.timeline,
  });

  /// Parses the JSON the core produces.
  factory NotareLayout.fromJson(Map<String, dynamic> json) => NotareLayout(
    staffSpace: (json['staffSpace'] as num).toDouble(),
    mode: LayoutMode.values.byName(json['mode'] as String),
    displayList: DisplayList.fromJson(
      json['displayList'] as Map<String, dynamic>,
    ),
    timeline: Timeline.fromJson(json['timeline'] as Map<String, dynamic>),
  );

  /// Logical pixels per staff space.
  final double staffSpace;

  /// The mode used.
  final LayoutMode mode;

  /// What to paint.
  final DisplayList displayList;

  /// Where each moment of the song is drawn.
  final Timeline timeline;
}

/// A moment of the song and where it is drawn.
class TimePoint {
  /// Creates a point.
  const TimePoint({
    required this.ms,
    required this.x,
    required this.line,
    required this.entry,
    required this.bar,
    required this.beat,
  });

  /// Milliseconds from the start at the written tempo.
  final double ms;

  /// x in staff spaces.
  final double x;

  /// Index into [Timeline.lines].
  final int line;

  /// Index into [Timeline.entries].
  final int entry;

  /// Global bar number.
  final int bar;

  /// Beat in the bar, from 1.
  final double beat;
}

/// The vertical extent of one line, in staff spaces.
class LineBox {
  /// Creates a line box.
  const LineBox(this.top, this.bottom, this.left, this.right);

  /// Edges.
  final double top, bottom, left, right;
}

/// An arrangement entry on the time axis.
class EntryMark {
  /// Creates an entry mark.
  const EntryMark({
    required this.id,
    required this.sectionId,
    required this.name,
    required this.ms,
    required this.endMs,
    required this.bar,
  });

  /// Entry id, section id and section name.
  final String id, sectionId, name;

  /// Start and end in milliseconds.
  final double ms, endMs;

  /// First bar number.
  final int bar;
}

/// Maps playback time to positions in the display list.
class Timeline {
  /// Creates a timeline.
  const Timeline({
    required this.totalMs,
    required this.points,
    required this.lines,
    required this.entries,
    required this.bars,
    required this.rehearsalMarks,
  });

  /// Parses the JSON the core produces.
  factory Timeline.fromJson(Map<String, dynamic> json) {
    double d(Map<String, dynamic> m, String k) => (m[k] as num).toDouble();
    List<Map<String, dynamic>> list(String k) =>
        (json[k] as List<dynamic>).cast<Map<String, dynamic>>();
    return Timeline(
      totalMs: d(json, 'totalMs'),
      points: [
        for (final p in list('points'))
          TimePoint(
            ms: d(p, 'ms'),
            x: d(p, 'x'),
            line: p['line'] as int,
            entry: p['entry'] as int,
            bar: p['bar'] as int,
            beat: d(p, 'beat'),
          ),
      ],
      lines: [
        for (final l in list('lines'))
          LineBox(d(l, 'top'), d(l, 'bottom'), d(l, 'left'), d(l, 'right')),
      ],
      entries: [
        for (final e in list('entries'))
          EntryMark(
            id: e['id'] as String,
            sectionId: e['sectionId'] as String,
            name: e['name'] as String,
            ms: d(e, 'ms'),
            endMs: d(e, 'endMs'),
            bar: e['bar'] as int,
          ),
      ],
      bars: {for (final b in list('bars')) b['number'] as int: d(b, 'ms')},
      rehearsalMarks: {
        for (final m in list('rehearsalMarks')) m['text'] as String: d(m, 'ms'),
      },
    );
  }

  /// Length of the song at the written tempo.
  final double totalMs;

  /// One point at every rhythmic position, in time order.
  final List<TimePoint> points;

  /// The lines, top to bottom.
  final List<LineBox> lines;

  /// Arrangement entries in performance order.
  final List<EntryMark> entries;

  /// Start time of each bar, by global bar number.
  final Map<int, double> bars;

  /// Time of each Rehearsal Mark, by its text.
  final Map<String, double> rehearsalMarks;
}
