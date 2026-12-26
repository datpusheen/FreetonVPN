import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:freeton_flutter/bridge/bridge_client.dart';
import 'package:freeton_flutter/bridge/models.dart';
import 'package:freeton_flutter/state/app_controller.dart';
import 'package:freeton_flutter/theme/freeton_theme.dart';

class FakeBridgeTransport implements BridgeTransport {
  final _ctrl = StreamController<BridgeEvent>.broadcast();
  final List<Map<String, dynamic>> sentCommands = [];

  @override
  Stream<BridgeEvent> get events => _ctrl.stream;

  @override
  Future<void> start() async {}

  @override
  Future<void> restart() async {}

  @override
  Future<void> send(Map<String, dynamic> command) async {
    sentCommands.add(command);
  }

  void emit(BridgeEvent event) {
    _ctrl.add(event);
  }

  @override
  Future<void> dispose() async {
    await _ctrl.close();
  }
}

void main() {
  test('initState restores logged-in Proton state or WARP-only state into Home', () async {
    final transport = FakeBridgeTransport();
    final ctrl = AppController(transport, enablePolling: false);
    await ctrl.initialize();

    expect(transport.sentCommands.first['type'], 'init');

    transport.emit(
      InitStateEvent(
        isLoggedIn: false,
        account: null,
        uiTheme: FreetonThemeMode.purple,
        animationsEnabled: true,
        windowsAccentRgb: const [10, 20, 30],
        userLocation: const UserLocation(country: 'VN', lat: 21.0, lon: 105.8),
        servers: const [
          ServerNode(
            name: 'Cloudflare WARP (SIN)',
            country: 'SG',
            domain: 'engage.cloudflareclient.com',
            entryIp: '162.159.192.1',
            x25519PublicKey: 'warp_pub',
          ),
        ],
        warp: const WarpSummary(
          displayBrand: 'Cloudflare WARP',
          isWarpPlus: false,
          accountId: 'w1',
          colo: 'SIN',
          country: 'SG',
          city: 'Singapore',
          pingMs: 14.0,
        ),
        serviceHealth: const ServiceHealth(healthy: true, error: null),
        tunnelState: const TunnelState(status: TunnelStatus.disconnected),
      ),
    );
    await Future<void>.delayed(Duration.zero);

    expect(ctrl.canEnterHome, isTrue);
    expect(ctrl.themeMode, FreetonThemeMode.purple);
    expect(ctrl.servers, hasLength(1));
    await ctrl.disposeController();
  });

  test('2FA login flow stores pendingSessionId and completes on second submit', () async {
    final transport = FakeBridgeTransport();
    final ctrl = AppController(transport, enablePolling: false);
    await ctrl.initialize();

    await ctrl.login('user@proton.me', 'pw', '');
    expect(transport.sentCommands.last['type'], 'srp_login');
    expect(transport.sentCommands.last['pending_session_id'], isNull);

    transport.emit(
      const LoginNeedsTwoFactorEvent(
        account: 'user@proton.me',
        pendingSessionId: '2fa-1',
      ),
    );
    await Future<void>.delayed(Duration.zero);
    expect(ctrl.needsTwoFactor, isTrue);

    await ctrl.login('user@proton.me', 'pw', '123456');
    expect(transport.sentCommands.last['pending_session_id'], '2fa-1');
    expect(transport.sentCommands.last['two_factor'], '123456');

    transport.emit(const LoginSuccessEvent(account: 'user@proton.me'));
    await Future<void>.delayed(Duration.zero);
    expect(ctrl.isLoggedIn, isTrue);
    expect(ctrl.needsTwoFactor, isFalse);
    expect(ctrl.activeAccount, 'user@proton.me');
    await ctrl.disposeController();
  });

  test('setThemeMode updates themeMode immediately and sends update_ui_prefs', () async {
    final transport = FakeBridgeTransport();
    final ctrl = AppController(transport, enablePolling: false);
    await ctrl.initialize();

    await ctrl.setThemeMode(FreetonThemeMode.oled);
    expect(ctrl.themeMode, FreetonThemeMode.oled);
    expect(transport.sentCommands.last, {
      'type': 'update_ui_prefs',
      'ui_theme': 'oled',
    });
    await ctrl.disposeController();
  });

  test('connected tunnel ticks sessionDuration every second', () async {
    final transport = FakeBridgeTransport();
    final nowUnix = DateTime.now().millisecondsSinceEpoch ~/ 1000 - 5;
    final ctrl = AppController(transport, enablePolling: false);
    await ctrl.initialize();

    transport.emit(
      TunnelStateEvent(
        TunnelState(
          status: TunnelStatus.connected,
          activeTunnel: ActiveTunnelInfo(
            serverName: 'SG-FREE#1',
            country: 'SG',
            entryIp: '1.2.3.4',
            x25519Pubkey: 'pub',
            address: '10.2.0.2/32',
            dns: '10.2.0.1',
            port: 51820,
            connectedAtUnix: nowUnix,
          ),
        ),
      ),
    );
    await Future<void>.delayed(Duration.zero);
    final initialSec = ctrl.sessionDuration.inSeconds;
    expect(initialSec, greaterThanOrEqualTo(5));

    await Future<void>.delayed(const Duration(milliseconds: 1150));
    expect(ctrl.sessionDuration.inSeconds, greaterThanOrEqualTo(initialSec + 1));
    await ctrl.disposeController();
  });

  test('BridgeErrorEvent resets busy flags and surfaces lastErrorMessage', () async {
    final transport = FakeBridgeTransport();
    final ctrl = AppController(transport, enablePolling: false);
    await ctrl.initialize();

    await ctrl.scanServers();
    expect(ctrl.isScanning, isTrue);

    transport.emit(const BridgeErrorEvent(command: 'process', message: 'bridge crashed'));
    await Future<void>.delayed(Duration.zero);

    expect(ctrl.isScanning, isFalse);
    expect(ctrl.lastErrorMessage, 'bridge crashed');
    expect(ctrl.lastErrorCommand, 'process');
    await ctrl.disposeController();
  });

  test('WarpUpdatedEvent with error preserves existing warp profile', () async {
    final transport = FakeBridgeTransport();
    final ctrl = AppController(transport, enablePolling: false);
    await ctrl.initialize();
    transport.emit(
      const InitStateEvent(
        isLoggedIn: false,
        account: null,
        uiTheme: FreetonThemeMode.teal,
        animationsEnabled: true,
        windowsAccentRgb: null,
        userLocation: UserLocation(country: 'VN', lat: 21.0, lon: 105.8),
        servers: [],
        warp: WarpSummary(displayBrand: 'Cloudflare WARP', isWarpPlus: false, accountId: 'w1'),
        serviceHealth: ServiceHealth(healthy: true),
        tunnelState: TunnelState(status: TunnelStatus.disconnected),
      ),
    );
    await Future<void>.delayed(Duration.zero);

    transport.emit(const WarpUpdatedEvent(warp: null, serverNode: null, error: 'network error'));
    await Future<void>.delayed(Duration.zero);

    expect(ctrl.warp?.accountId, 'w1');
    expect(ctrl.lastErrorMessage, 'network error');
    await ctrl.disposeController();
  });

  test('refreshStatus skipped while connecting or disconnecting and ScanNeedsLogin clears isLoggedIn with WARP', () async {
    final transport = FakeBridgeTransport();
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
        servers: [ServerNode(name: 'SG-1', country: 'SG')],
        warp: WarpSummary(displayBrand: 'Cloudflare WARP', isWarpPlus: false, accountId: 'w1'),
        serviceHealth: ServiceHealth(healthy: true),
        tunnelState: TunnelState(status: TunnelStatus.disconnected),
      ),
    );
    await Future<void>.delayed(Duration.zero);

    await ctrl.toggleVpn();
    expect(ctrl.tunnelState.isConnecting, isTrue);
    final countBefore = transport.sentCommands.length;
    await ctrl.refreshStatus();
    expect(transport.sentCommands.length, countBefore);

    transport.emit(const ScanNeedsLoginEvent(message: 'expired'));
    await Future<void>.delayed(Duration.zero);
    expect(ctrl.isLoggedIn, isFalse);
    expect(ctrl.activeAccount, isNull);
    await ctrl.disposeController();
  });

  test('toggleVpn sends disconnect while connecting and save_settings error sets settingsNotice', () async {
    final transport = FakeBridgeTransport();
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
        servers: [ServerNode(name: 'Cloudflare WARP', country: 'SG', domain: 'engage.cloudflareclient.com')],
        warp: WarpSummary(displayBrand: 'Cloudflare WARP', isWarpPlus: false, accountId: 'w1'),
        serviceHealth: ServiceHealth(healthy: true),
        tunnelState: TunnelState(status: TunnelStatus.disconnected),
      ),
    );
    await Future<void>.delayed(Duration.zero);

    await ctrl.toggleVpn();
    expect(ctrl.tunnelState.isConnecting, isTrue);

    await ctrl.toggleVpn();
    expect(transport.sentCommands.any((c) => c['type'] == 'disconnect'), isTrue);
    expect(ctrl.tunnelState.status, TunnelStatus.disconnecting);

    await ctrl.saveSettings(ctrl.clientConfig);
    expect(ctrl.settingsSaving, isTrue);
    transport.emit(const BridgeErrorEvent(command: 'save_settings', message: 'Port không hợp lệ'));
    await Future<void>.delayed(Duration.zero);
    expect(ctrl.settingsSaving, isFalse);
    expect(ctrl.settingsNoticeIsError, isTrue);
    expect(ctrl.settingsNotice, 'Port không hợp lệ');
    expect(ctrl.lastErrorMessage, isNull);
    expect(ctrl.tunnelState.isDisconnecting, isTrue);

    // Unrelated connect error while saving settings must NOT clear settingsSaving.
    await ctrl.saveSettings(ctrl.clientConfig);
    expect(ctrl.settingsSaving, isTrue);
    ctrl.clearSettingsNotice();
    transport.emit(const BridgeErrorEvent(command: 'connect', message: 'Connect thất bại'));
    await Future<void>.delayed(Duration.zero);
    expect(ctrl.settingsSaving, isTrue);
    expect(ctrl.settingsNoticeIsError, isFalse);

    // Transport/process error while saving settings clears settingsSaving and marks error.
    transport.emit(const BridgeErrorEvent(command: 'process', message: 'Bridge stopped'));
    await Future<void>.delayed(Duration.zero);
    expect(ctrl.settingsSaving, isFalse);
    expect(ctrl.settingsNoticeIsError, isTrue);
    expect(ctrl.settingsNotice, 'Bridge stopped');

    await ctrl.disposeController();
  });

  test('InitStateEvent flags stale Windows bridge missing game_catalog_meta and platforms, clears on fresh bridge', () async {
    final transport = FakeBridgeTransport();
    final ctrl = AppController(transport, enablePolling: false);
    await ctrl.initialize();

    transport.emit(
      const InitStateEvent(
        platform: 'windows',
        isLoggedIn: true,
        account: 'u@proton.me',
        uiTheme: FreetonThemeMode.teal,
        animationsEnabled: false,
        windowsAccentRgb: null,
        userLocation: UserLocation(country: 'VN', lat: 21.0, lon: 105.8),
        servers: [],
        warp: null,
        serviceHealth: ServiceHealth(healthy: true),
        tunnelState: TunnelState(status: TunnelStatus.disconnected),
        gameCatalogMeta: null,
        gameCatalog: [
          GameProfileModel(
            id: 'valorant',
            displayName: 'VALORANT',
            servers: [],
            platforms: [],
          ),
        ],
      ),
    );
    await Future<void>.delayed(Duration.zero);
    expect(ctrl.gameCatalogNotice, isNotNull);
    expect(ctrl.gameCatalogNotice, contains('freeton-bridge.exe'));

    transport.emit(
      const InitStateEvent(
        platform: 'windows',
        isLoggedIn: true,
        account: 'u@proton.me',
        uiTheme: FreetonThemeMode.teal,
        animationsEnabled: false,
        windowsAccentRgb: null,
        userLocation: UserLocation(country: 'VN', lat: 21.0, lon: 105.8),
        servers: [],
        warp: null,
        serviceHealth: ServiceHealth(healthy: true),
        tunnelState: TunnelState(status: TunnelStatus.disconnected),
        gameCatalogMeta: GameCatalogMetaModel(
          source: 'bundled',
          revision: 1,
          updatedAt: '2026-12-25',
        ),
        gameCatalog: [
          GameProfileModel(
            id: 'valorant',
            displayName: 'VALORANT',
            servers: [],
            platforms: ['pc'],
          ),
        ],
      ),
    );
    await Future<void>.delayed(Duration.zero);
    expect(ctrl.gameCatalogNotice, isNull);

    await ctrl.disposeController();
  });
}
