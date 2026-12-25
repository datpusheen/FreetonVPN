import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:freeton_flutter/bridge/bridge_client.dart';
import 'package:freeton_flutter/bridge/models.dart';
import 'package:freeton_flutter/state/app_controller.dart';
import 'package:freeton_flutter/theme/freeton_theme.dart';
import 'package:freeton_flutter/ui/game_mode_screen.dart';

class _FakeBridge implements BridgeTransport {
  final _ctrl = StreamController<BridgeEvent>.broadcast();
  final sent = <Map<String, dynamic>>[];

  void emit(BridgeEvent ev) => _ctrl.add(ev);

  @override
  Stream<BridgeEvent> get events => _ctrl.stream;

  @override
  Future<void> start() async {}

  @override
  Future<void> restart() async {}

  @override
  Future<void> send(Map<String, dynamic> command) async => sent.add(command);

  @override
  Future<void> dispose() async => _ctrl.close();
}

void main() {
  testWidgets('Android GameModeScreen guides empty-server scan, cancels mid-run, and navigates home on recommendation connect',
      (tester) async {
    final bridge = _FakeBridge();
    final ctrl = AppController(bridge, enablePolling: false);
    await ctrl.initialize();
    var navigatedHome = 0;

    final mobileGame = GameProfileModel(
      id: 'pubg-mobile',
      displayName: 'PUBG Mobile',
      platforms: const ['mobile'],
      servers: const [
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
    );

    ctrl.gameCatalog = [mobileGame];
    ctrl.selectedGameId = 'pubg-mobile';
    ctrl.selectedGameServerId = 'pubgm-sg';
    ctrl.animationsEnabled = false;
    ctrl.servers = const [];

    await tester.pumpWidget(
      MaterialApp(
        theme: buildFreetonTheme(FreetonThemeMode.teal, animationsEnabled: false),
        home: GameModeScreen(
          controller: ctrl,
          embeddedInTab: true,
          onConnectedNavigateHome: () => navigatedHome += 1,
        ),
      ),
    );

    // Embedded tab Step 0 hides Back arrow and guides scanning when servers empty.
    expect(find.byIcon(Icons.arrow_back_rounded), findsNothing);
    expect(find.text('Chưa có danh sách máy chủ VPN để đo ping game.'), findsOneWidget);
    await tester.tap(find.text('Quét ngay'));
    await tester.pump();
    expect(bridge.sent.any((c) => c['type'] == 'scan_servers'), isTrue);

    // Populate a VPN node and simulate benchmark recommendation.
    const node = ServerNode(
      name: 'SG-FREE#1',
      country: 'SG',
      city: 'Singapore',
      load: 20,
      status: 1,
      domain: 'sg.protonvpn.net',
      entryIp: '198.51.100.1',
      exitIp: '198.51.100.1',
      x25519PublicKey: 'pub',
      pingMs: 30,
    );
    ctrl.servers = const [node];
    ctrl.gameStep = 2;
    ctrl.gameScanning = true;
    ctrl.gameStatusText = 'Đang đo ping...';
    ctrl.notifyListeners();
    await tester.pump();

    await ctrl.cancelGameBenchmark();
    await tester.pump();
    expect(ctrl.gameScanning, isFalse);
    expect(bridge.sent.any((c) => c['type'] == 'cancel_game_benchmark'), isTrue);

    ctrl.gameDirectResult = const DirectProbeResultModel(medianMs: 120);
    ctrl.gameNodeResults = const [
      NodeGameProbeResultModel(server: node, medianMs: 42),
    ];
    ctrl.gameRecommendation = const UseVpnRecommendation(
      nodeIndex: 0,
      pingMs: 42,
      deltaMs: 78,
    );
    ctrl.notifyListeners();
    await tester.pump();

    await tester.tap(find.text('Kết nối SG-FREE#1'));
    await tester.pump();
    expect(navigatedHome, 1);

    await tester.runAsync(ctrl.disposeController);
    await tester.pumpWidget(const SizedBox.shrink());
  });
}
