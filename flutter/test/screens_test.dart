import 'dart:async';

import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:freeton_flutter/bridge/bridge_client.dart';
import 'package:freeton_flutter/bridge/models.dart';
import 'package:freeton_flutter/state/app_controller.dart';
import 'package:freeton_flutter/theme/freeton_theme.dart';
import 'package:freeton_flutter/ui/accounts_sheet.dart';
import 'package:freeton_flutter/ui/app_shell.dart';
import 'package:freeton_flutter/ui/login_screen.dart';
import 'package:freeton_flutter/ui/motion.dart';
import 'package:freeton_flutter/ui/server_drawer_screen.dart';
import 'package:freeton_flutter/ui/settings_sheet.dart';

class _ScreenTestTransport implements BridgeTransport {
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

Future<AppController> _seededController(
  _ScreenTestTransport t, {
  bool loggedIn = true,
  WarpSummary? warp,
  bool animations = false,
}) async {
  final ctrl = AppController(t, enablePolling: false);
  await ctrl.initialize();
  t.emit(
    InitStateEvent(
      isLoggedIn: loggedIn,
      account: loggedIn ? 'user@proton.me' : null,
      uiTheme: FreetonThemeMode.teal,
      animationsEnabled: animations,
      windowsAccentRgb: null,
      userLocation: const UserLocation(country: 'VN', lat: 21.0, lon: 105.8),
      servers: const [
        ServerNode(name: 'SG-FREE#1', country: 'SG', city: 'Singapore', load: 30, pingMs: 25),
        ServerNode(name: 'JP-FREE#2', country: 'JP', city: 'Tokyo', load: 45, pingMs: 55),
        ServerNode(name: 'US-FREE#9', country: 'US', city: 'New York', load: 20, pingMs: 185),
        ServerNode(name: 'HK-FREE#4', country: 'HK', city: 'Hong Kong', load: 15, pingMs: 35),
        ServerNode(name: 'DE-FREE#5', country: 'DE', city: 'Frankfurt', load: 35, pingMs: 160),
        ServerNode(name: 'FR-FREE#6', country: 'FR', city: 'Paris', load: 40, pingMs: 170),
        ServerNode(name: 'NL-FREE#7', country: 'NL', city: 'Amsterdam', load: 50, pingMs: 175),
        ServerNode(name: 'RO-FREE#8', country: 'RO', city: 'Bucharest', load: 22, pingMs: 195),
      ],
      warp: warp,
      serviceHealth: const ServiceHealth(healthy: true),
      tunnelState: const TunnelState(status: TunnelStatus.disconnected),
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
  testWidgets('ServerDrawerScreen filters by search, FilterChip, sort mode and connects on tap', (tester) async {
    final t = _ScreenTestTransport();
    final ctrl = await _seededController(t);

    await tester.pumpWidget(_wrap(ServerDrawerScreen(controller: ctrl), ctrl));
    await tester.pump();

    expect(find.text('SG-FREE#1'), findsOneWidget);
    expect(find.text('JP-FREE#2'), findsOneWidget);
    expect(find.widgetWithText(FilterChip, 'Hồng Kông'), findsOneWidget);

    // Verify mouse-wheel scroll moves the horizontal country filter bar.
    final listFinder = find.descendant(
      of: find.byKey(const Key('drawer_country_wheel_area')),
      matching: find.byType(ListView),
    );
    final chipScrollCtrl = tester.widget<ListView>(listFinder).controller!;
    expect(chipScrollCtrl.offset, 0.0);
    final pointer = TestPointer(1, PointerDeviceKind.mouse);
    final center = tester.getCenter(find.byKey(const Key('drawer_country_wheel_area')));
    await tester.sendEventToBinding(pointer.hover(center));
    await tester.sendEventToBinding(pointer.scroll(const Offset(0, 140)));
    await tester.pump();
    expect(chipScrollCtrl.offset, greaterThan(0.0));

    // Verify pill sort menu works cleanly.
    await tester.tap(find.byKey(const Key('drawer_sort_button')));
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(MenuItemButton, 'Ping'));
    await tester.pumpAndSettle();
    expect(find.text('Ping'), findsWidgets);

    await tester.tap(find.widgetWithText(FilterChip, 'Nhật Bản'));
    await tester.pump();
    expect(find.text('JP-FREE#2'), findsOneWidget);
    expect(find.text('SG-FREE#1'), findsNothing);

    await tester.sendEventToBinding(pointer.scroll(const Offset(0, -200)));
    await tester.pump();
    await tester.tap(find.widgetWithText(FilterChip, 'Tất cả'));
    await tester.pump();
    await tester.enterText(find.byType(TextField), 'New York');
    await tester.pump();
    expect(find.text('US-FREE#9'), findsOneWidget);
    expect(find.text('JP-FREE#2'), findsNothing);

    await tester.tap(find.text('US-FREE#9'));
    await tester.pump();
    expect(t.sent.any((c) => c['type'] == 'connect' && (c['server'] as Map)['name'] == 'US-FREE#9'), isTrue);
    await tester.runAsync(ctrl.disposeController);
  });

  testWidgets('LoginScreen submits credentials, handles 2FA, CAPTCHA banner, and WARP back button', (tester) async {
    final t = _ScreenTestTransport();
    final ctrl = await _seededController(
      t,
      loggedIn: false,
      warp: const WarpSummary(
        displayBrand: 'Cloudflare WARP',
        isWarpPlus: false,
        accountId: 'w1',
      ),
    );
    ctrl.openLoginFromAccounts();

    await tester.pumpWidget(_wrap(LoginScreen(controller: ctrl), ctrl));
    await tester.pump();

    expect(find.text('Quay lại'), findsOneWidget);
    await tester.enterText(find.byKey(const Key('login_email_field')), 'a@proton.me');
    await tester.enterText(find.byKey(const Key('login_password_field')), 'pw');
    await tester.tap(find.widgetWithText(FilledButton, 'Đăng nhập'));
    await tester.pump();
    expect(t.sent.any((c) => c['type'] == 'srp_login'), isTrue);

    t.emit(const LoginNeedsTwoFactorEvent(account: 'a@proton.me', pendingSessionId: '2fa-9'));
    await tester.pump();
    expect(find.byKey(const Key('login_2fa_field')), findsOneWidget);

    t.emit(const LoginCaptchaRequiredEvent(message: 'Hãy mở bản cũ đăng nhập 1 lần'));
    await tester.pump();
    expect(find.textContaining('Hãy mở bản cũ đăng nhập 1 lần'), findsOneWidget);

    await tester.tap(find.text('Quay lại'));
    await tester.pump();
    expect(ctrl.showBackOnLogin, isFalse);
    await tester.runAsync(ctrl.disposeController);
  });

  testWidgets('SettingsSheet switches 4 theme presets live and toggles animations', (tester) async {
    final t = _ScreenTestTransport();
    final ctrl = await _seededController(t);

    await tester.pumpWidget(_wrap(SettingsSheet(controller: ctrl), ctrl));
    await tester.pump();

    await tester.tap(find.widgetWithText(ChoiceChip, 'OLED'));
    await tester.pump();
    expect(ctrl.themeMode, FreetonThemeMode.oled);
    expect(t.sent.any((c) => c['type'] == 'update_ui_prefs' && c['ui_theme'] == 'oled'), isTrue);

    await tester.tap(find.text('Hiệu ứng chuyển động (Animations)'));
    await tester.pump();
    expect(ctrl.animationsEnabled, isTrue);
    expect(
      t.sent.any((c) => c['type'] == 'update_ui_prefs' && c['animations_enabled'] == true),
      isTrue,
    );

    final lanTile = find.text('Cho phép truy cập mạng LAN nội bộ');
    await tester.scrollUntilVisible(
      lanTile,
      200.0,
      scrollable: find.byType(Scrollable).first,
    );
    await tester.pump();
    await tester.tap(lanTile);
    await tester.pump();
    await tester.tap(find.widgetWithText(FilledButton, 'Lưu & Áp dụng'));
    await tester.pump();
    expect(
      t.sent.any((c) => c['type'] == 'save_settings' && c['allow_lan_access'] == true),
      isTrue,
    );
    await tester.runAsync(ctrl.disposeController);
  });

  testWidgets('AccountsSheet triggers Proton logout confirm, WARP register/import/delete', (tester) async {
    final t = _ScreenTestTransport();
    final ctrl = await _seededController(t);

    await tester.pumpWidget(_wrap(AccountsSheet(controller: ctrl), ctrl));
    await tester.pump();

    expect(find.text('user@proton.me'), findsOneWidget);
    await tester.tap(find.widgetWithText(OutlinedButton, 'Nhập .conf'));
    await tester.pump();
    expect(t.sent.any((c) => c['type'] == 'import_warp_conf'), isTrue);
    t.emit(const WarpUpdatedEvent(warp: null, serverNode: null, error: null));
    await tester.pump();

    await tester.tap(find.widgetWithText(FilledButton, 'Kích hoạt tự động'));
    await tester.pump();
    expect(t.sent.any((c) => c['type'] == 'warp_register'), isTrue);

    t.emit(
      const WarpUpdatedEvent(
        warp: WarpSummary(
          displayBrand: 'Cloudflare WARP',
          isWarpPlus: false,
          accountId: 'w1',
          colo: 'SIN',
          pingMs: 12,
        ),
        serverNode: ServerNode(
          name: 'Cloudflare WARP (SIN)',
          country: 'SG',
          domain: 'engage.cloudflareclient.com',
          pingMs: 12,
        ),
        error: null,
      ),
    );
    await tester.pump();
    expect(find.widgetWithText(OutlinedButton, 'Xóa'), findsOneWidget);

    await tester.tap(find.widgetWithText(OutlinedButton, 'Xóa'));
    await tester.pump();
    expect(t.sent.any((c) => c['type'] == 'warp_delete'), isTrue);

    await tester.tap(find.widgetWithText(OutlinedButton, 'Đăng xuất'));
    await tester.pump();
    expect(find.textContaining('Bạn có muốn đăng xuất'), findsOneWidget);
    await tester.tap(find.widgetWithText(FilledButton, 'Đăng xuất'));
    await tester.pump();
    expect(t.sent.any((c) => c['type'] == 'logout'), isTrue);
    await tester.runAsync(ctrl.disposeController);
  });

  testWidgets('LoginScreen allows resetting 2FA state and AppShell displays and restarts on bridge error', (tester) async {
    final t = _ScreenTestTransport();
    final ctrl = await _seededController(t, loggedIn: false);

    await tester.pumpWidget(_wrap(AppShell(controller: ctrl), ctrl));
    await tester.pump();

    t.emit(const LoginNeedsTwoFactorEvent(account: 'a@proton.me', pendingSessionId: '2fa-1'));
    await tester.pump();
    await tester.pump();
    final resetBtn = find.text('Đổi tài khoản / Nhập lại');
    expect(resetBtn, findsOneWidget);
    await tester.ensureVisible(resetBtn);
    await tester.tap(resetBtn);
    await tester.pump();
    expect(ctrl.needsTwoFactor, isFalse);

    t.emit(const BridgeErrorEvent(command: 'process', message: 'Cầu nối bị dừng'));
    await tester.pump();
    await tester.pump();
    expect(find.textContaining('Cầu nối bị dừng'), findsOneWidget);
    expect(find.text('Khởi động lại'), findsOneWidget);
    await tester.tap(find.text('Khởi động lại'));
    await tester.pump();
    expect(t.sent.where((c) => c['type'] == 'init').length, greaterThanOrEqualTo(2));
    await tester.runAsync(ctrl.disposeController);
  });

  testWidgets('AppShell renders detailed scan progress text and determinate progress bar', (tester) async {
    final t = _ScreenTestTransport();
    final ctrl = await _seededController(t);

    await tester.pumpWidget(_wrap(AppShell(controller: ctrl), ctrl));
    await tester.pump();

    t.emit(
      const ScanProgressEvent(
        text: '● Đang đo ping: 12/60 máy chủ (20%)...',
        progress: 0.2,
      ),
    );
    await tester.pump();
    await tester.pump();

    expect(find.byKey(const Key('scan_progress_label')), findsOneWidget);
    expect(find.text('● Đang đo ping: 12/60 máy chủ (20%)...'), findsOneWidget);
    final bar = tester.widget<LinearProgressIndicator>(
      find.byKey(const Key('scan_progress_bar')),
    );
    expect(bar.value, closeTo(0.2, 0.001));

    t.emit(
      const ScanCompleteEvent(
        servers: [
          ServerNode(name: 'SG-FREE#1', country: 'SG', city: 'Singapore', load: 30, pingMs: 25),
        ],
        userLocation: null,
        fromCache: false,
        warning: null,
      ),
    );
    await tester.pump();
    await tester.pump();
    expect(find.byKey(const Key('scan_progress_label')), findsNothing);

    await tester.runAsync(ctrl.disposeController);
  });

  testWidgets('AppShell scan progress bar glides between updates when animations are on', (tester) async {
    final t = _ScreenTestTransport();
    final ctrl = await _seededController(t, animations: true);

    await tester.pumpWidget(_wrap(AppShell(controller: ctrl), ctrl));
    await tester.pump();
    expect(ctrl.animationsEnabled, isTrue);

    double? barValue() => tester
        .widget<LinearProgressIndicator>(find.byKey(const Key('scan_progress_bar')))
        .value;

    t.emit(const ScanProgressEvent(text: '● Đang đo ping: 12/60 máy chủ (20%)...', progress: 0.2));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 400));
    expect(barValue(), closeTo(0.2, 0.001));

    t.emit(const ScanProgressEvent(text: '● Đang đo ping: 36/60 máy chủ (60%)...', progress: 0.6));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 50));
    final mid = barValue()!;
    expect(mid, greaterThan(0.2));
    expect(mid, lessThan(0.6));
    await tester.pump(const Duration(milliseconds: 400));
    expect(barValue(), closeTo(0.6, 0.001));

