import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:freeton_flutter/bridge/bridge_client.dart';
import 'package:freeton_flutter/bridge/models.dart';
import 'package:freeton_flutter/state/app_controller.dart';
import 'package:freeton_flutter/theme/freeton_theme.dart';
import 'package:freeton_flutter/ui/home_screen.dart';
import 'package:freeton_flutter/ui/motion.dart';

class _TestTransport implements BridgeTransport {
  final _ctrl = StreamController<BridgeEvent>.broadcast();
  final List<Map<String, dynamic>> sent = [];

  @override
  Stream<BridgeEvent> get events => _ctrl.stream;

  @override
  Future<void> start() async {}

  @override
  Future<void> restart() async {}

  @override
  Future<void> send(Map<String, dynamic> command) async => sent.add(command);

  void emit(BridgeEvent ev) => _ctrl.add(ev);

  @override
  Future<void> dispose() async => _ctrl.close();
}

Widget _wrap(Widget child, AppController ctrl) {
  return MaterialApp(
    theme: buildFreetonTheme(ctrl.themeMode, animationsEnabled: ctrl.animationsEnabled),
    home: Scaffold(body: child),
  );
}

void main() {
  testWidgets('renders all tunnel headlines and Switch triggers connect/disconnect', (tester) async {
    final transport = _TestTransport();
    final ctrl = AppController(transport, enablePolling: false);
    await ctrl.initialize();
    transport.emit(
      const InitStateEvent(
        isLoggedIn: true,
        account: 'user@proton.me',
        uiTheme: FreetonThemeMode.teal,
        animationsEnabled: false,
        windowsAccentRgb: null,
        userLocation: UserLocation(country: 'VN', lat: 21.0, lon: 105.8),
        servers: [
          ServerNode(
            name: 'SG-FREE#1',
            country: 'SG',
            city: 'Singapore',
            load: 25.0,
            entryIp: '1.2.3.4',
            pingMs: 32.0,
            latitude: 1.35,
            longitude: 103.82,
          ),
        ],
        warp: null,
        serviceHealth: ServiceHealth(healthy: true),
        tunnelState: TunnelState(status: TunnelStatus.disconnected),
      ),
    );
    await tester.pumpWidget(_wrap(HomeScreen(controller: ctrl, onOpenDrawer: () {}), ctrl));
    await tester.pump();

    expect(find.text('CHƯA BẬT VPN'), findsOneWidget);
    expect(find.text('Sẵn sàng'), findsOneWidget);
    expect(find.textContaining('●'), findsNothing);

    await tester.tap(find.byType(Switch));
    await tester.pump();
    expect(transport.sent.any((c) => c['type'] == 'connect'), isTrue);
    expect(find.text('ĐANG KẾT NỐI...'), findsOneWidget);
    expect(find.text('Đang kết nối'), findsOneWidget);

    transport.emit(
      const TunnelStateEvent(
        TunnelState(
          status: TunnelStatus.connected,
          livePublicIp: '203.0.113.5',
          activeTunnel: ActiveTunnelInfo(
            serverName: 'SG-FREE#1',
            country: 'SG',
            entryIp: '1.2.3.4',
            x25519Pubkey: 'pub',
            address: '10.2.0.2/32',
            dns: '10.2.0.1',
            port: 51820,
            connectedAtUnix: 1700000000,
          ),
        ),
      ),
    );
    await tester.pump();
    expect(find.text('ĐÃ KẾT NỐI'), findsOneWidget);
    expect(find.textContaining('203.0.113.5'), findsOneWidget);
    expect(find.textContaining('●'), findsNothing);

    await tester.tap(find.byType(Switch));
    await tester.pump();
    expect(transport.sent.any((c) => c['type'] == 'disconnect'), isTrue);

    transport.emit(
      const TunnelStateEvent(
        TunnelState(
          status: TunnelStatus.verifying,
          activeTunnel: ActiveTunnelInfo(
            serverName: 'SG-FREE#1',
            country: 'SG',
            entryIp: '1.2.3.4',
            x25519Pubkey: 'pub',
            address: '10.2.0.2/32',
            dns: '10.2.0.1',
            port: 51820,
            connectedAtUnix: 1700000000,
          ),
        ),
      ),
    );
    await tester.pump();
    expect(find.text('ĐANG XÁC MINH...'), findsOneWidget);
    expect(find.text('Đang xác minh'), findsOneWidget);

    transport.emit(
      const TunnelStateEvent(
        TunnelState(
          status: TunnelStatus.unverified,
          reason: 'Handshake timeout',
          activeTunnel: ActiveTunnelInfo(
            serverName: 'SG-FREE#1',
            country: 'SG',
            entryIp: '1.2.3.4',
            x25519Pubkey: 'pub',
            address: '10.2.0.2/32',
            dns: '10.2.0.1',
            port: 51820,
            connectedAtUnix: 1700000000,
          ),
        ),
      ),
    );
    await tester.pump();
    expect(find.text('VPN CHƯA XÁC MINH'), findsOneWidget);
    await tester.runAsync(ctrl.disposeController);
  });

  testWidgets('displays Service Unavailable warning card with Thử kiểm tra lại calling refreshStatus', (tester) async {
    final transport = _TestTransport();
    final ctrl = AppController(transport, enablePolling: false);
    await ctrl.initialize();
    transport.emit(
      const InitStateEvent(
        isLoggedIn: true,
        account: 'user@proton.me',
        uiTheme: FreetonThemeMode.teal,
        animationsEnabled: false,
        windowsAccentRgb: null,
        userLocation: UserLocation(country: 'VN', lat: 21.0, lon: 105.8),
        servers: [],
        warp: null,
        serviceHealth: ServiceHealth(healthy: false, error: 'Pipe unavailable'),
        tunnelState: TunnelState(status: TunnelStatus.disconnected),
      ),
    );
    await tester.pumpWidget(_wrap(HomeScreen(controller: ctrl, onOpenDrawer: () {}), ctrl));
    await tester.pump();

    expect(find.text('Thử kiểm tra lại'), findsOneWidget);
    await tester.tap(find.text('Thử kiểm tra lại'));
    await tester.pump();
    expect(transport.sent.any((c) => c['type'] == 'refresh_status'), isTrue);
    await tester.runAsync(ctrl.disposeController);
  });

  testWidgets('selected server card displays node name/ping/load and opens server drawer on tap', (tester) async {
    final transport = _TestTransport();
    final ctrl = AppController(transport, enablePolling: false);
    await ctrl.initialize();
    var drawerOpened = false;
    transport.emit(
      const InitStateEvent(
        isLoggedIn: true,
        account: 'user@proton.me',
        uiTheme: FreetonThemeMode.teal,
        animationsEnabled: false,
        windowsAccentRgb: null,
        userLocation: UserLocation(country: 'VN', lat: 21.0, lon: 105.8),
        servers: [
          ServerNode(
            name: 'JP-FREE#7',
            country: 'JP',
            city: 'Tokyo',
            load: 42.0,
            pingMs: 55.0,
            latitude: 35.67,
            longitude: 139.65,
          ),
        ],
        warp: null,
        serviceHealth: ServiceHealth(healthy: true),
        tunnelState: TunnelState(status: TunnelStatus.disconnected),
      ),
    );
    await tester.pumpWidget(
      _wrap(HomeScreen(controller: ctrl, onOpenDrawer: () => drawerOpened = true), ctrl),
    );
    await tester.pump();

    expect(find.text('JP-FREE#7'), findsOneWidget);
    expect(find.text('55 ms'), findsOneWidget);
    expect(find.text('42%'), findsOneWidget);

    await tester.tap(find.text('JP-FREE#7'));
    await tester.pump();
    expect(drawerOpened, isTrue);
    await tester.runAsync(ctrl.disposeController);
  });

  testWidgets('StatusCard renders ĐANG NGẮT KẾT NỐI and disables Switch mid-transition', (tester) async {
    final transport = _TestTransport();
    final ctrl = AppController(transport, enablePolling: false);
    await ctrl.initialize();
    transport.emit(
      const InitStateEvent(
        isLoggedIn: true,
        account: 'u@proton.me',
        uiTheme: FreetonThemeMode.teal,
        animationsEnabled: false,
        windowsAccentRgb: null,
        userLocation: UserLocation(country: 'VN', lat: 21.0, lon: 105.8),
        servers: [],
        warp: null,
        serviceHealth: ServiceHealth(healthy: true),
        tunnelState: TunnelState(status: TunnelStatus.disconnecting),
      ),
    );
    await tester.pumpWidget(_wrap(HomeScreen(controller: ctrl, onOpenDrawer: () {}), ctrl));
    await tester.pump();

    expect(find.text('ĐANG NGẮT KẾT NỐI...'), findsOneWidget);
    final sw = tester.widget<Switch>(find.byType(Switch));
    expect(sw.onChanged, isNull);
    await tester.runAsync(ctrl.disposeController);
  });

  testWidgets('with animations on, StatusCard crossfades headline and home parts use motion helpers', (tester) async {
    final transport = _TestTransport();
    final ctrl = AppController(transport, enablePolling: false);
    await ctrl.initialize();
    transport.emit(
      const InitStateEvent(
        isLoggedIn: true,
        account: 'u@proton.me',
        uiTheme: FreetonThemeMode.teal,
        animationsEnabled: true,
        windowsAccentRgb: null,
        userLocation: UserLocation(country: 'VN', lat: 21.0, lon: 105.8),
        servers: [
          ServerNode(name: 'SG-FREE#1', country: 'SG', city: 'Singapore', load: 25.0, entryIp: '1.2.3.4', pingMs: 32.0),
        ],
        warp: null,
        serviceHealth: ServiceHealth(healthy: true),
        tunnelState: TunnelState(status: TunnelStatus.disconnected),
      ),
    );
    await tester.pumpWidget(_wrap(HomeScreen(controller: ctrl, onOpenDrawer: () {}), ctrl));
    await tester.pump();
    expect(ctrl.animationsEnabled, isTrue);

    // Service banner and selected-server card are wrapped in motion helpers.
    expect(find.byType(MotionReveal), findsWidgets);
    expect(find.byType(MotionSwitcher), findsWidgets);

    await tester.tap(find.byType(Switch));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 60));
    // Mid-crossfade: old and new headline coexist.
    expect(find.text('CHƯA BẬT VPN'), findsOneWidget);
    expect(find.text('ĐANG KẾT NỐI...'), findsOneWidget);

    await tester.pump(const Duration(milliseconds: 400));
    expect(find.text('CHƯA BẬT VPN'), findsNothing);
    expect(find.text('ĐANG KẾT NỐI...'), findsOneWidget);

    await tester.runAsync(ctrl.disposeController);
    await tester.pumpWidget(const SizedBox.shrink());
  });

  testWidgets('StatusCard shows connecting reason and Switch cancels connecting', (tester) async {
    final transport = _TestTransport();
    final ctrl = AppController(transport, enablePolling: false);
    await ctrl.initialize();
    transport.emit(
      const InitStateEvent(
        isLoggedIn: true,
        account: 'u@proton.me',
        uiTheme: FreetonThemeMode.teal,
        animationsEnabled: false,
        windowsAccentRgb: null,
        userLocation: UserLocation(country: 'VN', lat: 21.0, lon: 105.8),
        servers: [
          ServerNode(
            name: 'Cloudflare WARP (SIN)',
            country: 'SG',
            domain: 'engage.cloudflareclient.com',
            entryIp: '162.159.192.1',
          ),
        ],
        warp: null,
        serviceHealth: ServiceHealth(healthy: true),
        tunnelState: TunnelState(
          status: TunnelStatus.connecting,
          reason: 'Đang thử lại WARP (lần 2/4 • cổng 500)...',
        ),
      ),
    );
    await tester.pumpWidget(_wrap(HomeScreen(controller: ctrl, onOpenDrawer: () {}), ctrl));
    await tester.pump();

    expect(find.text('ĐANG KẾT NỐI...'), findsOneWidget);
    expect(find.text('Đang thử lại WARP (lần 2/4 • cổng 500)...'), findsOneWidget);

    await tester.tap(find.byType(Switch));
    await tester.pump();
    expect(transport.sent.any((c) => c['type'] == 'disconnect'), isTrue);

    await tester.runAsync(ctrl.disposeController);
  });
}
