import 'package:flutter/widgets.dart';

import 'notare_theme.dart';

/// Viewer themes from the product spec.
enum NotareTheme {
  /// Follows the platform's light or dark setting.
  system,

  /// Ink on white paper.
  light,

  /// Light ink on a dark page.
  dark,

  /// Brown ink on cream paper.
  sepia,
}

/// The colours of a theme, from the design tokens (`page.*` in
/// design/tokens.json). Host apps that want their own controls to match use
/// [NotareTokens], for example `ColorScheme.fromSeed(seedColor:
/// NotareTokens.brandIndigo)`.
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

  /// Ink on white paper.
  static const light = NotareColors(
    ink: NotareTokens.pageLightInk,
    paper: NotareTokens.pageLightPaper,
    cursor: NotareTokens.pageLightCursor,
  );

  /// Light ink on a dark page.
  static const dark = NotareColors(
    ink: NotareTokens.pageDarkInk,
    paper: NotareTokens.pageDarkPaper,
    cursor: NotareTokens.pageDarkCursor,
  );

  /// Brown ink on cream paper.
  static const sepia = NotareColors(
    ink: NotareTokens.pageSepiaInk,
    paper: NotareTokens.pageSepiaPaper,
    cursor: NotareTokens.pageSepiaCursor,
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
