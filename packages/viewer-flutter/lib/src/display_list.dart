/// The display list produced by the shared Rust core (`notare-layout`).
///
/// Coordinates are in staff spaces, x to the right and y down. Glyphs are SMuFL
/// code points; one font em is 4 staff spaces (times the glyph's scale) and a
/// glyph's origin is on its baseline. Keep these types in step with
/// `crates/notare-layout/src/display.rs`.
library;

/// The display list format version this package reads.
const int displayListVersion = 2;

/// Everything a renderer needs to paint one layout.
class DisplayList {
  /// Creates a display list.
  const DisplayList({
    required this.version,
    required this.width,
    required this.height,
    required this.items,
  });

  /// Parses the JSON the core produces.
  factory DisplayList.fromJson(Map<String, dynamic> json) {
    final version = json['version'] as int;
    if (version != displayListVersion) {
      throw FormatException(
        'Unsupported display list version $version; expected $displayListVersion',
      );
    }
    return DisplayList(
      version: version,
      width: (json['width'] as num).toDouble(),
      height: (json['height'] as num).toDouble(),
      items: [
        for (final item in json['items'] as List<dynamic>)
          DisplayItem.fromJson(item as Map<String, dynamic>),
      ],
    );
  }

  /// Format version.
  final int version;

  /// Total width in staff spaces.
  final double width;

  /// Total height in staff spaces.
  final double height;

  /// Items in paint order.
  final List<DisplayItem> items;
}

/// One thing to paint.
sealed class DisplayItem {
  const DisplayItem();

  /// Parses one item by its `kind`.
  factory DisplayItem.fromJson(Map<String, dynamic> json) {
    double d(String key) => (json[key] as num).toDouble();
    return switch (json['kind']) {
      'glyph' => GlyphItem(
        codepoint: json['codepoint'] as int,
        x: d('x'),
        y: d('y'),
        scale: (json['scale'] as num?)?.toDouble() ?? 1,
      ),
      'path' => PathItem(
        ops: [
          for (final op in json['ops'] as List<dynamic>)
            PathOp.fromJson(op as Map<String, dynamic>),
        ],
        fill: json['fill'] as bool,
        thickness: (json['thickness'] as num?)?.toDouble() ?? 0,
      ),
      'line' => LineItem(
        x1: d('x1'),
        y1: d('y1'),
        x2: d('x2'),
        y2: d('y2'),
        thickness: d('thickness'),
      ),
      'text' => TextItem(
        text: json['text'] as String,
        x: d('x'),
        y: d('y'),
        size: d('size'),
        align: TextItemAlign.values.byName(json['align'] as String),
        style: TextItemStyle.values.byName(json['style'] as String),
      ),
      final kind => throw FormatException('Unknown display item kind $kind'),
    };
  }
}

/// A music font glyph.
class GlyphItem extends DisplayItem {
  /// Creates a glyph item.
  const GlyphItem({
    required this.codepoint,
    required this.x,
    required this.y,
    this.scale = 1,
  });

  /// SMuFL code point.
  final int codepoint;

  /// Baseline origin x.
  final double x;

  /// Baseline origin y.
  final double y;

  /// Size relative to the normal music font size.
  final double scale;
}

/// One segment of a [PathItem].
sealed class PathOp {
  const PathOp();

  /// Parses one segment by its `op`.
  factory PathOp.fromJson(Map<String, dynamic> json) {
    double d(String key) => (json[key] as num).toDouble();
    return switch (json['op']) {
      'moveTo' => MoveTo(d('x'), d('y')),
      'lineTo' => LineTo(d('x'), d('y')),
      'cubicTo' => CubicTo(d('x1'), d('y1'), d('x2'), d('y2'), d('x'), d('y')),
      'close' => const ClosePath(),
      final op => throw FormatException('Unknown path op $op'),
    };
  }
}

/// Starts a subpath.
class MoveTo extends PathOp {
  /// Creates a move.
  const MoveTo(this.x, this.y);

  /// Point.
  final double x, y;
}

/// A straight segment.
class LineTo extends PathOp {
  /// Creates a line segment.
  const LineTo(this.x, this.y);

  /// End point.
  final double x, y;
}

/// A cubic Bézier segment.
class CubicTo extends PathOp {
  /// Creates a curve segment.
  const CubicTo(this.x1, this.y1, this.x2, this.y2, this.x, this.y);

  /// Control points and end point.
  final double x1, y1, x2, y2, x, y;
}

/// Closes the subpath.
class ClosePath extends PathOp {
  /// Creates a close.
  const ClosePath();
}

/// Beams, slurs and ties: filled, or stroked at [thickness].
class PathItem extends DisplayItem {
  /// Creates a path item.
  const PathItem({required this.ops, required this.fill, this.thickness = 0});

  /// The segments.
  final List<PathOp> ops;

  /// Fill (true) or stroke (false).
  final bool fill;

  /// Stroke width when not filled.
  final double thickness;
}

/// A straight line.
class LineItem extends DisplayItem {
  /// Creates a line item.
  const LineItem({
    required this.x1,
    required this.y1,
    required this.x2,
    required this.y2,
    required this.thickness,
  });

  /// Start x.
  final double x1;

  /// Start y.
  final double y1;

  /// End x.
  final double x2;

  /// End y.
  final double y2;

  /// Stroke width.
  final double thickness;
}

/// Horizontal alignment of a [TextItem].
enum TextItemAlign {
  /// Left edge at x.
  start,

  /// Centred on x.
  center,

  /// Right edge at x.
  end,
}

/// The role of a [TextItem], which decides its typeface.
enum TextItemStyle {
  /// A section name above the top staff.
  sectionName,

  /// A Chord Symbol.
  chordSymbol,

  /// A lyric syllable.
  lyric,

  /// An instrument name.
  instrumentName,

  /// Tempo text and metronome marks (bold).
  tempo,

  /// A Rehearsal Mark (bold).
  rehearsalMark,

  /// Expression text that is not a dynamic.
  expression,

  /// Technique text.
  technique,

  /// Plain staff or system text.
  plain,

  /// A bar number.
  barNumber;

  /// Whether the style is set in bold.
  bool get isBold =>
      this == sectionName || this == tempo || this == rehearsalMark;
}

/// Plain text in the UI font.
class TextItem extends DisplayItem {
  /// Creates a text item.
  const TextItem({
    required this.text,
    required this.x,
    required this.y,
    required this.size,
    required this.align,
    required this.style,
  });

  /// The text.
  final String text;

  /// Anchor x.
  final double x;

  /// Baseline y.
  final double y;

  /// Font size in staff spaces.
  final double size;

  /// Alignment around [x].
  final TextItemAlign align;

  /// Typeface role.
  final TextItemStyle style;
}
