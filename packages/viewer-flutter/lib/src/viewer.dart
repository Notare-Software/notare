import 'package:flutter/widgets.dart';

import 'display_list.dart';
import 'painter.dart';

/// Shows a [DisplayList] in a scrollable view.
///
/// Phase 0 takes a ready display list. The renderer inputs from the product
/// spec (target, transpose, instrumentPitch, layout, zoom, theme) and the
/// playback controller arrive in Phase 1.
class NotareViewer extends StatelessWidget {
  /// Creates a viewer.
  const NotareViewer({
    super.key,
    required this.displayList,
    this.staffSpace = 8,
    this.color = const Color(0xFF000000),
  });

  /// What to show.
  final DisplayList displayList;

  /// Logical pixels per staff space.
  final double staffSpace;

  /// Ink colour.
  final Color color;

  @override
  Widget build(BuildContext context) {
    final painter = DisplayListPainter(
      displayList: displayList,
      staffSpace: staffSpace,
      color: color,
    );
    return SingleChildScrollView(
      scrollDirection: Axis.horizontal,
      child: CustomPaint(size: painter.preferredSize, painter: painter),
    );
  }
}
