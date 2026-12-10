import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:freeton_flutter/theme/freeton_theme.dart';

void main() {
  test('teal, purple, and oled presets match exact spec surface & primary tokens', () {
    final teal = buildFreetonTheme(FreetonThemeMode.teal);
    expect(teal.useMaterial3, isTrue);
    expect(teal.splashFactory, equals(InkRipple.splashFactory));
    expect(teal.splashColor.a, greaterThan(0.15));
    expect(teal.highlightColor.a, greaterThan(0));
    expect(teal.colorScheme.surface, const Color(0xFF0E1513));
    expect(teal.colorScheme.primary, const Color(0xFF80D5C6));
    expect(teal.colorScheme.primaryContainer, const Color(0xFF005047));

    final purple = buildFreetonTheme(FreetonThemeMode.purple);
    expect(purple.colorScheme.surface, const Color(0xFF131218));
    expect(purple.colorScheme.primary, const Color(0xFFCFBCFF));
    expect(purple.colorScheme.primaryContainer, const Color(0xFF4F378B));

    final oled = buildFreetonTheme(FreetonThemeMode.oled);
    expect(oled.colorScheme.surface, const Color(0xFF000000));
    expect(oled.colorScheme.primaryContainer, const Color(0xFF004D44));
  });

  test('system theme uses windowsAccent seed or falls back to teal when null', () {
    final fallback = buildFreetonTheme(FreetonThemeMode.system, windowsAccent: null);
    final teal = buildFreetonTheme(FreetonThemeMode.teal);
    expect(fallback.colorScheme.primary, teal.colorScheme.primary);

    final seeded = buildFreetonTheme(
      FreetonThemeMode.system,
      windowsAccent: const Color(0xFFE91E63),
    );
    expect(seeded.colorScheme.primary, isNot(teal.colorScheme.primary));
    expect(seeded.colorScheme.brightness, Brightness.dark);
  });

  test('animationsEnabled false clamps page transitions to zero duration', () {
    final noAnim = buildFreetonTheme(FreetonThemeMode.teal, animationsEnabled: false);
    final builder = noAnim.pageTransitionsTheme.builders[TargetPlatform.windows]!;
    expect(builder.runtimeType.toString(), contains('NoTransitions'));
  });
}
