import 'package:country_flags/country_flags.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:freeton_flutter/theme/freeton_theme.dart';
import 'package:freeton_flutter/ui/country_flag_badge.dart';

Widget _wrap(Widget child) {
  return MaterialApp(
    theme: buildFreetonTheme(FreetonThemeMode.teal),
    home: Scaffold(body: Center(child: child)),
  );
}

void main() {
  testWidgets('valid Proton country code renders CountryFlag without WARP badge', (tester) async {
    await tester.pumpWidget(
      _wrap(const CountryFlagBadge(countryCode: 'JP', isWarp: false)),
    );
    await tester.pump();

    expect(find.byType(CountryFlag), findsOneWidget);
    expect(find.byKey(const Key('warp_corner_badge')), findsNothing);
    expect(find.text('JP'), findsNothing);
  });

  testWidgets('WARP node with valid PoP country renders CountryFlag and orange WARP badge', (tester) async {
    await tester.pumpWidget(
      _wrap(const CountryFlagBadge(countryCode: 'HK', isWarp: true)),
    );
    await tester.pump();

    expect(find.byType(CountryFlag), findsOneWidget);
    expect(find.byKey(const Key('warp_corner_badge')), findsOneWidget);
  });

  testWidgets('UK alias normalizes to GB flag without fallback text', (tester) async {
    await tester.pumpWidget(
      _wrap(const CountryFlagBadge(countryCode: 'uk', isWarp: false)),
    );
    await tester.pump();

    expect(find.byType(CountryFlag), findsOneWidget);
    expect(find.text('UK'), findsNothing);
    expect(find.text('GB'), findsNothing);
  });

  testWidgets('null or unknown country codes render fallback text cleanly', (tester) async {
    await tester.pumpWidget(
      _wrap(
        const Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            CountryFlagBadge(countryCode: null, isWarp: false),
            CountryFlagBadge(countryCode: 'ZZ', isWarp: false),
            CountryFlagBadge(countryCode: null, isWarp: true),
          ],
        ),
      ),
    );
    await tester.pump();

    expect(find.byType(CountryFlag), findsNothing);
    expect(find.text('--'), findsOneWidget);
    expect(find.text('ZZ'), findsOneWidget);
    expect(find.text('CF'), findsOneWidget);
  });
}
