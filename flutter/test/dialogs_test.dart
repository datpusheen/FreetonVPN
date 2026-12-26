import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:freeton_flutter/bridge/bridge_client.dart';
import 'package:freeton_flutter/bridge/models.dart';
import 'package:freeton_flutter/state/app_controller.dart';
import 'package:freeton_flutter/theme/freeton_theme.dart';
import 'package:freeton_flutter/ui/dialogs.dart';

class _DialogTestTransport implements BridgeTransport {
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

Future<AppController> _seeded(_DialogTestTransport t, {bool debugMode = false, bool healthy = true}) async {
  final ctrl = AppController(t, enablePolling: false);
  await ctrl.initialize();
  t.emit(
    InitStateEvent(
      isLoggedIn: true,
      account: 'user@proton.me',
      uiTheme: FreetonThemeMode.teal,
      animationsEnabled: false,
      windowsAccentRgb: null,
      userLocation: const UserLocation(country: 'VN', lat: 21.0, lon: 105.8),
      servers: const [],
      warp: null,
      serviceHealth: ServiceHealth(healthy: healthy, error: healthy ? null : 'Pipe missing'),
      tunnelState: const TunnelState(status: TunnelStatus.disconnected),
      clientConfig: ClientConfigModel(debugMode: debugMode),
    ),
  );
  return ctrl;
}

Widget _host(AppController ctrl, void Function(BuildContext) onTrigger) {
  return MaterialApp(
    theme: buildFreetonTheme(ctrl.themeMode, animationsEnabled: ctrl.animationsEnabled),
    home: Scaffold(
      body: Builder(
        builder: (context) => TextButton(
          onPressed: () => onTrigger(context),
          child: const Text('Open'),
        ),
      ),
    ),
  );
}

void main() {
  testWidgets('About dialog unlocks Dev Mode on 10 version taps and checks updates', (tester) async {
    final t = _DialogTestTransport();
    final ctrl = await _seeded(t);

    await tester.pumpWidget(_host(ctrl, (ctx) => showAboutFreetonDialog(ctx, ctrl)));
    await tester.pump();

    await tester.tap(find.text('Open'));
    await tester.pump();
    expect(find.text('by pishun • v3.4.1'), findsOneWidget);
    expect(find.textContaining('TUYÊN BỐ PHÁP LÝ'), findsOneWidget);

    for (var i = 0; i < 10; i++) {
      await tester.tap(find.byKey(const Key('about_version_tap_target')));
    }
    await tester.pump();
    expect(ctrl.debugMode, isTrue);
    expect(t.sent.any((c) => c['type'] == 'save_settings' && c['debug_mode'] == true), isTrue);

    await tester.tap(find.text('Kiểm tra bản mới'));
    await tester.pump();
    expect(t.sent.any((c) => c['type'] == 'check_update'), isTrue);

    await tester.runAsync(ctrl.disposeController);
  });

  testWidgets('Service repair dialog triggers repair_service and reflects recovery', (tester) async {
    final t = _DialogTestTransport();
    final ctrl = await _seeded(t, healthy: false);

    await tester.pumpWidget(_host(ctrl, (ctx) => showServiceRepairDialog(ctx, ctrl)));
    await tester.pump();
    await tester.tap(find.text('Open'));
    await tester.pump();

    expect(find.text('Sửa dịch vụ FreetonVPNService'), findsOneWidget);
    await tester.tap(find.text('Sửa dịch vụ (UAC)'));
    await tester.pump();
    expect(t.sent.any((c) => c['type'] == 'repair_service'), isTrue);

    t.emit(const ServiceRepairStatusEvent(phase: ServiceRepairPhase.succeeded));
    await tester.pump();
    expect(find.textContaining('đã sẵn sàng hoạt động'), findsOneWidget);

    await tester.runAsync(ctrl.disposeController);
  });

  testWidgets('Update dialog triggers download_update and shows progress', (tester) async {
    final t = _DialogTestTransport();
    final ctrl = await _seeded(t);
    t.emit(
      const UpdateCheckResultEvent(
        manual: true,
        available: true,
        message: 'Có bản mới: v4.0.0',
        info: UpdateInfoModel(
          version: '4.0.0',
          releaseDate: '2026-12-10',
          title: 'Flutter M3 Release',
          changelog: ['Full parity'],
          downloadUrl: 'https://example.com/setup.exe',
          fileSizeBytes: 10485760,
          sha256: '0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef',
          mandatory: false,
          minSupportedVersion: '3.0.0',
        ),
      ),
    );

    await tester.pumpWidget(_host(ctrl, (ctx) => showUpdateDialog(ctx, ctrl)));
    await tester.pump();
    await tester.tap(find.text('Open'));
    await tester.pump();

    expect(find.text('Có bản cập nhật mới'), findsOneWidget);
    expect(find.textContaining('Full parity'), findsOneWidget);
    await tester.tap(find.text('Cập nhật ngay'));
    await tester.pump();
    expect(t.sent.any((c) => c['type'] == 'download_update'), isTrue);

    await tester.runAsync(ctrl.disposeController);
  });

  testWidgets('Android update dialog displays SHA-256 and opens release URL', (tester) async {
    final t = _DialogTestTransport();
    final ctrl = AppController(t, enablePolling: false);
    await ctrl.initialize();
    const sha = '0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef';
    t.emit(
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
      }),
    );
    t.emit(
      const UpdateCheckResultEvent(
        manual: true,
        available: true,
        message: 'Có bản Android mới',
        info: UpdateInfoModel(
          version: '3.5.0',
          releaseDate: '2026-12-26',
          title: 'Android Release',
          changelog: ['Bug fixes'],
          downloadUrl: 'https://example.com/app.apk',
          fileSizeBytes: 65000000,
          sha256: sha,
          mandatory: false,
          minSupportedVersion: '3.4.0',
        ),
      ),
    );

    await tester.pumpWidget(_host(ctrl, (ctx) => showUpdateDialog(ctx, ctrl)));
    await tester.pump();
    await tester.tap(find.text('Open'));
    await tester.pump();

    expect(find.text('MÃ XÁC THỰC SHA-256'), findsOneWidget);
    expect(find.text(sha), findsOneWidget);
    expect(find.text('Tải bản mới'), findsOneWidget);
    await tester.tap(find.text('Tải bản mới'));
    await tester.pump();
    expect(t.sent.any((c) => c['type'] == 'open_url'), isTrue);

    await tester.runAsync(ctrl.disposeController);
  });

  testWidgets('Android in-app update dialog dispatches download_update and normalizes progress',
      (tester) async {
    final t = _DialogTestTransport();
    final ctrl = AppController(t, enablePolling: false);
    await ctrl.initialize();
    const sha = '0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef';
    t.emit(
      InitStateEvent.fromJson({
        'type': 'init_state',
        'platform': 'android',
        'capabilities': {
          'tray': false,
          'window_controls': false,
          'windows_startup': false,
          'service_repair': false,
          'auto_install_update': true,
          'dynamic_system_accent': true,
        },
        'is_logged_in': true,
        'account': 'user@proton.me',
        'ui_theme': 'teal',
        'animations_enabled': false,
      }),
    );
    await tester.pump();
    t.emit(
      const UpdateCheckResultEvent(
        manual: true,
        available: true,
        message: 'Có bản Android mới',
        info: UpdateInfoModel(
          version: '3.5.0',
          releaseDate: '2026-12-26',
          title: 'Android Release',
          changelog: ['In-app APK update'],
          downloadUrl: 'https://github.com/datpusheen/FreetonVPN/releases/download/v3.5.0/FreetonVPN-android-release.apk',
          fileSizeBytes: 60 * 1024 * 1024,
          sha256: sha,
          mandatory: false,
          minSupportedVersion: '3.4.0',
        ),
      ),
    );

    await tester.pumpWidget(_host(ctrl, (ctx) => showUpdateDialog(ctx, ctrl)));
    await tester.pump();
    await tester.tap(find.text('Open'));
    await tester.pump();

    expect(find.text('Cập nhật ngay'), findsOneWidget);
    await tester.tap(find.text('Cập nhật ngay'));
    await tester.pump();
    expect(t.sent.any((c) => c['type'] == 'download_update'), isTrue);

    t.emit(
      const UpdateDownloadProgressEvent(
        downloadedBytes: 30 * 1024 * 1024,
        totalBytes: 60 * 1024 * 1024,
        progress: 50.0,
      ),
    );
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 350));

    final LinearProgressIndicator indicator = tester.widget(find.byType(LinearProgressIndicator));
    expect(indicator.value, closeTo(0.5, 0.01));
    expect(find.textContaining('50%'), findsOneWidget);

    await tester.runAsync(ctrl.disposeController);
  });
}
