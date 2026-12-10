import 'package:flutter/material.dart';

enum FreetonThemeMode {
  teal('teal', 'Xanh ngọc'),
  purple('purple', 'Tím'),
  oled('oled', 'OLED'),
  system('system', 'Windows');

  const FreetonThemeMode(this.wireName, this.label);

  final String wireName;
  final String label;

  static FreetonThemeMode fromWire(String? raw) {
    return FreetonThemeMode.values.firstWhere(
      (m) => m.wireName == raw,
      orElse: () => FreetonThemeMode.teal,
    );
  }
}

@immutable
class FreetonExtraColors extends ThemeExtension<FreetonExtraColors> {
  const FreetonExtraColors({
    required this.globeOcean,
    required this.globeLandConnected,
    required this.globeLandIdle,
    required this.globeHorizon,
    required this.globeRim,
    required this.warpOrange,
    required this.originBlue,
    required this.metricGreen,
    required this.metricYellow,
    required this.metricRed,
    required this.metricMuted,
    required this.warning,
    required this.warningContainer,
    required this.onWarningContainer,
    required this.success,
    required this.successContainer,
    required this.onSuccessContainer,
  });

  final Color globeOcean;
  final Color globeLandConnected;
  final Color globeLandIdle;
  final Color globeHorizon;
  final Color globeRim;
  final Color warpOrange;
  final Color originBlue;
  final Color metricGreen;
  final Color metricYellow;
  final Color metricRed;
  final Color metricMuted;
  final Color warning;
  final Color warningContainer;
  final Color onWarningContainer;
  final Color success;
  final Color successContainer;
  final Color onSuccessContainer;

  Color pingColor(double? pingMs) {
    if (pingMs == null || !pingMs.isFinite || pingMs < 0) return metricMuted;
    if (pingMs < 80) return metricGreen;
    if (pingMs < 180) return metricYellow;
    return metricRed;
  }

  Color loadColor(double? loadPct) {
    if (loadPct == null || !loadPct.isFinite || loadPct < 0) return metricMuted;
    if (loadPct < 50) return metricGreen;
    if (loadPct < 80) return metricYellow;
    return metricRed;
  }

  @override
  FreetonExtraColors copyWith({
    Color? globeOcean,
    Color? globeLandConnected,
    Color? globeLandIdle,
    Color? globeHorizon,
    Color? globeRim,
    Color? warpOrange,
    Color? originBlue,
    Color? metricGreen,
    Color? metricYellow,
    Color? metricRed,
    Color? metricMuted,
    Color? warning,
    Color? warningContainer,
    Color? onWarningContainer,
    Color? success,
    Color? successContainer,
    Color? onSuccessContainer,
  }) {
    return FreetonExtraColors(
      globeOcean: globeOcean ?? this.globeOcean,
      globeLandConnected: globeLandConnected ?? this.globeLandConnected,
      globeLandIdle: globeLandIdle ?? this.globeLandIdle,
      globeHorizon: globeHorizon ?? this.globeHorizon,
      globeRim: globeRim ?? this.globeRim,
      warpOrange: warpOrange ?? this.warpOrange,
      originBlue: originBlue ?? this.originBlue,
      metricGreen: metricGreen ?? this.metricGreen,
      metricYellow: metricYellow ?? this.metricYellow,
      metricRed: metricRed ?? this.metricRed,
      metricMuted: metricMuted ?? this.metricMuted,
      warning: warning ?? this.warning,
      warningContainer: warningContainer ?? this.warningContainer,
      onWarningContainer: onWarningContainer ?? this.onWarningContainer,
      success: success ?? this.success,
      successContainer: successContainer ?? this.successContainer,
      onSuccessContainer: onSuccessContainer ?? this.onSuccessContainer,
    );
  }

