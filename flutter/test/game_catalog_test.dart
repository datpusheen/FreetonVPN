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
  testWidgets('GameModeScreen renders dynamic catalog updates, refresh trigger, and fallback icon',
      (tester) async {
    final bridge = _FakeBridge();
    final ctrl = AppController(bridge, enablePolling: false);
    await ctrl.initialize();

    bridge.emit(
      InitStateEvent.fromJson({
        'type': 'init_state',
        'platform': 'android',
        'capabilities': {
          'tray': false,
          'window_controls': false,
          'windows_startup': false,
          'service_repair': false,
          'auto_install_update': false,
          'dynamic_system_accent': true,
        },
        'game_catalog_meta': {
          'source': 'bundled',
          'revision': 1,
          'updated_at': '2026-12-25',
        },
        'is_logged_in': true,
        'account': 'user@proton.me',
        'ui_theme': 'teal',
        'animations_enabled': false,
        'servers': [
          {
            'name': 'SG-FREE#1',
            'country': 'SG',
            'city': 'Singapore',
            'load': 20,
            'status': 1,
            'domain': 'sg.protonvpn.net',
            'entry_ip': '198.51.100.1',
            'exit_ip': '198.51.100.1',
            'x25519_public_key': 'pub',
            'ping_ms': 35,
          },
        ],
        'game_catalog': [
          {
            'id': 'pubg-mobile',
            'display_name': 'PUBG Mobile',
            'platforms': ['mobile'],
            'icon_url': null,
            'servers': [
              {
                'id': 'pubgm-sg',
                'display_name': 'Singapore',
                'region': 'asia',
                'probe_host': 'dynamodb.ap-southeast-1.amazonaws.com',
                'probe_port': 80,
                'protocol': 'http_keep_alive',
                'latitude': 1.35,
                'longitude': 103.82,
              },
            ],
          },
        ],
      }),
    );
    await tester.pump();

    await tester.pumpWidget(
      MaterialApp(
        theme: buildFreetonTheme(FreetonThemeMode.teal, animationsEnabled: false),
        home: GameModeScreen(controller: ctrl, embeddedInTab: true),
      ),
    );
    await tester.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 50)));
    await tester.pump();

    expect(find.text('PUBG Mobile'), findsOneWidget);
    expect(find.text('Danh mục Mặc định • rev 1'), findsOneWidget);
    // Fallback icon rendered when no bundled PNG exists for pubg-mobile.
    expect(find.byIcon(Icons.sports_esports_rounded), findsOneWidget);

    await tester.tap(find.byTooltip('Làm mới danh mục game'));
    await tester.pump();
    expect(
      bridge.sent.any((c) => c['type'] == 'refresh_game_catalog' && c['force'] == true),
      isTrue,
    );

    bridge.emit(
      GameCatalogUpdatedEvent.fromJson({
        'type': 'game_catalog_updated',
        'meta': {'source': 'remote', 'revision': 2, 'updated_at': '2026-12-26'},
        'notice': 'Đã cập nhật danh mục game (rev 2).',
        'game_catalog': [
          {
            'id': 'mobile-legends',
            'display_name': 'Mobile Legends',
            'platforms': ['mobile'],
            'servers': [
              {
                'id': 'mlbb-sg',
                'display_name': 'Singapore',
                'region': 'asia',
                'probe_host': 'dynamodb.ap-southeast-1.amazonaws.com',
                'probe_port': 80,
                'protocol': 'http_keep_alive',
                'latitude': 1.35,
                'longitude': 103.82,
              },
            ],
          },
        ],
      }),
    );
    await tester.pump();

    expect(find.text('Mobile Legends'), findsOneWidget);
    expect(find.text('PUBG Mobile'), findsNothing);
    expect(find.text('Danh mục Trực tuyến • rev 2'), findsOneWidget);
    expect(ctrl.selectedGameId, 'mobile-legends');

    await tester.runAsync(ctrl.disposeController);
    await tester.pumpWidget(const SizedBox.shrink());
  });

  testWidgets('GameModeScreen platform filter defaults to device, enforces >=1 ticked, ORs both, and renders platform icon badges',
      (tester) async {
    final bridge = _FakeBridge();
    final ctrl = AppController(bridge, enablePolling: false);
    await ctrl.initialize();

    bridge.emit(
      InitStateEvent.fromJson({
        'type': 'init_state',
        'platform': 'android',
        'capabilities': {
          'tray': false,
          'window_controls': false,
          'windows_startup': false,
          'service_repair': false,
          'auto_install_update': false,
          'dynamic_system_accent': true,
        },
        'is_logged_in': true,
        'account': 'user@proton.me',
        'ui_theme': 'teal',
        'animations_enabled': false,
        'servers': [],
        'game_catalog': [
          {
            'id': 'valorant',
            'display_name': 'VALORANT',
            'platforms': ['pc'],
            'servers': [
              {
                'id': 'ap-sg',
                'display_name': 'Singapore',
                'region': 'asia',
                'probe_host': 'dynamodb.ap-southeast-1.amazonaws.com',
                'probe_port': 80,
                'protocol': 'http_keep_alive',
                'latitude': 1.35,
                'longitude': 103.82,
              },
            ],
          },
          {
            'id': 'roblox',
            'display_name': 'Roblox',
            'platforms': ['pc', 'mobile'],
            'servers': [
              {
                'id': 'rb-sg',
                'display_name': 'Singapore',
                'region': 'asia',
                'probe_host': 'dynamodb.ap-southeast-1.amazonaws.com',
                'probe_port': 80,
                'protocol': 'http_keep_alive',
                'latitude': 1.35,
                'longitude': 103.82,
              },
            ],
          },
          {
            'id': 'minecraft',
            'display_name': 'Minecraft',
            'platforms': ['pc', 'mobile'],
            'servers': [
              {
                'id': 'mc-hypixel',
                'display_name': 'Hypixel',
                'region': 'americas',
                'probe_host': 'mc.hypixel.net',
                'probe_port': 25565,
                'protocol': 'minecraft_slp',
                'latitude': 41.88,
                'longitude': -87.63,
              },
            ],
          },
        ],
      }),
    );
    await tester.pump();

    await tester.pumpWidget(
      MaterialApp(
        theme: buildFreetonTheme(FreetonThemeMode.teal, animationsEnabled: false),
        home: GameModeScreen(controller: ctrl, embeddedInTab: true),
      ),
    );
    await tester.pump();

    // On Android default filter ticks only 'mobile' -> VALORANT hidden, Roblox & Minecraft visible.
    expect(ctrl.activeGamePlatformFilter, {'mobile'});
    expect(find.text('Roblox'), findsOneWidget);
    expect(find.text('Minecraft'), findsOneWidget);
    expect(find.text('VALORANT'), findsNothing);
    // Roblox & Minecraft are cross-platform -> show both monitor & smartphone badges.
    expect(find.byIcon(Icons.desktop_windows_rounded), findsNWidgets(2));
    expect(find.byIcon(Icons.smartphone_rounded), findsNWidgets(2));

    // Guard: cannot untick the last remaining checked platform ('mobile').
    await tester.tap(find.byKey(const Key('game_platform_filter_button')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('game_filter_mobile')));
    await tester.pump();
    expect(ctrl.activeGamePlatformFilter, {'mobile'});

    // Tick 'pc' too -> OR semantics show ALL 3 games including VALORANT.
    await tester.tap(find.byKey(const Key('game_filter_pc')));
    await tester.pump();
    expect(ctrl.activeGamePlatformFilter, {'mobile', 'pc'});
    expect(find.text('VALORANT'), findsOneWidget);
    expect(find.text('Roblox'), findsOneWidget);
    expect(find.text('Minecraft'), findsOneWidget);

    // Untick 'mobile' -> only 'pc' remains active (all 3 support pc).
    await tester.tap(find.byKey(const Key('game_filter_mobile')));
    await tester.pump();
    expect(ctrl.activeGamePlatformFilter, {'pc'});

    await tester.runAsync(ctrl.disposeController);
    await tester.pumpWidget(const SizedBox.shrink());
  });

  testWidgets('Windows GameModeScreen defaults to PC filter, supports OR filter, badges, and all 4 themes',
      (tester) async {
    final bridge = _FakeBridge();
    final ctrl = AppController(bridge, enablePolling: false);
    await ctrl.initialize();

    bridge.emit(
      InitStateEvent.fromJson({
        'type': 'init_state',
        'platform': 'windows',
        'capabilities': {
          'tray': true,
          'window_controls': true,
          'windows_startup': true,
          'service_repair': true,
          'auto_install_update': true,
          'dynamic_system_accent': true,
        },
        'game_catalog_meta': {
          'source': 'remote',
          'revision': 5,
          'updated_at': '2026-12-25',
        },
        'is_logged_in': true,
        'account': 'user@proton.me',
        'ui_theme': 'teal',
        'animations_enabled': false,
        'servers': const [],
        'game_catalog': [
          {
            'id': 'valorant',
            'display_name': 'VALORANT',
            'platforms': ['pc'],
            'icon_url': null,
            'servers': const [],
          },
          {
            'id': 'pubg-mobile',
            'display_name': 'PUBG Mobile',
            'platforms': ['mobile'],
            'icon_url': null,
            'servers': const [],
          },
          {
            'id': 'roblox',
            'display_name': 'Roblox',
            'platforms': ['pc', 'mobile'],
            'icon_url': null,
            'servers': const [],
          },
        ],
      }),
    );
    await tester.pump();

    for (final mode in FreetonThemeMode.values) {
      await tester.pumpWidget(
        MaterialApp(
          theme: buildFreetonTheme(mode, animationsEnabled: false),
          home: GameModeScreen(controller: ctrl),
        ),
      );
      await tester.pump();
      expect(tester.takeException(), isNull);
    }

    // Windows defaults strictly to 'pc': VALORANT & Roblox visible, mobile-only PUBG Mobile hidden.
    expect(ctrl.activeGamePlatformFilter, {'pc'});
    expect(find.text('VALORANT'), findsOneWidget);
    expect(find.text('Roblox'), findsOneWidget);
    expect(find.text('PUBG Mobile'), findsNothing);
    expect(find.byIcon(Icons.desktop_windows_rounded), findsNWidgets(2));
    expect(find.byIcon(Icons.smartphone_rounded), findsOneWidget);

    // Guard: cannot uncheck the last checked platform ('pc').
    await tester.tap(find.byKey(const Key('game_platform_filter_button')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('game_filter_pc')));
    await tester.pump();
    expect(ctrl.activeGamePlatformFilter, {'pc'});

    // Tick 'mobile' -> OR shows all 3 games.
    await tester.tap(find.byKey(const Key('game_filter_mobile')));
    await tester.pump();
    // Dismiss the filter popup so list items are unblocked, then wait for missing asset errorBuilder.
    await tester.tapAt(const Offset(10, 10));
    await tester.pumpAndSettle();
    await tester.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 100)));
    await tester.pump();
    expect(ctrl.activeGamePlatformFilter, {'pc', 'mobile'});
    expect(find.text('PUBG Mobile'), findsOneWidget);
    expect(find.text('VALORANT'), findsOneWidget);
    expect(find.text('Roblox'), findsOneWidget);
    expect(find.byIcon(Icons.sports_esports_rounded), findsOneWidget);

    await tester.runAsync(ctrl.disposeController);
    await tester.pumpWidget(const SizedBox.shrink());
  });
}
