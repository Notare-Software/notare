import 'package:flutter/foundation.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter/widgets.dart';

import 'core.dart';
import 'display_list.dart';
import 'layout.dart';
import 'painter.dart';
import 'playback.dart';
import 'theme.dart';

/// How long an explicit jump glides.
const _glide = Duration(milliseconds: 450);

/// Drives a [NotareViewer]: play, pause, jump and tempo scale.
///
/// Give the same controller to one viewer. Commands sent before the score
/// is laid out are ignored, except [setTempoScale].
class NotareViewerController extends ChangeNotifier {
  /// Creates a controller. [clock] returns milliseconds and is for tests;
  /// it defaults to a [Stopwatch].
  NotareViewerController({@visibleForTesting double Function()? clock})
    : _clock = clock;

  final double Function()? _clock;
  _NotareViewerState? _state;
  double _tempoScale = 1;

  /// The latest layout, or `null`.
  NotareLayout? get layout => _state?._layout;

  /// True while auto-scroll is running.
  bool get playing => _state?._playback?.playing ?? false;

  /// The current position, or `null` before the score is laid out.
  Position? get position => _state?._playback?.position;

  /// The share of the written tempo.
  double get tempoScale => _tempoScale;

  /// Starts auto-scroll at the cursor.
  void play() => _state?._play();

  /// Stops auto-scroll.
  void pause() {
    _state?._playback?.pause();
    notifyListeners();
  }

  /// Moves to an arrangement entry, bar or Rehearsal Mark; the view glides
  /// there. Returns `false` when the song has no such place.
  bool jumpTo(JumpTarget target) => _state?._jumpTo(target) ?? false;

  void _changed() => notifyListeners();

  /// Plays at a share of the written tempo: 0.9 is 90 %.
  void setTempoScale(double scale) {
    if (!(scale > 0) || !scale.isFinite) {
      throw RangeError.value(scale, 'scale', 'must be positive');
    }
    _tempoScale = scale;
    _state?._playback?.setTempoScale(scale);
    notifyListeners();
  }
}

/// Shows a Notare score, laid out by the shared Rust core, and scrolls it
/// along at the written tempo.
///
/// Its size picks the orientation: landscape shows Panorama (one line,
/// scrolling sideways), portrait shows Wrapped (lines that fit the width,
/// scrolling down). Call [NotareCore.init] before building a viewer from a
/// score.
class NotareViewer extends StatefulWidget {
  /// Shows a score: `score.json` text.
  const NotareViewer({
    super.key,
    required String this.score,
    this.target,
    this.instrumentPitch = true,
    this.transpose = 0,
    this.mode = LayoutMode.auto,
    this.zoom,
    this.staffSpace,
    this.multiBarRests = true,
    this.theme = NotareTheme.system,
    this.controller,
    this.onPosition,
    this.onSectionChange,
    this.onEnded,
    this.errorBuilder,
  }) : scoreBytes = null,
       displayList = null;

  /// Shows a score from the bytes of a `.notare` file (or of `score.json`).
  const NotareViewer.bytes({
    super.key,
    required List<int> this.scoreBytes,
    this.target,
    this.instrumentPitch = true,
    this.transpose = 0,
    this.mode = LayoutMode.auto,
    this.zoom,
    this.staffSpace,
    this.multiBarRests = true,
    this.theme = NotareTheme.system,
    this.controller,
    this.onPosition,
    this.onSectionChange,
    this.onEnded,
    this.errorBuilder,
  }) : score = null,
       displayList = null;

  /// Shows a ready display list, without playback.
  const NotareViewer.displayList({
    super.key,
    required DisplayList this.displayList,
    double this.staffSpace = 8,
    this.theme = NotareTheme.light,
  }) : score = null,
       scoreBytes = null,
       target = null,
       instrumentPitch = true,
       transpose = 0,
       mode = LayoutMode.panorama,
       zoom = null,
       multiBarRests = true,
       controller = null,
       onPosition = null,
       onSectionChange = null,
       onEnded = null,
       errorBuilder = null;

  /// The score to lay out, as `score.json` text.
  final String? score;

  /// The score to lay out, as `.notare` or `score.json` bytes.
  final List<int>? scoreBytes;

  /// A ready display list, used instead of a score.
  final DisplayList? displayList;

  /// A view id or an instrument id; `null` shows the full score.
  final String? target;

  /// `true` shows each instrument at the pitch its player reads; `false`
  /// shows Concert Pitch.
  final bool instrumentPitch;

  /// Half steps up (+) or down (-) for the whole piece.
  final int transpose;

  /// [LayoutMode.auto] follows the orientation.
  final LayoutMode mode;

