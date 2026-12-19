import 'layout.dart';

/// Where the song is: a moment and where it is drawn.
class Position {
  /// Creates a position.
  const Position({
    required this.ms,
    required this.x,
    required this.line,
    required this.entry,
    required this.bar,
    required this.beat,
  });

  /// Milliseconds from the start of the song at the written tempo.
  final double ms;

  /// x in staff spaces.
  final double x;

  /// Index into [Timeline.lines].
  final int line;

  /// Index into [Timeline.entries].
  final int entry;

  /// Global bar number.
  final int bar;

  /// Beat in the bar, from 1 (whole beats).
  final int beat;

  @override
  String toString() =>
      'Position(ms: $ms, x: $x, line: $line, entry: $entry, bar: $bar, '
      'beat: $beat)';
}

/// Where [Playback.jumpTo] goes.
sealed class JumpTarget {
  const JumpTarget();

  /// An arrangement entry id, or a section id (its first entry).
  const factory JumpTarget.section(String id) = SectionTarget;

  /// A global bar number.
  const factory JumpTarget.bar(int number) = BarTarget;

  /// A Rehearsal Mark's text.
  const factory JumpTarget.rehearsalMark(String text) = RehearsalMarkTarget;

  /// Milliseconds from the start at the written tempo.
  const factory JumpTarget.ms(double ms) = TimeTarget;
}

/// See [JumpTarget.section].
class SectionTarget extends JumpTarget {
  /// Creates the target.
  const SectionTarget(this.id);

  /// The arrangement entry or section id.
  final String id;
}

/// See [JumpTarget.bar].
class BarTarget extends JumpTarget {
  /// Creates the target.
  const BarTarget(this.number);

  /// The global bar number.
  final int number;
}

/// See [JumpTarget.rehearsalMark].
class RehearsalMarkTarget extends JumpTarget {
  /// Creates the target.
  const RehearsalMarkTarget(this.text);

  /// The Rehearsal Mark's text.
  final String text;
}

/// See [JumpTarget.ms].
class TimeTarget extends JumpTarget {
  /// Creates the target.
  const TimeTarget(this.ms);

  /// Milliseconds from the start.
  final double ms;
}

/// The position at [ms]: x moves evenly between the timeline's points.
Position? positionAt(Timeline timeline, double ms) {
  final points = timeline.points;
  if (points.isEmpty) return null;
  final t = ms.clamp(0, timeline.totalMs).toDouble();
  var lo = 0;
  var hi = points.length - 1;
  while (lo < hi) {
    final mid = (lo + hi + 1) >> 1;
    if (points[mid].ms <= t) {
      lo = mid;
    } else {
      hi = mid - 1;
    }
  }
  final a = points[lo];
  final b = lo + 1 < points.length ? points[lo + 1] : null;
  var x = a.x;
  var beat = a.beat;
  if (b != null && b.line == a.line && b.ms > a.ms) {
    final f = (t - a.ms) / (b.ms - a.ms);
    x = a.x + (b.x - a.x) * f;
    if (b.bar == a.bar) beat = a.beat + (b.beat - a.beat) * f;
  }
  return Position(
    ms: t,
    x: x,
    line: a.line,
    entry: a.entry,
    bar: a.bar,
    beat: (beat + 1e-9).floor(),
  );
}

/// Milliseconds where a jump target starts, or `null` when the song has no
/// such place.
double? jumpTargetMs(Timeline timeline, JumpTarget target) {
  switch (target) {
    case TimeTarget(:final ms):
      return ms.clamp(0, timeline.totalMs).toDouble();
    case SectionTarget(:final id):
      for (final e in timeline.entries) {
        if (e.id == id) return e.ms;
      }
      for (final e in timeline.entries) {
        if (e.sectionId == id) return e.ms;
      }
      return null;
    case BarTarget(:final number):
      return timeline.bars[number];
    case RehearsalMarkTarget(:final text):
      return timeline.rehearsalMarks[text];
  }
}

