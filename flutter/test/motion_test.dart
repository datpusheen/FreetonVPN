import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:freeton_flutter/ui/motion.dart';

Widget _wrap(Widget child) => MaterialApp(home: Scaffold(body: Center(child: SizedBox(width: 200, child: child))));

double? _barValue(WidgetTester tester) =>
    tester.widget<LinearProgressIndicator>(find.byKey(const Key('bar'))).value;

void main() {
  group('AnimatedProgressBar', () {
    Widget bar(double? v, {bool enabled = true}) =>
        _wrap(AnimatedProgressBar(barKey: const Key('bar'), value: v, enabled: enabled));

    testWidgets('glides between values', (tester) async {
      await tester.pumpWidget(bar(0.2));
      await tester.pumpAndSettle();
      expect(_barValue(tester), closeTo(0.2, 1e-9));

      await tester.pumpWidget(bar(0.6));
      await tester.pump(const Duration(milliseconds: 50));
      final mid = _barValue(tester)!;
      expect(mid, greaterThan(0.2));
      expect(mid, lessThan(0.6));

      await tester.pump(const Duration(milliseconds: 400));
      expect(_barValue(tester), closeTo(0.6, 1e-9));
    });

    testWidgets('snaps back when value decreases', (tester) async {
      await tester.pumpWidget(bar(0.8));
      await tester.pumpAndSettle();
      await tester.pumpWidget(bar(0.0));
      await tester.pump();
      expect(_barValue(tester), closeTo(0.0, 1e-9));
    });

    testWidgets('disabled jumps immediately', (tester) async {
      await tester.pumpWidget(bar(0.2, enabled: false));
      await tester.pumpWidget(bar(0.6, enabled: false));
      await tester.pump();
      expect(_barValue(tester), closeTo(0.6, 1e-9));
    });

    testWidgets('null value is indeterminate', (tester) async {
      await tester.pumpWidget(bar(null));
      await tester.pump();
      expect(_barValue(tester), isNull);
    });
  });

  group('MotionReveal', () {
    Widget reveal(bool visible, {bool enabled = true}) => _wrap(
          MotionReveal(
            enabled: enabled,
            visible: visible,
            child: const Text('payload'),
          ),
        );

    testWidgets('disabled has no AnimatedSize and toggles instantly', (tester) async {
      await tester.pumpWidget(reveal(false, enabled: false));
      expect(find.byType(AnimatedSize), findsNothing);
      expect(find.text('payload'), findsNothing);
      await tester.pumpWidget(reveal(true, enabled: false));
      expect(find.text('payload'), findsOneWidget);
      expect(find.byType(AnimatedSize), findsNothing);
    });

    testWidgets('enabled reveals and hides child', (tester) async {
      await tester.pumpWidget(reveal(false));
      expect(find.text('payload'), findsNothing);
      await tester.pumpWidget(reveal(true));
      await tester.pumpAndSettle();
      expect(find.text('payload'), findsOneWidget);
      await tester.pumpWidget(reveal(false));
      await tester.pumpAndSettle();
      expect(find.text('payload'), findsNothing);
    });
  });

  group('MotionEnter', () {
    testWidgets('fades in once when enabled', (tester) async {
      await tester.pumpWidget(_wrap(const MotionEnter(enabled: true, child: Text('hello', key: Key('enter_child')))));
      final fade = find.ancestor(of: find.byKey(const Key('enter_child')), matching: find.byType(FadeTransition));
      expect(fade, findsWidgets);
      expect(tester.widget<FadeTransition>(fade.first).opacity.value, lessThan(0.1));
      await tester.pump(const Duration(milliseconds: 400));
      expect(tester.widget<FadeTransition>(fade.first).opacity.value, 1.0);
    });

    testWidgets('disabled renders child without FadeTransition', (tester) async {
      await tester.pumpWidget(_wrap(const MotionEnter(enabled: false, child: Text('hello', key: Key('enter_child')))));
      final enter = find.byType(MotionEnter);
      expect(find.descendant(of: enter, matching: find.byType(FadeTransition)), findsNothing);
      expect(find.text('hello'), findsOneWidget);
    });
  });

  group('MotionSwitcher', () {
    testWidgets('crossfades when key changes and is static when disabled', (tester) async {
      Widget sw(String s, {bool enabled = true}) =>
          _wrap(MotionSwitcher(enabled: enabled, child: Text(s, key: ValueKey(s))));
      await tester.pumpWidget(sw('a'));
      await tester.pumpWidget(sw('b'));
      await tester.pump(const Duration(milliseconds: 50));
      expect(find.text('a'), findsOneWidget);
      expect(find.text('b'), findsOneWidget);
      await tester.pumpAndSettle();
      expect(find.text('a'), findsNothing);

      await tester.pumpWidget(sw('c', enabled: false));
      await tester.pumpWidget(sw('d', enabled: false));
      expect(find.text('c'), findsNothing);
      expect(find.text('d'), findsOneWidget);
    });
  });
}
