import 'package:flutter/widgets.dart';

import 'core.dart';
import 'display_list.dart';
import 'painter.dart';

/// Shows a Notare score, laid out by the shared Rust core, in a scrollable view.
///
/// Call [NotareCore.init] before building a viewer from a score. The remaining
/// renderer inputs from the product spec (transpose, layout, zoom, theme) and
/// the playback controller arrive in Phase 1.
class NotareViewer extends StatefulWidget {
  /// Shows a score (`score.json` text).
  const NotareViewer({
    super.key,
    required String this.score,
    this.target,
    this.instrumentPitch = true,
    this.staffSpace = 8,
    this.color = const Color(0xFF000000),
    this.errorBuilder,
  }) : displayList = null;

  /// Shows a ready display list.
  const NotareViewer.displayList({
    super.key,
    required DisplayList this.displayList,
    this.staffSpace = 8,
    this.color = const Color(0xFF000000),
  }) : score = null,
       target = null,
       instrumentPitch = true,
       errorBuilder = null;

  /// The score to lay out, as `score.json` text.
  final String? score;

  /// A ready display list, used instead of [score].
  final DisplayList? displayList;

  /// A view id or an instrument id; `null` shows the full score.
  final String? target;

  /// `true` shows each instrument at the pitch its player reads; `false` shows
  /// Concert Pitch.
  final bool instrumentPitch;

  /// Logical pixels per staff space.
  final double staffSpace;

  /// Ink colour.
  final Color color;

  /// Builds what to show when the score cannot be laid out.
  final Widget Function(BuildContext context, Object error)? errorBuilder;

  @override
  State<NotareViewer> createState() => _NotareViewerState();
}

class _NotareViewerState extends State<NotareViewer> {
  DisplayList? _laidOut;
  Object? _error;

  @override
  void initState() {
    super.initState();
    _layout();
  }

  @override
  void didUpdateWidget(NotareViewer oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.score != widget.score ||
        oldWidget.target != widget.target ||
        oldWidget.instrumentPitch != widget.instrumentPitch) {
      _layout();
    }
  }

  void _layout() {
    final score = widget.score;
    _laidOut = null;
    _error = null;
    if (score == null) return;
    try {
      _laidOut = NotareCore.layoutPanorama(
        score,
        target: widget.target,
        instrumentPitch: widget.instrumentPitch,
      );
    } on Object catch (error) {
      _error = error;
    }
  }

  @override
  Widget build(BuildContext context) {
    final error = _error;
    if (error != null) {
      return widget.errorBuilder?.call(context, error) ?? const SizedBox();
    }
    final list = widget.displayList ?? _laidOut;
    if (list == null) return const SizedBox();
    final painter = DisplayListPainter(
      displayList: list,
      staffSpace: widget.staffSpace,
      color: widget.color,
    );
    return SingleChildScrollView(
      scrollDirection: Axis.horizontal,
      child: CustomPaint(size: painter.preferredSize, painter: painter),
    );
  }
}