/// Where auto-scroll puts the view for a position, in logical pixels: the
/// horizontal offset for Panorama (the beat one third in) or the vertical
/// offset for Wrapped (the current line in the top third). Never below 0.
double autoScrollOffset(
  LayoutMode mode,
  Timeline timeline,
  Position position,
  double staffSpace,
  ({double width, double height}) viewport,
) {
  if (mode == LayoutMode.panorama) {
    final v = position.x * staffSpace - viewport.width / 3;
    return v < 0 ? 0 : v;
  }
  if (position.line >= timeline.lines.length) return 0;
  final v =
      timeline.lines[position.line].top * staffSpace - viewport.height / 6;
  return v < 0 ? 0 : v;
}

/// The playback clock behind auto-scroll: play, pause, jump and tempo scale
/// over a layout's timeline. It does not schedule frames; call [update] once
/// per frame. In v1 it makes no sound.
class Playback {
  /// Creates a clock over [timeline]. [now] returns milliseconds; it
  /// defaults to a [Stopwatch].
  Playback(Timeline timeline, {double Function()? now})
    : _timeline = timeline,
      _now = now ?? _stopwatch();

  static double Function() _stopwatch() {
    final watch = Stopwatch()..start();
    return () => watch.elapsedMicroseconds / 1000;
  }

  Timeline _timeline;
  final double Function() _now;
  bool _playing = false;
  double _ms = 0;
  double _startedAt = 0;
  double _startMs = 0;
  double _tempoScale = 1;
  int _entry = -1;

  /// Called with the position every frame while playing, and after a jump.
  void Function(Position position)? onPosition;

  /// Called when playing moves into another arrangement entry.
  void Function(EntryMark entry, int index)? onSectionChange;

  /// Called when playing reaches the end of the song.
  void Function()? onEnded;

  /// The timeline being played.
  Timeline get timeline => _timeline;

  /// Swaps in a new timeline (after a re-layout), keeping the time.
  set timeline(Timeline timeline) {
    _sync();
    _timeline = timeline;
    if (_ms > timeline.totalMs) _ms = timeline.totalMs;
    _restart();
  }

  /// True while the clock runs.
  bool get playing => _playing;

  /// The current time in milliseconds at the written tempo.
  double get ms {
    _sync();
    return _ms;
  }

  /// The share of the written tempo.
  double get tempoScale => _tempoScale;

  /// The current position, or `null` for an empty song.
  Position? get position => positionAt(_timeline, ms);

  /// Starts from the current position; from the start when at the end.
  void play() {
    if (_playing) return;
    if (_ms >= _timeline.totalMs) _ms = 0;
    _playing = true;
    _restart();
    update();
  }

  /// Stops the clock.
  void pause() {
    _sync();
    _playing = false;
  }

  /// Moves to [target]. Returns `false` when the song has no such place.
  bool jumpTo(JumpTarget target) {
    final ms = jumpTargetMs(_timeline, target);
    if (ms == null) return false;
    _ms = ms;
    _restart();
    update();
    return true;
  }

  /// Plays at a share of the written tempo: 0.9 is 90 %.
  void setTempoScale(double scale) {
    if (!(scale > 0) || !scale.isFinite) {
      throw RangeError.value(scale, 'scale', 'must be positive');
    }
    _sync();
    _tempoScale = scale;
    _restart();
  }

  /// Advances the clock and calls the listeners. Call once per frame.
  Position? update() {
    _sync();
    final position = positionAt(_timeline, _ms);
    if (position == null) return null;
    if (position.entry != _entry) {
      _entry = position.entry;
      if (position.entry < _timeline.entries.length) {
        onSectionChange?.call(
          _timeline.entries[position.entry],
          position.entry,
        );
      }
    }
    onPosition?.call(position);
    if (_playing && _ms >= _timeline.totalMs) {
      _playing = false;
      onEnded?.call();
    }
    return position;
  }

  void _sync() {
    if (!_playing) return;
    final ms = _startMs + (_now() - _startedAt) * _tempoScale;
    _ms = ms > _timeline.totalMs ? _timeline.totalMs : ms;
  }

  void _restart() {
    _startMs = _ms;
    _startedAt = _now();
  }
}
