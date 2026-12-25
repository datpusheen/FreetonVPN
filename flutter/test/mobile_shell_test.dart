import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:freeton_flutter/bridge/bridge_client.dart';
import 'package:freeton_flutter/bridge/models.dart';
import 'package:freeton_flutter/platform/platform_profile.dart';
import 'package:freeton_flutter/state/app_controller.dart';
import 'package:freeton_flutter/theme/freeton_theme.dart';
import 'package:freeton_flutter/ui/app_shell.dart';
import 'package:freeton_flutter/ui/motion.dart';

class _FakeBridge implements BridgeTransport {
  final _ctrl = StreamController<BridgeEvent>.broadcast();

  void emit(BridgeEvent ev) => _ctrl.add(ev);

  @override
  Stream<BridgeEvent> get events => _ctrl.stream;

  @override
  Future<void> start() async {}

  @override
  Future<void> restart() async {}

  @override
  Future<void> send(Map<String, dynamic> command) async {}

  @override
  Future<void> dispose() async => _ctrl.close();
}

void main() {
  Future<AppController> makeMobileController(
    WidgetTester tester,
    _FakeBridge bridge, {
    required bool loggedIn,
  }) async {
    final ctrl = AppController(bridge, enablePolling: false);
    await ctrl.initialize();
    bridge.emit(
      InitStateEvent(
        platform: 'android',
        capabilities: PlatformCapabilitiesModel.androidDefault,
        isLoggedIn: loggedIn,
        account: loggedIn ? 'user@proton.me' : null,
        uiTheme: FreetonThemeMode.teal,
        animationsEnabled: false,
        windowsAccentRgb: const [0x80, 0xD5, 0xC6],
        userLocation: const UserLocation(country: 'VN', lat: 21.0278, lon: 105.8342),
        servers: const [
          ServerNode(
            name: 'SG-FREE#1',
            country: 'SG',
            city: 'Singapore',
            load: 25,
            status: 1,
            domain: 'sg.protonvpn.net',
            entryIp: '198.51.100.1',
            exitIp: '198.51.100.1',
            x25519PublicKey: 'pub',
            pingMs: 32,
          ),
        ],
        warp: null,
        serviceHealth: const ServiceHealth(healthy: false, error: 'ignored on android'),
        tunnelState: const TunnelState(status: TunnelStatus.disconnected),
        gameCatalog: const [
          GameProfileModel(
            id: 'pubg-mobile',
            displayName: 'PUBG Mobile',
            platforms: ['mobile'],
            servers: [
              GameServerTargetModel(
                id: 'pubgm-sg',
                displayName: 'Singapore',
                region: GameRegionGroup.asia,
                probeHost: 'dynamodb.ap-southeast-1.amazonaws.com',
                probePort: 80,
                protocol: 'http_keep_alive',
                latitude: 1.35,
                longitude: 103.82,
              ),
            ],
          ),
        ],
      ),
    );
    await tester.pump();
    return ctrl;
  }

  testWidgets('MobileShell hides bottom nav on login screen', (tester) async {
    final bridge = _FakeBridge();
    final ctrl = await makeMobileController(tester, bridge, loggedIn: false);

    await tester.pumpWidget(
      MaterialApp(
        theme: buildFreetonTheme(FreetonThemeMode.teal, animationsEnabled: false),
        home: AppShell(controller: ctrl, platformProfile: AppPlatformProfile.mobile),
      ),
    );
    await tester.pump();

    expect(find.byKey(const Key('mobile_bottom_nav')), findsNothing);
    expect(find.byType(MotionEnter), findsOneWidget);
    expect(find.byTooltip('Thu nhỏ'), findsNothing);
    expect(find.byTooltip('Đóng'), findsNothing);

    await tester.runAsync(ctrl.disposeController);
    await tester.pumpWidget(const SizedBox.shrink());
  });

  testWidgets('MobileShell animates transitions across all 4 tabs cleanly', (tester) async {
    final bridge = _FakeBridge();
    final ctrl = await makeMobileController(tester, bridge, loggedIn: true);
    ctrl.animationsEnabled = true;

    await tester.pumpWidget(
      MaterialApp(
        theme: buildFreetonTheme(FreetonThemeMode.teal, animationsEnabled: true),
        home: AppShell(controller: ctrl, platformProfile: AppPlatformProfile.mobile),
      ),
    );
    await tester.pump();
    await tester.pump(FreetonMotion.long);
    expect(find.byType(MotionEnter), findsOneWidget);
    expect(find.byKey(const Key('mobile_bottom_nav')), findsOneWidget);

    for (final label in ['Máy chủ', 'Game Mode', 'Cài đặt', 'Kết nối']) {
      await tester.tap(find.text(label));
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 120));
      expect(tester.takeException(), isNull);
      await tester.pump(FreetonMotion.medium);
      expect(tester.takeException(), isNull);
    }

    expect(ctrl.mobileTabIndex, 0);
    final TickerMode ticker = tester.widget(
      find.byKey(const Key('home_globe_ticker_mode'), skipOffstage: false),
    );
    expect(ticker.enabled, isTrue);

    await tester.runAsync(ctrl.disposeController);
    await tester.pumpWidget(const SizedBox.shrink());
  });

  testWidgets('MobileShell renders 4 tabs, pauses globe TickerMode off-tab/background, gates Windows controls, and supports all 4 themes',
      (tester) async {
    final bridge = _FakeBridge();
    final ctrl = await makeMobileController(tester, bridge, loggedIn: true);

    await tester.pumpWidget(
      ListenableBuilder(
        listenable: ctrl,
        builder: (_, _) => MaterialApp(
          theme: buildFreetonTheme(
            ctrl.themeMode,
            windowsAccent: ctrl.windowsAccent,
            animationsEnabled: ctrl.animationsEnabled,
          ),
          home: AppShell(controller: ctrl, platformProfile: AppPlatformProfile.mobile),
        ),
      ),
    );
    await tester.pump();

    // 4-tab NavigationBar visible and desktop buttons absent.
    expect(find.byKey(const Key('mobile_bottom_nav')), findsOneWidget);
    expect(find.text('Kết nối'), findsOneWidget);
    expect(find.text('Máy chủ'), findsOneWidget);
    expect(find.text('Game Mode'), findsOneWidget);
    expect(find.text('Cài đặt'), findsOneWidget);
    expect(find.byTooltip('Thu nhỏ'), findsNothing);
    // UAC service repair banner hidden on Android even when serviceHealth.healthy is false.
    expect(find.text('Sửa (UAC)'), findsNothing);

    // Globe TickerMode enabled on Tab 0 when resumed.
    TickerMode ticker = tester.widget(find.byKey(const Key('home_globe_ticker_mode')));
    expect(ticker.enabled, isTrue);

    // Backgrounding pauses TickerMode. Follow Flutter's valid lifecycle state
    // machine: resumed -> inactive -> hidden -> paused -> hidden -> inactive -> resumed.
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.inactive);
    await tester.pump();
    ticker = tester.widget(find.byKey(const Key('home_globe_ticker_mode')));
    expect(ticker.enabled, isFalse);

    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.hidden);
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.paused);
    await tester.pump();
    ticker = tester.widget(find.byKey(const Key('home_globe_ticker_mode')));
    expect(ticker.enabled, isFalse);

    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.hidden);
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.inactive);
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
    await tester.pump();
    ticker = tester.widget(find.byKey(const Key('home_globe_ticker_mode')));
    expect(ticker.enabled, isTrue);

    // Switch to Tab 1 (Máy chủ): Back arrow hidden, TickerMode disabled, connect returns to Tab 0.
    await tester.tap(find.text('Máy chủ'));
    await tester.pump();
    expect(ctrl.mobileTabIndex, 1);
    ticker = tester.widget(
      find.byKey(const Key('home_globe_ticker_mode'), skipOffstage: false),
    );
    expect(ticker.enabled, isFalse);
    expect(find.byIcon(Icons.arrow_back_rounded), findsNothing);

    await tester.tap(find.text('SG-FREE#1'));
    await tester.pump();
    expect(ctrl.mobileTabIndex, 0);

    // Switch to Tab 3 (Cài đặt): zero Windows-only controls visible, system theme labeled "Hệ thống".
    await tester.tap(find.text('Cài đặt'));
    await tester.pump();
    expect(ctrl.mobileTabIndex, 3);
    expect(find.text('Khởi động cùng Windows (Startup)'), findsNothing);
    expect(find.text('Sửa dịch vụ (UAC)'), findsNothing);
    expect(find.text('Log Realtime (CLI)'), findsNothing);
    expect(find.text('Mở thư mục Log'), findsNothing);
    expect(find.text('Hệ thống'), findsOneWidget);
    expect(find.text('Đóng'), findsNothing);
    expect(find.textContaining('Xuất file .conf'), findsOneWidget);

    // Switch across all 4 themes cleanly with animations disabled.
    for (final mode in FreetonThemeMode.values) {
      ctrl.themeMode = mode;
      ctrl.notifyListeners();
      await tester.pump();
    }

    // PopScope returns from Tab 3 -> Tab 0.
    final dynamic widgetsAppState = tester.state(find.byType(WidgetsApp));
    await widgetsAppState.didPopRoute();
    await tester.pump();
    expect(ctrl.mobileTabIndex, 0);

    await tester.runAsync(ctrl.disposeController);
    await tester.pumpWidget(const SizedBox.shrink());
  });
}
