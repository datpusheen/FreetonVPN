import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:freeton_flutter/bridge/bridge_client.dart';
import 'package:freeton_flutter/bridge/models.dart';
import 'package:freeton_flutter/globe/globe_math.dart';
import 'package:freeton_flutter/globe/globe_widget.dart';
import 'package:freeton_flutter/platform/platform_profile.dart';
import 'package:freeton_flutter/state/app_controller.dart';
import 'package:freeton_flutter/theme/freeton_theme.dart';
import 'package:freeton_flutter/ui/app_shell.dart';
import 'package:freeton_flutter/ui/game_mode_screen.dart';
import 'package:freeton_flutter/ui/motion.dart';
import 'package:freeton_flutter/ui/server_drawer_screen.dart';
import 'package:freeton_flutter/ui/settings_sheet.dart';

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

    // Switch to Tab 3 (Cài đặt): zero Windows-only controls visible, system swatch tooltip "Hệ thống", WireGuard collapsed by default.
    await tester.tap(find.text('Cài đặt'));
    await tester.pump();
    expect(ctrl.mobileTabIndex, 3);
    expect(find.text('Khởi động cùng Windows'), findsNothing);
    expect(find.byKey(const Key('settings_startup_switch')), findsNothing);
    expect(find.byKey(const Key('settings_start_minimized_switch')), findsNothing);
    expect(find.byKey(const Key('settings_section_service_header')), findsNothing);
    expect(find.text('Log Realtime'), findsNothing);
    expect(find.text('Thư mục Log'), findsNothing);
    expect(find.byType(ChoiceChip), findsNothing);
    expect(find.text('Hệ thống'), findsNothing);
    expect(find.byTooltip('Hệ thống'), findsOneWidget);
    expect(find.byKey(const Key('settings_theme_swatch_system')), findsOneWidget);
    expect(find.text('Đóng'), findsNothing);

    // WireGuard section starts collapsed and reveals export + LAN access on 1 tap.
    expect(find.byKey(const Key('settings_section_wireguard_header')), findsOneWidget);
    expect(find.byKey(const Key('settings_section_wireguard_body')), findsNothing);
    expect(find.textContaining('Xuất .conf'), findsNothing);
    await tester.tap(find.byKey(const Key('settings_section_wireguard_header')));
    await tester.pump();
    expect(find.byKey(const Key('settings_section_wireguard_body')), findsOneWidget);
    expect(find.textContaining('Xuất .conf'), findsOneWidget);
    expect(find.byKey(const Key('settings_lan_access_switch')), findsOneWidget);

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

  testWidgets('MobileShell preserves tab State and search input across animated transitions',
      (tester) async {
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

    final globeState = tester.state(find.byType(GlobeWidget, skipOffstage: false));
    final serverState = tester.state(find.byType(ServerDrawerScreen, skipOffstage: false));
    final gameState = tester.state(find.byType(GameModeScreen, skipOffstage: false));
    final settingsState = tester.state(find.byType(SettingsScreen, skipOffstage: false));

    void expectSameStates() {
      expect(
        identical(globeState, tester.state(find.byType(GlobeWidget, skipOffstage: false))),
        isTrue,
      );
      expect(
        identical(serverState, tester.state(find.byType(ServerDrawerScreen, skipOffstage: false))),
        isTrue,
      );
      expect(
        identical(gameState, tester.state(find.byType(GameModeScreen, skipOffstage: false))),
        isTrue,
      );
      expect(
        identical(settingsState, tester.state(find.byType(SettingsScreen, skipOffstage: false))),
        isTrue,
      );
    }

    await tester.tap(find.text('Máy chủ'));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 120));
    expectSameStates();
    await tester.pump(FreetonMotion.medium);
    expectSameStates();

    final searchField = find.descendant(
      of: find.byType(ServerDrawerScreen),
      matching: find.byType(TextField),
    );
    await tester.enterText(searchField, 'SG');
    await tester.pump();

    for (final label in ['Game Mode', 'Cài đặt', 'Kết nối', 'Máy chủ']) {
      await tester.tap(find.text(label));
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 120));
      expectSameStates();
      await tester.pump(FreetonMotion.medium);
      expectSameStates();
    }

    final TextField persistedField = tester.widget(searchField);
    expect(persistedField.controller?.text, 'SG');

    await tester.runAsync(ctrl.disposeController);
    await tester.pumpWidget(const SizedBox.shrink());
  });

  testWidgets('MobileShell handles rapid mid-transition tab switches without leaving stale tabs visible',
      (tester) async {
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

    bool isOffstage(int index) {
      final Offstage widget = tester.widget(
        find.byKey(Key('mobile_tab_slot_$index'), skipOffstage: false),
      );
      return widget.offstage;
    }

    await tester.tap(find.text('Máy chủ'));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 80));

    await tester.tap(find.text('Game Mode'));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 60));

    await tester.tap(find.text('Cài đặt'));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 40));

    expect(tester.takeException(), isNull);
    expect(isOffstage(0), isTrue);
    expect(isOffstage(1), isTrue);
    expect(isOffstage(2), isFalse);
    expect(isOffstage(3), isFalse);

    await tester.pump(FreetonMotion.medium);
    expect(tester.takeException(), isNull);
    expect(ctrl.mobileTabIndex, 3);
    expect(isOffstage(0), isTrue);
    expect(isOffstage(1), isTrue);
    expect(isOffstage(2), isTrue);
    expect(isOffstage(3), isFalse);

    TickerMode ticker = tester.widget(
      find.byKey(const Key('home_globe_ticker_mode'), skipOffstage: false),
    );
    expect(ticker.enabled, isFalse);

    await tester.tap(find.text('Kết nối'));
    await tester.pump();
    await tester.pump(FreetonMotion.medium);
    await tester.pump(const Duration(milliseconds: 20));
    expect(isOffstage(0), isFalse);
    expect(isOffstage(1), isTrue);
    expect(isOffstage(2), isTrue);
    expect(isOffstage(3), isTrue);

    ticker = tester.widget(
      find.byKey(const Key('home_globe_ticker_mode'), skipOffstage: false),
    );
    expect(ticker.enabled, isTrue);

    await tester.runAsync(ctrl.disposeController);
    await tester.pumpWidget(const SizedBox.shrink());
  });

  test('GlobePainter.shouldRepaint returns false for identical inputs and true on state changes', () {
    final theme = buildFreetonTheme(FreetonThemeMode.teal);
    final scheme = theme.colorScheme;
    final extra = theme.extension<FreetonExtraColors>()!;
    const sampleServer = ServerNode(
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
    );
    final markersA = buildCountryMarkers(const [sampleServer]);
    final markersB = buildCountryMarkers(const [sampleServer]);
    final markersChanged = buildCountryMarkers(const [
      ServerNode(
        name: 'JP-FREE#1',
        country: 'JP',
        city: 'Tokyo',
        load: 20,
        status: 1,
        domain: 'jp.protonvpn.net',
        entryIp: '198.51.100.2',
        exitIp: '198.51.100.2',
        x25519PublicKey: 'pub2',
        pingMs: 48,
      ),
    ]);

    GlobePainter makePainter({
      double yawRad = 0.25,
      bool tunnelVerified = false,
      String? hoveredCountryCode,
      List<GlobeCountryMarker>? markers,
    }) {
      return GlobePainter(
        scheme: scheme,
        extra: extra,
        yawRad: yawRad,
        pitchRad: -0.1,
        zoom: 1.0,
        markers: markers ?? markersA,
        userOrigin: const (21.0278, 105.8342),
        selectedCountry: 'SG',
        selectedIsWarp: false,
        connectedCountry: null,
        connectedIsWarp: false,
        tunnelVerified: tunnelVerified,
        tunnelRunning: false,
        isConnecting: false,
        arcTarget: null,
        arcProgress: 1.0,
        arcAlpha: 0.0,
        landingPulse: 0.0,
        animTimeSecs: 0.0,
        animationsEnabled: true,
        hoveredCountryCode: hoveredCountryCode,
      );
    }

    final base = makePainter();
    final identicalCopy = makePainter(markers: markersB);
    expect(base.shouldRepaint(identicalCopy), isFalse);
    expect(base.shouldRepaint(makePainter(yawRad: 0.5)), isTrue);
    expect(base.shouldRepaint(makePainter(tunnelVerified: true)), isTrue);
    expect(base.shouldRepaint(makePainter(hoveredCountryCode: 'SG')), isTrue);
    expect(base.shouldRepaint(makePainter(markers: markersChanged)), isTrue);
  });

  testWidgets('Android Settings tab hides Windows Startup and Start minimized across all 4 themes',
      (tester) async {
    final bridge = _FakeBridge();
    final ctrl = await makeMobileController(tester, bridge, loggedIn: true);

    for (final mode in FreetonThemeMode.values) {
      ctrl.themeMode = mode;
      await tester.pumpWidget(
        MaterialApp(
          theme: buildFreetonTheme(mode, animationsEnabled: false),
          home: AppShell(controller: ctrl, platformProfile: AppPlatformProfile.mobile),
        ),
      );
      await tester.pump();
      await tester.tap(find.text('Cài đặt'));
      await tester.pump();
      await tester.pump(FreetonMotion.medium);

      expect(tester.takeException(), isNull);
      expect(find.text('Khởi động cùng Windows'), findsNothing);
      expect(find.byKey(const Key('settings_startup_switch')), findsNothing);
      expect(find.byKey(const Key('settings_start_minimized_switch')), findsNothing);
      expect(find.byKey(const Key('settings_section_service_header')), findsNothing);
      expect(find.text('Hệ thống'), findsNothing);
      expect(find.byTooltip('Hệ thống'), findsOneWidget);
    }

    await tester.runAsync(ctrl.disposeController);
    await tester.pumpWidget(const SizedBox.shrink());
  });
}
