import 'package:flutter/gestures.dart';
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

    testWidgets('handles enabled toggling mid-flight and null transitions', (tester) async {
      await tester.pumpWidget(bar(0.2));
      await tester.pumpAndSettle();
      await tester.pumpWidget(bar(0.8));
      await tester.pump(const Duration(milliseconds: 50));
      expect(_barValue(tester)!, lessThan(0.8));

      // Disabling mid-animation snaps immediately to target.
      await tester.pumpWidget(bar(0.8, enabled: false));
      expect(_barValue(tester), closeTo(0.8, 1e-9));

      // Indeterminate <-> determinate transitions cleanly without stale animation.
      await tester.pumpWidget(bar(null, enabled: true));
      await tester.pump();
      expect(_barValue(tester), isNull);
      await tester.pumpWidget(bar(0.3, enabled: true));
      await tester.pump();
      expect(_barValue(tester), closeTo(0.3, 1e-9));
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

    testWidgets('collapses under loose width without overflow and keeps height > 0 during fade-out', (tester) async {
      Widget buildLoose(bool visible) => MaterialApp(
            home: Scaffold(
              body: Column(
                children: [
                  MotionReveal(
                    enabled: true,
                    visible: visible,
                    child: Material(
                      child: Row(
                        children: [
                          const Icon(Icons.error_outline, size: 18),
                          const SizedBox(width: 8),
                          const Expanded(child: Text('Error banner message')),
                          IconButton(onPressed: () {}, icon: const Icon(Icons.close)),
                        ],
                      ),
                    ),
                  ),
                ],
              ),
            ),
          );

      await tester.pumpWidget(buildLoose(true));
      await tester.pumpAndSettle();
      final fullHeight = tester.getSize(find.byType(MotionReveal)).height;
      expect(fullHeight, greaterThan(20));

      await tester.pumpWidget(buildLoose(false));
      await tester.pump(const Duration(milliseconds: 60));
      expect(tester.takeException(), isNull);
      final midHeight = tester.getSize(find.byType(MotionReveal)).height;
      expect(midHeight, greaterThan(0));
      expect(midHeight, lessThan(fullHeight));
      expect(find.text('Error banner message'), findsOneWidget);

      await tester.pumpAndSettle();
      expect(tester.takeException(), isNull);
      expect(find.text('Error banner message'), findsNothing);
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

  group('SmoothScrollController', () {
    testWidgets('glides smoothly on mouse wheel when enabled', (tester) async {
      final ctrl = SmoothScrollController(smoothEnabled: () => true);
      addTearDown(ctrl.dispose);

      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: SizedBox(
              width: 240,
              height: 200,
              child: ListView.builder(
                controller: ctrl,
                itemCount: 40,
                itemExtent: 50,
                itemBuilder: (_, i) => Text('Item $i'),
              ),
            ),
          ),
        ),
      );

      final ptr = TestPointer(1, PointerDeviceKind.mouse);
      await tester.sendEventToBinding(ptr.hover(tester.getCenter(find.byType(ListView))));
      await tester.sendEventToBinding(ptr.scroll(const Offset(0, 120)));
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 50));
      expect(ctrl.offset, greaterThan(0));
      expect(ctrl.offset, lessThan(120));

      await tester.pumpAndSettle();
      expect(ctrl.offset, closeTo(120.0, 0.5));
    });

    testWidgets('stacks consecutive wheel scrolls and reverses immediately when direction flips', (tester) async {
      final ctrl = SmoothScrollController(smoothEnabled: () => true);
      addTearDown(ctrl.dispose);

      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: SizedBox(
              width: 240,
              height: 200,
              child: ListView.builder(
                controller: ctrl,
                itemCount: 40,
                itemExtent: 50,
                itemBuilder: (_, i) => Text('Item $i'),
              ),
            ),
          ),
        ),
      );

      final ptr = TestPointer(1, PointerDeviceKind.mouse);
      final center = tester.getCenter(find.byType(ListView));
      await tester.sendEventToBinding(ptr.hover(center));

      await tester.sendEventToBinding(ptr.scroll(const Offset(0, 100)));
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 40));
      await tester.sendEventToBinding(ptr.scroll(const Offset(0, 100)));
      await tester.pumpAndSettle();
      expect(ctrl.offset, closeTo(200.0, 0.5));

      await tester.sendEventToBinding(ptr.scroll(const Offset(0, 150)));
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 40));
      final mid = ctrl.offset;
      await tester.sendEventToBinding(ptr.scroll(const Offset(0, -100)));
      await tester.pumpAndSettle();
      expect(ctrl.offset, lessThan(mid));
    });

    testWidgets('jumps immediately on mouse wheel when smoothEnabled is false', (tester) async {
      final ctrl = SmoothScrollController(smoothEnabled: () => false);
      addTearDown(ctrl.dispose);

      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: SizedBox(
              width: 240,
              height: 200,
              child: ListView.builder(
                controller: ctrl,
                itemCount: 40,
                itemExtent: 50,
                itemBuilder: (_, i) => Text('Item $i'),
              ),
            ),
          ),
        ),
      );

      final ptr = TestPointer(1, PointerDeviceKind.mouse);
      await tester.sendEventToBinding(ptr.hover(tester.getCenter(find.byType(ListView))));
      await tester.sendEventToBinding(ptr.scroll(const Offset(0, 120)));
      await tester.pump();
      expect(ctrl.offset, closeTo(120.0, 0.5));
    });

    testWidgets('SmoothScroll widget wires SmoothScrollController and disposes cleanly', (tester) async {
      late SmoothScrollController captured;
      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: SizedBox(
              width: 240,
              height: 200,
              child: SmoothScroll(
                enabled: true,
                builder: (_, ctrl) {
                  captured = ctrl;
                  return SingleChildScrollView(
                    controller: ctrl,
                    child: const SizedBox(height: 1000),
                  );
                },
              ),
            ),
          ),
        ),
      );

      final ptr = TestPointer(1, PointerDeviceKind.mouse);
      await tester.sendEventToBinding(ptr.hover(tester.getCenter(find.byType(SingleChildScrollView))));
      await tester.sendEventToBinding(ptr.scroll(const Offset(0, 100)));
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 50));
      expect(captured.offset, greaterThan(0));
      expect(captured.offset, lessThan(100));

      await tester.pumpAndSettle();
      expect(captured.offset, closeTo(100.0, 0.5));
      await tester.pumpWidget(const SizedBox.shrink());
    });
  });

  group('AnimatedRefreshIcon', () {
    Widget icon({
      required bool spinning,
      bool enabled = true,
    }) =>
        _wrap(
          AnimatedRefreshIcon(
            spinning: spinning,
            enabled: enabled,
            color: Colors.white,
          ),
        );

    double turns(WidgetTester tester) => tester
        .widget<RotationTransition>(
          find.descendant(
            of: find.byType(AnimatedRefreshIcon),
            matching: find.byType(RotationTransition),
          ),
        )
        .turns
        .value;

    testWidgets('rotates concentrically and settles cleanly back to upright on stop', (tester) async {
      await tester.pumpWidget(icon(spinning: false));
      expect(turns(tester), 0.0);
      expect(
        find.descendant(of: find.byType(AnimatedRefreshIcon), matching: find.byType(CustomPaint)),
        findsOneWidget,
      );
      expect(
        find.descendant(of: find.byType(AnimatedRefreshIcon), matching: find.byType(Icon)),
        findsNothing,
      );

      await tester.pumpWidget(icon(spinning: true));
      await tester.pump(const Duration(milliseconds: 350));
      final midSpin = turns(tester);
      expect(midSpin, greaterThan(0.25));
      expect(midSpin, lessThan(0.75));

      // Stopping scan completes the turn smoothly clockwise instead of freezing tilted.
      await tester.pumpWidget(icon(spinning: false));
      await tester.pump(const Duration(milliseconds: 40));
      final settling = turns(tester);
      expect(settling, greaterThan(midSpin));

      await tester.pumpAndSettle();
      expect(turns(tester), closeTo(0.0, 1e-6));
    });

    testWidgets('resumes clockwise mid-settle and snaps upright when disabled', (tester) async {
      await tester.pumpWidget(icon(spinning: true));
      await tester.pump(const Duration(milliseconds: 350));

      await tester.pumpWidget(icon(spinning: false));
      await tester.pump(const Duration(milliseconds: 40));
      final midSettle = turns(tester);
      expect(midSettle, greaterThan(0.25));
      expect(midSettle, lessThan(1.0));

      // Restarting scan mid-settle continues forward clockwise without snapping.
      await tester.pumpWidget(icon(spinning: true));
      await tester.pump(const Duration(milliseconds: 50));
      expect(turns(tester), greaterThan(midSettle));

      // Turning animations off snaps straight back upright.
      await tester.pumpWidget(icon(spinning: true, enabled: false));
      expect(turns(tester), 0.0);
    });
  });
}