  @override
  FreetonExtraColors lerp(ThemeExtension<FreetonExtraColors>? other, double t) {
    if (other is! FreetonExtraColors) return this;
    return FreetonExtraColors(
      globeOcean: Color.lerp(globeOcean, other.globeOcean, t)!,
      globeLandConnected: Color.lerp(globeLandConnected, other.globeLandConnected, t)!,
      globeLandIdle: Color.lerp(globeLandIdle, other.globeLandIdle, t)!,
      globeHorizon: Color.lerp(globeHorizon, other.globeHorizon, t)!,
      globeRim: Color.lerp(globeRim, other.globeRim, t)!,
      warpOrange: Color.lerp(warpOrange, other.warpOrange, t)!,
      originBlue: Color.lerp(originBlue, other.originBlue, t)!,
      metricGreen: Color.lerp(metricGreen, other.metricGreen, t)!,
      metricYellow: Color.lerp(metricYellow, other.metricYellow, t)!,
      metricRed: Color.lerp(metricRed, other.metricRed, t)!,
      metricMuted: Color.lerp(metricMuted, other.metricMuted, t)!,
      warning: Color.lerp(warning, other.warning, t)!,
      warningContainer: Color.lerp(warningContainer, other.warningContainer, t)!,
      onWarningContainer: Color.lerp(onWarningContainer, other.onWarningContainer, t)!,
      success: Color.lerp(success, other.success, t)!,
      successContainer: Color.lerp(successContainer, other.successContainer, t)!,
      onSuccessContainer: Color.lerp(onSuccessContainer, other.onSuccessContainer, t)!,
    );
  }
}

class _NoTransitionsBuilder extends PageTransitionsBuilder {
  const _NoTransitionsBuilder();

  @override
  Widget buildTransitions<T>(
    PageRoute<T> route,
    BuildContext context,
    Animation<double> animation,
    Animation<double> secondaryAnimation,
    Widget child,
  ) {
    return child;
  }
}

const _sharedWarpOrange = Color(0xFFF6821F);
const _sharedOriginBlue = Color(0xFF38BDF8);
const _sharedMetricGreen = Color(0xFF4ADE80);
const _sharedMetricYellow = Color(0xFFFBBF24);
const _sharedMetricRed = Color(0xFFF87171);
const _sharedMetricMuted = Color(0xFF94A3B8);

(ColorScheme, FreetonExtraColors) _tealPalette() {
  const scheme = ColorScheme.dark(
    surface: Color(0xFF0E1513),
    surfaceContainerLowest: Color(0xFF0A100E),
    surfaceContainerLow: Color(0xFF161D1B),
    surfaceContainer: Color(0xFF1A211F),
    surfaceContainerHigh: Color(0xFF252B2A),
    surfaceContainerHighest: Color(0xFF2F3634),
    primary: Color(0xFF80D5C6),
    onPrimary: Color(0xFF003730),
    primaryContainer: Color(0xFF005047),
    onPrimaryContainer: Color(0xFF9CF2E2),
    secondary: Color(0xFFB1CCC5),
    onSecondary: Color(0xFF1C3530),
    secondaryContainer: Color(0xFF27413C),
    onSecondaryContainer: Color(0xFFCCE8E2),
    onSurface: Color(0xFFDDE4E1),
    onSurfaceVariant: Color(0xFFB5C2BE),
    outline: Color(0xFF899390),
    outlineVariant: Color(0xFF394643),
    error: Color(0xFFF2B8B5),
    onError: Color(0xFF601410),
    errorContainer: Color(0xFF5C1E1B),
    onErrorContainer: Color(0xFFF9DEDC),
  );
  const extra = FreetonExtraColors(
    globeOcean: Color(0xFF111817),
    globeLandConnected: Color(0xFF63ACA2),
    globeLandIdle: Color(0xFF456E68),
    globeHorizon: Color(0xFF223330),
    globeRim: Color(0xFF52736E),
    warpOrange: _sharedWarpOrange,
    originBlue: _sharedOriginBlue,
    metricGreen: _sharedMetricGreen,
    metricYellow: _sharedMetricYellow,
    metricRed: _sharedMetricRed,
    metricMuted: _sharedMetricMuted,
    warning: Color(0xFFF2C97D),
    warningContainer: Color(0xFF3E2E14),
    onWarningContainer: Color(0xFFFCE2B0),
    success: Color(0xFF80D5C6),
    successContainer: Color(0xFF005047),
    onSuccessContainer: Color(0xFF9CF2E2),
  );
  return (scheme, extra);
}

