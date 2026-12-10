import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:freeton_flutter/bridge/bridge_client.dart';
import 'package:freeton_flutter/bridge/models.dart';
import 'package:freeton_flutter/state/app_controller.dart';
import 'package:freeton_flutter/theme/freeton_theme.dart';
import 'package:freeton_flutter/ui/game_mode_screen.dart';
import 'package:freeton_flutter/ui/motion.dart';

class _GameTestTransport implements BridgeTransport {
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

Future<AppController> _seededGameController(
  _GameTestTransport t, {
  bool animations = false,
}) async {
  final ctrl = AppController(t, enablePolling: false);
  await ctrl.initialize();
  t.emit(
    InitStateEvent(
      isLoggedIn: true,
      account: 'user@proton.me',
      uiTheme: FreetonThemeMode.teal,
      animationsEnabled: animations,
      windowsAccentRgb: null,
      userLocation: const UserLocation(country: 'VN', lat: 21.0, lon: 105.8),
      servers: const [
        ServerNode(
          name: 'HK-FREE#1',
          country: 'HK',
          entryCountry: 'HK',
          entryIp: '10.0.0.1',
          x25519PublicKey: 'pk1',
          load: 25,
          pingMs: 32,
        ),
        ServerNode(
          name: 'SG-FREE#2',
          country: 'SG',
          entryCountry: 'SG',
          entryIp: '10.0.0.2',
          x25519PublicKey: 'pk2',
          load: 40,
          pingMs: 45,
        ),
      ],
      warp: null,
      serviceHealth: const ServiceHealth(healthy: true),
      tunnelState: const TunnelState(status: TunnelStatus.disconnected),
      gameCatalog: const [
        GameProfileModel(
          id: 'valorant',
          displayName: 'Valorant',
          servers: [
            GameServerTargetModel(
              id: 'ap-hongkong',
              displayName: 'Hong Kong',
              region: GameRegionGroup.asia,
              probeHost: 'dynamodb.ap-east-1.amazonaws.com',
              probePort: 80,
              protocol: 'http_keep_alive',
              latitude: 22.32,
              longitude: 114.17,
            ),
            GameServerTargetModel(
              id: 'eu-frankfurt',
              displayName: 'Frankfurt',
              region: GameRegionGroup.europe,
              probeHost: 'dynamodb.eu-central-1.amazonaws.com',
              probePort: 80,
              protocol: 'http_keep_alive',
              latitude: 50.11,
              longitude: 8.68,
            ),
          ],
        ),
        GameProfileModel(
          id: 'minecraft',
          displayName: 'Minecraft',
          servers: [
            GameServerTargetModel(
              id: 'mc-hypixel',
              displayName: 'Hypixel (US)',
              region: GameRegionGroup.americas,
              probeHost: 'mc.hypixel.net',
              probePort: 25565,
              protocol: 'minecraft_slp',
              latitude: 41.88,
              longitude: -87.63,
            ),
          ],
        ),
      ],
    ),
  );
  return ctrl;
}

Widget _wrap(Widget child, AppController ctrl) {
  return MaterialApp(
    theme: buildFreetonTheme(ctrl.themeMode, animationsEnabled: ctrl.animationsEnabled),
    home: Scaffold(body: child),
  );
}

void main() {
  testWidgets('GameModeScreen navigates 3 steps, renders UseVpn and triggers connect', (tester) async {
    final t = _GameTestTransport();
    final ctrl = await _seededGameController(t);
    ctrl.openGameModeReset();

    await tester.pumpWidget(_wrap(GameModeScreen(controller: ctrl), ctrl));
    await tester.pump();

    expect(find.text('Valorant'), findsOneWidget);
    expect(find.text('Minecraft'), findsOneWidget);

    await tester.tap(find.text('Valorant'));
    await tester.pump();
    expect(find.text('Bước 2/3'), findsOneWidget);
    expect(find.text('Hong Kong'), findsOneWidget);

    await tester.tap(find.widgetWithText(FilterChip, 'Châu Âu'));
    await tester.pump();
    expect(find.text('Frankfurt'), findsOneWidget);
    expect(find.text('Hong Kong'), findsNothing);

    await tester.tap(find.widgetWithText(FilterChip, 'Châu Á'));
    await tester.pump();
    await tester.tap(find.text('Hong Kong'));
    await tester.pump();

    expect(find.text('Bước 3/3'), findsOneWidget);
    expect(t.sent.any((c) => c['type'] == 'start_game_benchmark'), isTrue);

    t.emit(
      GameBenchmarkUpdateEvent(
        generation: ctrl.gameGeneration,
        stage: 'direct_complete',
        statusText: 'Đã xong baseline trực tiếp',
        index: 0,
        total: 2,
        direct: const DirectProbeResultModel(
          samplesMs: [95, 96, 94],
          medianMs: 95.0,
          jitterMs: 1.0,
        ),
      ),
    );
    t.emit(
      GameBenchmarkUpdateEvent(
        generation: ctrl.gameGeneration,
        stage: 'node_complete',
        index: 1,
        total: 2,
        nodeResult: const NodeGameProbeResultModel(
          server: ServerNode(
            name: 'HK-FREE#1',
            country: 'HK',
            entryCountry: 'HK',
            load: 25,
          ),
          medianMs: 38.0,
          jitterMs: 1.5,
          attempts: 1,
        ),
      ),
    );
    t.emit(
      GameBenchmarkUpdateEvent(
        generation: ctrl.gameGeneration,
        stage: 'finished',
        statusText: 'Hoàn tất đo ping!',
        index: 2,
        total: 2,
        recommendation: const UseVpnRecommendation(
          nodeIndex: 0,
          pingMs: 38.0,
          deltaMs: 57.0,
        ),
      ),
    );
    await tester.pump();
    await tester.pump();

    expect(find.textContaining('Nên bật VPN • HK-FREE#1'), findsOneWidget);
    expect(find.text('Không bật VPN (Direct)'), findsOneWidget);
    expect(find.text('#1 HK-FREE#1'), findsOneWidget);

    await tester.tap(find.widgetWithText(FilledButton, 'Kết nối HK-FREE#1'));
    await tester.pump();
    expect(t.sent.any((c) => c['type'] == 'connect'), isTrue);

    await tester.runAsync(ctrl.disposeController);
  });

  testWidgets('GameModeScreen slides forward and backward when animations are enabled', (tester) async {
    final t = _GameTestTransport();
    final ctrl = await _seededGameController(t, animations: true);
    ctrl.openGameModeReset();

    await tester.pumpWidget(_wrap(GameModeScreen(controller: ctrl), ctrl));
    await tester.pump();
    await tester.pumpAndSettle();

    await tester.tap(find.text('Valorant'));
    await tester.pump();
    final forwardEnter = tester.widget<MotionEnter>(find.byType(MotionEnter));
    expect(forwardEnter.key, const ValueKey('game_step_1'));
    expect(forwardEnter.beginOffset.dx, greaterThan(0));
    await tester.pumpAndSettle();

    await tester.tap(find.byIcon(Icons.arrow_back_rounded));
    await tester.pump();
    final backEnter = tester.widget<MotionEnter>(find.byType(MotionEnter));
    expect(backEnter.key, const ValueKey('game_step_0'));
    expect(backEnter.beginOffset.dx, lessThan(0));
    await tester.pump(const Duration(milliseconds: 60));

    // Rebuilding step 0 mid-backward-slide must not invert the slide direction.
    await tester.enterText(find.byType(TextField), 'Val');
    await tester.pump();
    final stillBack = tester.widget<MotionEnter>(find.byType(MotionEnter));
    expect(stillBack.beginOffset.dx, lessThan(0));
    await tester.pumpAndSettle();

    await tester.runAsync(ctrl.disposeController);
    await tester.pumpWidget(const SizedBox.shrink());
  });
}
