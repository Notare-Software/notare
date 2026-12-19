import 'package:flutter/rendering.dart';

import 'display_list.dart';

/// Paints a [DisplayList] with (0, 0) at the top left.
class DisplayListPainter extends CustomPainter {
  /// Creates a painter.
  DisplayListPainter({
    required this.displayList,
    required this.staffSpace,
    this.color = const Color(0xFF000000),
    this.musicFontFamily = 'Bravura',
    this.musicFontPackage,
  });

  /// What to paint.
  final DisplayList displayList;

  /// Logical pixels per staff space.
  final double staffSpace;

  /// Ink colour.
  final Color color;

  /// Font family of the SMuFL music font.
  final String musicFontFamily;

  /// Package that bundles [musicFontFamily], if any.
  final String? musicFontPackage;

  /// The size this painter needs.
  Size get preferredSize =>
      Size(displayList.width * staffSpace, displayList.height * staffSpace);

  @override
  void paint(Canvas canvas, Size size) {
    final s = staffSpace;
    final stroke = Paint()
      ..color = color
      ..style = PaintingStyle.stroke
      ..strokeCap = StrokeCap.butt;
    for (final item in displayList.items) {
      switch (item) {
        case LineItem():
          stroke.strokeWidth = item.thickness * s;
          canvas.drawLine(
            Offset(item.x1 * s, item.y1 * s),
            Offset(item.x2 * s, item.y2 * s),
            stroke,
          );
        case GlyphItem():
          _paintText(
            canvas,
            String.fromCharCode(item.codepoint),
            TextStyle(
              color: color,
              fontSize: 4 * s,
              fontFamily: musicFontFamily,
              package: musicFontPackage,
              height: 1,
            ),
            Offset(item.x * s, item.y * s),
            TextItemAlign.start,
          );
        case TextItem():
          _paintText(
            canvas,
            item.text,
            TextStyle(
              color: color,
              fontSize: item.size * s,
              fontWeight: item.style == TextItemStyle.sectionName
                  ? FontWeight.bold
                  : FontWeight.normal,
            ),
            Offset(item.x * s, item.y * s),
            item.align,
          );
      }
    }
  }

  /// Paints [text] with its alphabetic baseline at [origin].
  void _paintText(
    Canvas canvas,
    String text,
    TextStyle style,
    Offset origin,
    TextItemAlign align,
  ) {
    final painter = TextPainter(
      text: TextSpan(text: text, style: style),
      textDirection: TextDirection.ltr,
    )..layout();
    final baseline = painter.computeDistanceToActualBaseline(
      TextBaseline.alphabetic,
    );
    final dx = switch (align) {
      TextItemAlign.start => 0.0,
      TextItemAlign.center => painter.width / 2,
      TextItemAlign.end => painter.width,
    };
    painter.paint(canvas, origin - Offset(dx, baseline));
    painter.dispose();
  }

  @override
  bool shouldRepaint(DisplayListPainter oldDelegate) =>
      oldDelegate.displayList != displayList ||
      oldDelegate.staffSpace != staffSpace ||
      oldDelegate.color != color ||
      oldDelegate.musicFontFamily != musicFontFamily;
}