(ColorScheme, FreetonExtraColors) _purplePalette() {
  const scheme = ColorScheme.dark(
    surface: Color(0xFF131218),
    surfaceContainerLowest: Color(0xFF0E0D12),
    surfaceContainerLow: Color(0xFF1B1A21),
    surfaceContainer: Color(0xFF201E26),
    surfaceContainerHigh: Color(0xFF2A2832),
    surfaceContainerHighest: Color(0xFF35333E),
    primary: Color(0xFFCFBCFF),
    onPrimary: Color(0xFF381E72),
    primaryContainer: Color(0xFF4F378B),
    onPrimaryContainer: Color(0xFFE9DDFF),
    secondary: Color(0xFFCBC2DB),
    onSecondary: Color(0xFF332D41),
    secondaryContainer: Color(0xFF3B334F),
    onSecondaryContainer: Color(0xFFE5DEFF),
    onSurface: Color(0xFFE6E1E9),
    onSurfaceVariant: Color(0xFFC5BFD0),
    outline: Color(0xFF938F99),
    outlineVariant: Color(0xFF44404E),
    error: Color(0xFFF2B8B5),
    onError: Color(0xFF601410),
    errorContainer: Color(0xFF5C1E1B),
    onErrorContainer: Color(0xFFF9DEDC),
  );
  const extra = FreetonExtraColors(
    globeOcean: Color(0xFF16141E),
    globeLandConnected: Color(0xFFA48EDF),
    globeLandIdle: Color(0xFF635787),
    globeHorizon: Color(0xFF2D283E),
    globeRim: Color(0xFF6B6288),
    warpOrange: _sharedWarpOrange,
    originBlue: _sharedOriginBlue,
    metricGreen: _sharedMetricGreen,
    metricYellow: _sharedMetricYellow,
    metricRed: _sharedMetricRed,
    metricMuted: _sharedMetricMuted,
    warning: Color(0xFFF2C97D),
    warningContainer: Color(0xFF3E2E14),
    onWarningContainer: Color(0xFFFCE2B0),
    success: Color(0xFF80D5C6),
    successContainer: Color(0xFF005047),
    onSuccessContainer: Color(0xFF9CF2E2),
  );
  return (scheme, extra);
}

(ColorScheme, FreetonExtraColors) _oledPalette() {
  const scheme = ColorScheme.dark(
    surface: Color(0xFF000000),
    surfaceContainerLowest: Color(0xFF000000),
    surfaceContainerLow: Color(0xFF0B0F0E),
    surfaceContainer: Color(0xFF111716),
    surfaceContainerHigh: Color(0xFF1A2220),
    surfaceContainerHighest: Color(0xFF242D2B),
    primary: Color(0xFF80D5C6),
    onPrimary: Color(0xFF003730),
    primaryContainer: Color(0xFF004D44),
    onPrimaryContainer: Color(0xFF9CF2E2),
    secondary: Color(0xFFB1CCC5),
    onSecondary: Color(0xFF1C3530),
    secondaryContainer: Color(0xFF1A2E2B),
    onSecondaryContainer: Color(0xFFC5E5DF),
    onSurface: Color(0xFFE6ECEA),
    onSurfaceVariant: Color(0xFFA5B4B0),
    outline: Color(0xFF7A8683),
    outlineVariant: Color(0xFF26302E),
    error: Color(0xFFF2B8B5),
    onError: Color(0xFF601410),
    errorContainer: Color(0xFF541B18),
    onErrorContainer: Color(0xFFF9DEDC),
  );
  const extra = FreetonExtraColors(
    globeOcean: Color(0xFF060A09),
    globeLandConnected: Color(0xFF68B8AC),
    globeLandIdle: Color(0xFF3E6660),
    globeHorizon: Color(0xFF1A2926),
    globeRim: Color(0xFF476762),
    warpOrange: _sharedWarpOrange,
    originBlue: _sharedOriginBlue,
    metricGreen: _sharedMetricGreen,
    metricYellow: _sharedMetricYellow,
    metricRed: _sharedMetricRed,
    metricMuted: _sharedMetricMuted,
    warning: Color(0xFFF2C97D),
    warningContainer: Color(0xFF362710),
    onWarningContainer: Color(0xFFFCE2B0),
    success: Color(0xFF80D5C6),
    successContainer: Color(0xFF004D44),
    onSuccessContainer: Color(0xFF9CF2E2),
  );
  return (scheme, extra);
}

