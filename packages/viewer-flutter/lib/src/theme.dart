import 'package:flutter/widgets.dart';

/// Viewer themes from the product spec.
enum NotareTheme {
  /// Follows the platform's light or dark setting.
  system,

  /// Black on white.
  light,

  /// Light ink on a dark page.
  dark,

  /// Brown ink on cream paper.
  sepia,
}

/// The colours of a theme.
class NotareColors {
  /// Creates the colours.
  const NotareColors({
    required this.ink,
    required this.paper,
    required this.cursor,
  });

  /// Notes, lines and text.
  final Color ink;

  /// The page background.
  final Color paper;

  /// The playback cursor.
  final Color cursor;

  /// Black on white.
  static const light = NotareColors(
    ink: Color(0xFF000000),
    paper: Color(0xFFFFFFFF),
    cursor: Color(0x8C2563EB),
  );

  /// Light ink on a dark page.
  static const dark = NotareColors(
    ink: Color(0xFFE8E6E3),
    paper: Color(0xFF121212),
    cursor: Color(0x9960A5FA),
  );

  /// Brown ink on cream paper.
  static const sepia = NotareColors(
    ink: Color(0xFF3B2F1E),
    paper: Color(0xFFF4ECD8),
    cursor: Color(0x80B45309),
  );

  /// The colours for [theme]; [NotareTheme.system] uses [brightness].
  static NotareColors of(NotareTheme theme, Brightness brightness) =>
      switch (theme) {
        NotareTheme.light => light,
        NotareTheme.dark => dark,
        NotareTheme.sepia => sepia,
        NotareTheme.system => brightness == Brightness.dark ? dark : light,
      };
}