    t.emit(
      const ScanCompleteEvent(
        servers: [
          ServerNode(name: 'SG-FREE#1', country: 'SG', city: 'Singapore', load: 30, pingMs: 25),
        ],
        userLocation: null,
        fromCache: false,
        warning: null,
      ),
    );
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 600));
    expect(find.byKey(const Key('scan_progress_label')), findsNothing);

    // Starting a second scan snaps to the new low progress without gliding backwards.
    t.emit(const ScanProgressEvent(text: '● Đang đo ping: 3/60 máy chủ (5%)...', progress: 0.05));
    await tester.pump();
    await tester.pump();
    expect(barValue(), closeTo(0.05, 0.001));

    await tester.runAsync(ctrl.disposeController);
    await tester.pumpWidget(const SizedBox.shrink());
  });

  testWidgets('AppShell login to home transition with animations does not throw', (tester) async {
    final t = _ScreenTestTransport();
    final ctrl = await _seededController(t, loggedIn: false, animations: true);

    await tester.pumpWidget(_wrap(AppShell(controller: ctrl), ctrl));
    await tester.pump();
    expect(find.byType(LoginScreen), findsOneWidget);
    expect(find.byType(MotionEnter), findsOneWidget);

    for (final logged in [true, false, true]) {
      t.emit(
        InitStateEvent(
          isLoggedIn: logged,
          account: logged ? 'user@proton.me' : null,
          uiTheme: FreetonThemeMode.teal,
          animationsEnabled: true,
          windowsAccentRgb: null,
          userLocation: const UserLocation(country: 'VN', lat: 21.0, lon: 105.8),
          servers: const [
            ServerNode(name: 'SG-FREE#1', country: 'SG', city: 'Singapore', load: 30, pingMs: 25),
          ],
          warp: null,
          serviceHealth: const ServiceHealth(healthy: true),
          tunnelState: const TunnelState(status: TunnelStatus.disconnected),
        ),
      );
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 100));
      expect(tester.takeException(), isNull);
    }

    await tester.pump(const Duration(milliseconds: 450));
    expect(tester.takeException(), isNull);
    expect(find.byType(MotionEnter), findsOneWidget);

    await tester.runAsync(ctrl.disposeController);
    await tester.pumpWidget(const SizedBox.shrink());
  });

  testWidgets('ServerDrawerScreen fades list on filter or sort change but not when searching', (tester) async {
    final t = _ScreenTestTransport();
    final ctrl = await _seededController(t, animations: true);

    await tester.pumpWidget(_wrap(ServerDrawerScreen(controller: ctrl), ctrl));
    await tester.pump();
    await tester.pumpAndSettle();

    final initialKey = tester.widget<MotionEnter>(find.byType(MotionEnter)).key;
    expect(initialKey, isNotNull);

    await tester.enterText(find.byType(TextField), 'SG');
    await tester.pump();
    expect(tester.widget<MotionEnter>(find.byType(MotionEnter)).key, equals(initialKey));

    await tester.tap(find.widgetWithText(FilterChip, 'Nhật Bản'));
    await tester.pump();
    final filteredKey = tester.widget<MotionEnter>(find.byType(MotionEnter)).key;
    expect(filteredKey, isNot(equals(initialKey)));
    await tester.pumpAndSettle();

    // Changing sort mode also triggers list enter transition.
    await tester.tap(find.byKey(const Key('drawer_sort_button')));
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(MenuItemButton, 'Ping'));
    await tester.pumpAndSettle();
    final sortedKey = tester.widget<MotionEnter>(find.byType(MotionEnter)).key;
    expect(sortedKey, isNot(equals(filteredKey)));

    await tester.runAsync(ctrl.disposeController);
    await tester.pumpWidget(const SizedBox.shrink());
  });

  testWidgets('AppShell dismisses error banner with animations enabled without overflow', (tester) async {
    final t = _ScreenTestTransport();
    final ctrl = await _seededController(t, animations: true);

    await tester.pumpWidget(_wrap(AppShell(controller: ctrl), ctrl));
    await tester.pump();

    t.emit(const BridgeErrorEvent(command: 'connect', message: 'Không thể tạo kết nối WireGuard'));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 300));
    expect(find.textContaining('Không thể tạo kết nối WireGuard'), findsOneWidget);

    await tester.tap(find.byTooltip('Đóng thông báo'));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 60));
    expect(tester.takeException(), isNull);

    await tester.pump(const Duration(milliseconds: 350));
    expect(tester.takeException(), isNull);
    expect(find.textContaining('Không thể tạo kết nối WireGuard'), findsNothing);

    await tester.runAsync(ctrl.disposeController);
    await tester.pumpWidget(const SizedBox.shrink());
  });

  testWidgets('SettingsSheet closes back to home with snackbar when Lưu & Áp dụng succeeds', (tester) async {
    final t = _ScreenTestTransport();
    final ctrl = await _seededController(t);

    await tester.pumpWidget(
      MaterialApp(
        theme: buildFreetonTheme(ctrl.themeMode, animationsEnabled: ctrl.animationsEnabled),
        home: Scaffold(
          body: Builder(
            builder: (ctx) => Center(
              child: FilledButton(
                onPressed: () => Navigator.of(ctx).push(
                  MaterialPageRoute<void>(builder: (_) => SettingsSheet(controller: ctrl)),
                ),
                child: const Text('OpenSettings'),
              ),
            ),
          ),
        ),
      ),
    );
    await tester.tap(find.text('OpenSettings'));
    await tester.pumpAndSettle();
    expect(find.byType(SettingsScreen), findsOneWidget);

    await tester.tap(find.widgetWithText(FilledButton, 'Lưu & Áp dụng'));
    await tester.pump();
    t.emit(const SettingsSavedEvent(clientConfig: ClientConfigModel(), startupEnabled: false));
    await tester.pumpAndSettle();

    expect(find.byType(SettingsScreen), findsNothing);
    expect(find.text('OpenSettings'), findsOneWidget);
    expect(find.text('Đã lưu & áp dụng cài đặt!'), findsOneWidget);
    expect(ctrl.settingsNotice, isNull);

    await tester.runAsync(ctrl.disposeController);
  });

  testWidgets('SettingsSheet stays open when save_settings fails or returns warning', (tester) async {
    final t = _ScreenTestTransport();
    final ctrl = await _seededController(t);

    await tester.pumpWidget(
      MaterialApp(
        theme: buildFreetonTheme(ctrl.themeMode, animationsEnabled: ctrl.animationsEnabled),
        home: Scaffold(
          body: Builder(
            builder: (ctx) => Center(
              child: FilledButton(
                onPressed: () => Navigator.of(ctx).push(
                  MaterialPageRoute<void>(builder: (_) => SettingsSheet(controller: ctrl)),
                ),
                child: const Text('OpenSettings'),
              ),
            ),
          ),
        ),
      ),
    );
    await tester.tap(find.text('OpenSettings'));
    await tester.pumpAndSettle();

    await tester.tap(find.widgetWithText(FilledButton, 'Lưu & Áp dụng'));
    await tester.pump();
    t.emit(const BridgeErrorEvent(command: 'save_settings', message: 'Port không hợp lệ'));
    await tester.pumpAndSettle();
    expect(find.byType(SettingsScreen), findsOneWidget);
    expect(find.text('Port không hợp lệ'), findsOneWidget);

    await tester.tap(find.widgetWithText(FilledButton, 'Lưu & Áp dụng'));
    await tester.pump();
    t.emit(
      const SettingsSavedEvent(
        clientConfig: ClientConfigModel(),
        startupEnabled: false,
        warning: 'Không thể ghi Registry',
      ),
    );
    await tester.pumpAndSettle();
    expect(find.byType(SettingsScreen), findsOneWidget);
    expect(find.text('Không thể ghi Registry'), findsOneWidget);

    await tester.runAsync(ctrl.disposeController);
  });

  testWidgets('SettingsSheet DEV MODE toggle saves without closing', (tester) async {
    final t = _ScreenTestTransport();
    final ctrl = await _seededController(t);
    t.emit(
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
        tunnelState: TunnelState(status: TunnelStatus.disconnected),
        clientConfig: ClientConfigModel(debugMode: true),
      ),
    );
    await tester.pump();

    await tester.pumpWidget(
      MaterialApp(
        theme: buildFreetonTheme(ctrl.themeMode, animationsEnabled: ctrl.animationsEnabled),
        home: Scaffold(
          body: Builder(
            builder: (ctx) => Center(
              child: FilledButton(
                onPressed: () => Navigator.of(ctx).push(
                  MaterialPageRoute<void>(builder: (_) => SettingsSheet(controller: ctrl)),
                ),
                child: const Text('OpenSettings'),
              ),
            ),
          ),
        ),
      ),
    );
    await tester.tap(find.text('OpenSettings'));
    await tester.pumpAndSettle();

    await tester.tap(find.text('DEV MODE'));
    await tester.pump();
    t.emit(
      const SettingsSavedEvent(
        clientConfig: ClientConfigModel(debugMode: false),
        startupEnabled: false,
      ),
    );
    await tester.pumpAndSettle();
    expect(find.byType(SettingsScreen), findsOneWidget);

    await tester.runAsync(ctrl.disposeController);
  });

  testWidgets('SettingsSheet in AppShell ignores connect errors while saving and keeps save error out of top banner', (tester) async {
    final t = _ScreenTestTransport();
    final ctrl = await _seededController(t);

    await tester.pumpWidget(_wrap(AppShell(controller: ctrl), ctrl));
    await tester.pump();

    await tester.tap(find.byTooltip('Cài Đặt Hệ Thống'));
    await tester.pumpAndSettle();
    expect(find.byType(SettingsScreen), findsOneWidget);

    await tester.tap(find.widgetWithText(FilledButton, 'Lưu & Áp dụng'));
    await tester.pump();

    // Unrelated connect error during save must not falsely pop Settings as saved.
    t.emit(const BridgeErrorEvent(command: 'connect', message: 'WARP thất bại'));
    await tester.pumpAndSettle();
    expect(find.byType(SettingsScreen), findsOneWidget);
    expect(find.text('Đã lưu & áp dụng cài đặt!'), findsNothing);

    // Validation error stays in Settings and does not leak to AppShell top banner.
    ctrl.clearError();
    await tester.pump();
    t.emit(const BridgeErrorEvent(command: 'save_settings', message: 'Port vượt quá 65535'));
    await tester.pumpAndSettle();
    expect(find.byType(SettingsScreen), findsOneWidget);
    expect(find.text('Port vượt quá 65535'), findsOneWidget);
    expect(find.byTooltip('Đóng thông báo'), findsNothing);

    await tester.runAsync(ctrl.disposeController);
    await tester.pumpWidget(const SizedBox.shrink());
  });

  testWidgets('AppShell reload icon spins smoothly during scan and returns upright on complete', (tester) async {
    final t = _ScreenTestTransport();
    final ctrl = await _seededController(t, animations: true);

    await tester.pumpWidget(_wrap(AppShell(controller: ctrl), ctrl));
    await tester.pump();

    double reloadTurns() {
      final reloadBtn = find.byTooltip('Quét lại danh sách máy chủ');
      final rot = find.descendant(of: reloadBtn, matching: find.byType(RotationTransition));
      return tester.widget<RotationTransition>(rot).turns.value;
    }

    expect(reloadTurns(), 0.0);

    t.emit(const ScanProgressEvent(text: '● Đang đo ping: 10/60 máy chủ (17%)...', progress: 0.17));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 350));
    final midSpin = reloadTurns();
    expect(midSpin, greaterThan(0.2));

    t.emit(
      const ScanCompleteEvent(
        servers: [
          ServerNode(name: 'SG-FREE#1', country: 'SG', city: 'Singapore', load: 30, pingMs: 25),
        ],
        userLocation: null,
        fromCache: false,
        warning: null,
      ),
    );
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 40));
    expect(reloadTurns(), greaterThan(midSpin));

    await tester.pump(const Duration(milliseconds: 1200));
    expect(reloadTurns(), closeTo(0.0, 1e-6));

    await tester.runAsync(ctrl.disposeController);
    await tester.pumpWidget(const SizedBox.shrink());
  });
}