(ColorScheme, FreetonExtraColors) _systemPalette(Color? seed) {
  if (seed == null) return _tealPalette();
  final scheme = ColorScheme.fromSeed(
    seedColor: seed,
    brightness: Brightness.dark,
  );
  final extra = FreetonExtraColors(
    globeOcean: Color.lerp(scheme.surface, Colors.black, 0.12)!,
    globeLandConnected: scheme.primary,
    globeLandIdle: Color.lerp(scheme.primary, scheme.surfaceContainerHigh, 0.55)!,
    globeHorizon: scheme.surfaceContainerHigh,
    globeRim: scheme.outlineVariant,
    warpOrange: _sharedWarpOrange,
    originBlue: _sharedOriginBlue,
    metricGreen: _sharedMetricGreen,
    metricYellow: _sharedMetricYellow,
    metricRed: _sharedMetricRed,
    metricMuted: _sharedMetricMuted,
    warning: const Color(0xFFF2C97D),
    warningContainer: const Color(0xFF3E2E14),
    onWarningContainer: const Color(0xFFFCE2B0),
    success: const Color(0xFF80D5C6),
    successContainer: const Color(0xFF005047),
    onSuccessContainer: const Color(0xFF9CF2E2),
  );
  return (scheme, extra);
}

ThemeData buildFreetonTheme(
  FreetonThemeMode mode, {
  Color? windowsAccent,
  bool animationsEnabled = true,
}) {
  final (scheme, extra) = switch (mode) {
    FreetonThemeMode.teal => _tealPalette(),
    FreetonThemeMode.purple => _purplePalette(),
    FreetonThemeMode.oled => _oledPalette(),
    FreetonThemeMode.system => _systemPalette(windowsAccent),
  };

  final pageTransitions = animationsEnabled
      ? const PageTransitionsTheme(
          builders: {
            TargetPlatform.windows: PredictiveBackPageTransitionsBuilder(),
            TargetPlatform.android: PredictiveBackPageTransitionsBuilder(),
          },
        )
      : const PageTransitionsTheme(
          builders: {
            TargetPlatform.windows: _NoTransitionsBuilder(),
            TargetPlatform.android: _NoTransitionsBuilder(),
            TargetPlatform.linux: _NoTransitionsBuilder(),
            TargetPlatform.macOS: _NoTransitionsBuilder(),
          },
        );

  return ThemeData(
    useMaterial3: true,
    brightness: Brightness.dark,
    colorScheme: scheme,
    scaffoldBackgroundColor: scheme.surface,
    splashFactory: InkRipple.splashFactory,
    splashColor: scheme.primary.withValues(alpha: 0.22),
    highlightColor: scheme.primary.withValues(alpha: 0.10),
    hoverColor: scheme.onSurface.withValues(alpha: 0.06),
    iconButtonTheme: IconButtonThemeData(
      style: ButtonStyle(
        splashFactory: InkRipple.splashFactory,
        overlayColor: WidgetStateProperty.resolveWith((states) {
          if (states.contains(WidgetState.pressed)) {
            return scheme.primary.withValues(alpha: 0.22);
          }
          if (states.contains(WidgetState.hovered) ||
              states.contains(WidgetState.focused)) {
            return scheme.onSurface.withValues(alpha: 0.08);
          }
          return null;
        }),
      ),
    ),
    pageTransitionsTheme: pageTransitions,
    extensions: [extra],
    cardTheme: CardThemeData(
      elevation: 0,
      color: scheme.surfaceContainer,
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(20)),
      margin: EdgeInsets.zero,
    ),
    inputDecorationTheme: InputDecorationTheme(
      filled: true,
      fillColor: scheme.surfaceContainerHigh,
      border: OutlineInputBorder(
        borderRadius: BorderRadius.circular(14),
        borderSide: BorderSide.none,
      ),
      focusedBorder: OutlineInputBorder(
        borderRadius: BorderRadius.circular(14),
        borderSide: BorderSide(color: scheme.primary, width: 1.5),
      ),
      contentPadding: const EdgeInsets.symmetric(horizontal: 14, vertical: 12),
    ),
  );
}
