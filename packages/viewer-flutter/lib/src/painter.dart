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
    this.musicFontPackage = 'notare_viewer',
    this.textFontFamily = 'Inter',
    this.textFontPackage = 'notare_viewer',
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

  /// Font family for section names, Chord Symbols and lyrics.
  final String textFontFamily;

  /// Package that bundles [textFontFamily], if any.
  final String? textFontPackage;

  /// Every renderer sets text glyph by glyph without kerning, so they all match.
  static const _noKerning = [FontFeature.disable('kern')];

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
    final fill = Paint()
      ..color = color
      ..style = PaintingStyle.fill;
    for (final item in displayList.items) {
      switch (item) {
        case LineItem():
          stroke.strokeWidth = item.thickness * s;
          canvas.drawLine(
            Offset(item.x1 * s, item.y1 * s),
            Offset(item.x2 * s, item.y2 * s),
            stroke,
          );
        case PathItem():
          final path = Path();
          for (final op in item.ops) {
            switch (op) {
              case MoveTo():
                path.moveTo(op.x * s, op.y * s);
              case LineTo():
                path.lineTo(op.x * s, op.y * s);
              case CubicTo():
                path.cubicTo(
                  op.x1 * s,
                  op.y1 * s,
                  op.x2 * s,
                  op.y2 * s,
                  op.x * s,
                  op.y * s,
                );
              case ClosePath():
                path.close();
            }
          }
          if (item.fill) {
            canvas.drawPath(path, fill);
          } else {
            stroke.strokeWidth = item.thickness * s;
            canvas.drawPath(path, stroke);
          }
        case GlyphItem():
          _paintText(
            canvas,
            String.fromCharCode(item.codepoint),
            TextStyle(
              color: color,
              fontSize: 4 * s * item.scale,
              fontFamily: musicFontFamily,
              package: musicFontPackage,
              fontFeatures: _noKerning,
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
              fontFamily: textFontFamily,
              package: textFontPackage,
              fontFeatures: _noKerning,
              height: 1,
              fontWeight: item.style.isBold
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