  /// Staff size multiplier on top of the automatic size.
  final double? zoom;

  /// Logical pixels per staff space, overriding the automatic size and zoom.
  final double? staffSpace;

  /// `true` draws the empty bars of one instrument's part as multi-bar rests.
  /// The full score and views always show every bar.
  final bool multiBarRests;

  /// Colours.
  final NotareTheme theme;

  /// Play, pause, jump and tempo scale.
  final NotareViewerController? controller;

  /// Called with the position every frame while playing, and after a jump.
  final void Function(Position position)? onPosition;

  /// Called when playing moves into another arrangement entry.
  final void Function(EntryMark entry, int index)? onSectionChange;

  /// Called when playing reaches the end of the song.
  final VoidCallback? onEnded;

  /// Builds what to show when the score cannot be laid out.
  final Widget Function(BuildContext context, Object error)? errorBuilder;

  @override
  State<NotareViewer> createState() => _NotareViewerState();
}

class _NotareViewerState extends State<NotareViewer>
    with SingleTickerProviderStateMixin {
  NotareLayout? _layout;
  Playback? _playback;
  Object? _error;
  String? _layoutKey;
  ({double width, double height}) _viewport = (width: 0, height: 0);
  final _scroll = ScrollController();
  late final Ticker _ticker = createTicker((_) => _frame());
  final _cursor = ValueNotifier<Position?>(null);
  int _lastLine = -1;
  bool _gliding = false;

  @override
  void initState() {
    super.initState();
    widget.controller?._state = this;
  }

  @override
  void didUpdateWidget(NotareViewer oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.controller != widget.controller) {
      if (oldWidget.controller?._state == this) {
        oldWidget.controller!._state = null;
      }
      widget.controller?._state = this;
    }
    // A changed input re-lays out on the next build.
    if (oldWidget.score != widget.score ||
        oldWidget.scoreBytes != widget.scoreBytes ||
        oldWidget.target != widget.target ||
        oldWidget.instrumentPitch != widget.instrumentPitch ||
        oldWidget.transpose != widget.transpose ||
        oldWidget.mode != widget.mode ||
        oldWidget.zoom != widget.zoom ||
        oldWidget.staffSpace != widget.staffSpace ||
        oldWidget.multiBarRests != widget.multiBarRests) {
      _layoutKey = null;
    }
    _wire();
  }

  @override
  void dispose() {
    if (widget.controller?._state == this) widget.controller!._state = null;
    _ticker.dispose();
    _scroll.dispose();
    _cursor.dispose();
    super.dispose();
  }

  bool get _hasScore => widget.score != null || widget.scoreBytes != null;

  /// Lays out again when an input, the width or the orientation changed.
  void _relayoutIfNeeded(({double width, double height}) viewport) {
    if (!_hasScore) return;
    final key =
        '${viewport.width.round()}:${viewport.width >= viewport.height ? 'l' : 'p'}';
    if (key == _layoutKey) return;
    _layoutKey = key;
    _viewport = viewport;
    try {
      final w = widget;
      final layout = w.scoreBytes != null
          ? NotareCore.layoutBytes(
              w.scoreBytes!,
              target: w.target,
              instrumentPitch: w.instrumentPitch,
              transpose: w.transpose,
              mode: w.mode,
              viewport: viewport,
              zoom: w.zoom,
              staffSpace: w.staffSpace,
              multiBarRests: w.multiBarRests,
            )
          : NotareCore.layout(
              w.score!,
              target: w.target,
              instrumentPitch: w.instrumentPitch,
              transpose: w.transpose,
              mode: w.mode,
              viewport: viewport,
              zoom: w.zoom,
              staffSpace: w.staffSpace,
              multiBarRests: w.multiBarRests,
            );
      _layout = layout;
      _error = null;
      final playback = _playback;
      if (playback != null) {
        // Keep the time, so the current bar stays in view after a rotation.
        playback.timeline = layout.timeline;
      } else {
        _playback = Playback(layout.timeline, now: widget.controller?._clock)
          ..setTempoScale(widget.controller?._tempoScale ?? 1);
      }
      _wire();
      _lastLine = -1;
      _cursor.value = _playback!.position;
      SchedulerBinding.instance.addPostFrameCallback((_) {
        if (mounted) _follow(jump: true, animate: false);
      });
    } on Object catch (error) {
      _layout = null;
      _playback?.pause();
      _playback = null;
      _error = error;
    }
  }

  void _wire() {
    final playback = _playback;
    if (playback == null) return;
    playback
      ..onPosition = (p) {
        _cursor.value = p;
        widget.onPosition?.call(p);
      }
      ..onSectionChange = widget.onSectionChange
      ..onEnded = () {
        widget.onEnded?.call();
        widget.controller?._changed();
      };
  }

  void _play() {
    final playback = _playback;
    if (playback == null) return;
    playback.play();
    if (!_ticker.isActive) _ticker.start();
    widget.controller?._changed();
  }

  bool _jumpTo(JumpTarget target) {
    final playback = _playback;
    if (playback == null || !playback.jumpTo(target)) return false;
    _follow(jump: true, animate: true);
    return true;
  }

  void _frame() {
    final playback = _playback;
    if (playback == null || !playback.playing) {
      _ticker.stop();
      return;
    }
    playback.update();
    _follow(jump: false, animate: false);
  }

  /// Scrolls so the beat sits one third in (Panorama) or the current line in
  /// the top third (Wrapped). Jumps and Wrapped line changes glide.
  void _follow({required bool jump, required bool animate}) {
    final layout = _layout;
    final position = _playback?.position;
    if (layout == null || position == null || !_scroll.hasClients) return;
    final playing = _playback!.playing;
    if (!playing && !jump) return;
    final s = layout.staffSpace;
    final metrics = _scroll.position;
    final target = autoScrollOffset(
      layout.mode,
      layout.timeline,
      position,
      s,
      _viewport,
    ).clamp(0.0, metrics.maxScrollExtent);
    final lineChanged =
        layout.mode == LayoutMode.wrapped &&
        _lastLine >= 0 &&
        position.line != _lastLine;
    _lastLine = position.line;
    if (animate || lineChanged) {
      _gliding = true;
      _scroll
          .animateTo(target, duration: _glide, curve: Curves.easeOutCubic)
          .whenComplete(() => _gliding = false);
    } else if (!_gliding) {
      _scroll.jumpTo(target);
    }
  }

  @override
  Widget build(BuildContext context) {
    final colors = NotareColors.of(
      widget.theme,
      MediaQuery.maybePlatformBrightnessOf(context) ?? Brightness.light,
    );
    return ColoredBox(
      color: colors.paper,
      child: LayoutBuilder(
        builder: (context, constraints) {
          final screen =
              MediaQuery.maybeSizeOf(context) ?? const Size(800, 600);
          final viewport = (
            width: constraints.hasBoundedWidth
                ? constraints.maxWidth
                : screen.width,
            height: constraints.hasBoundedHeight
                ? constraints.maxHeight
                : screen.height,
          );
          _relayoutIfNeeded(viewport);
          final error = _error;
          if (error != null) {
            return widget.errorBuilder?.call(context, error) ??
                const SizedBox();
          }
          final list = widget.displayList ?? _layout?.displayList;
          if (list == null) return const SizedBox();
          final s = widget.displayList != null
              ? widget.staffSpace ?? 8
              : _layout!.staffSpace;
          final painter = DisplayListPainter(
            displayList: list,
            staffSpace: s,
            color: colors.ink,
          );
          final wrapped = _layout?.mode == LayoutMode.wrapped;
          final timeline = _layout?.timeline;
          return SingleChildScrollView(
            controller: _scroll,
            scrollDirection: wrapped ? Axis.vertical : Axis.horizontal,
            child: SizedBox.fromSize(
              size: painter.preferredSize,
              child: CustomPaint(
                painter: painter,
                foregroundPainter: timeline == null
                    ? null
                    : _CursorPainter(
                        cursor: _cursor,
                        playback: _playback,
                        timeline: timeline,
                        staffSpace: s,
                        color: colors.cursor,
                      ),
              ),
            ),
          );
        },
      ),
    );
  }
}

/// Draws the playback cursor: a thin bar over the current line.
class _CursorPainter extends CustomPainter {
  _CursorPainter({
    required this.cursor,
    required this.playback,
    required this.timeline,
    required this.staffSpace,
    required this.color,
  }) : super(repaint: cursor);

  final ValueListenable<Position?> cursor;
  final Playback? playback;
  final Timeline timeline;
  final double staffSpace;
  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    final p = cursor.value;
    if (p == null || p.line >= timeline.lines.length) return;
    if (!(playback?.playing ?? false) && p.ms <= 0) return;
    final line = timeline.lines[p.line];
    canvas.drawRect(
      Rect.fromLTRB(
        p.x * staffSpace - 1,
        line.top * staffSpace,
        p.x * staffSpace + 1,
        line.bottom * staffSpace,
      ),
      Paint()..color = color,
    );
  }

  @override
  bool shouldRepaint(_CursorPainter old) =>
      old.timeline != timeline ||
      old.staffSpace != staffSpace ||
      old.color != color;
}
