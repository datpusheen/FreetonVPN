// ignore_for_file: deprecated_member_use
import 'dart:async';

import 'package:flutter/material.dart';
import 'package:freeton_flutter/ui/motion.dart';
import 'package:freeton_flutter/bridge/models.dart';
import 'package:freeton_flutter/state/app_controller.dart';
import 'package:freeton_flutter/ui/accounts_sheet.dart';
import 'package:freeton_flutter/ui/dialogs.dart';
import 'package:freeton_flutter/ui/game_mode_screen.dart';
import 'package:freeton_flutter/ui/home_screen.dart';
import 'package:freeton_flutter/ui/login_screen.dart';
import 'package:freeton_flutter/ui/server_drawer_screen.dart';
import 'package:freeton_flutter/ui/settings_sheet.dart';
import 'package:window_manager/legacy.dart';

class DesktopShell extends StatefulWidget {
  const DesktopShell({
    super.key,
    required this.controller,
    this.loginBuilder,
    this.drawerBuilder,
    this.onOpenSettings,
    this.onOpenAccounts,
    this.enableNativeWindowIntegration = false,
    this.initialWindowHidden = false,
  });

  final AppController controller;
  final WidgetBuilder? loginBuilder;
  final WidgetBuilder? drawerBuilder;
  final VoidCallback? onOpenSettings;
  final VoidCallback? onOpenAccounts;
  final bool enableNativeWindowIntegration;
  final bool initialWindowHidden;

  @override
  State<DesktopShell> createState() => _DesktopShellState();
}

class _DesktopShellState extends State<DesktopShell> with WindowListener {
  final _navKey = GlobalKey<NavigatorState>();
  StreamSubscription<TrayActionKind>? _traySub;
  bool _showingUpdateDialog = false;
  bool _showingErrorDialog = false;
  late bool _windowHidden = widget.initialWindowHidden;

  void _setWindowHidden(bool hidden) {
    if (_windowHidden == hidden) return;
    if (mounted) {
      setState(() => _windowHidden = hidden);
    } else {
      _windowHidden = hidden;
    }
  }

  @override
  void initState() {
    super.initState();
    widget.controller.addListener(_onControllerChanged);
    _traySub = widget.controller.trayActions.listen(_handleTrayAction);
    if (widget.enableNativeWindowIntegration) {
      windowManager.addListener(this);
      unawaited(windowManager.setPreventClose(true));
      unawaited(widget.controller.startTray());
    }
  }

  void _onControllerChanged() {
    if (widget.controller.availableUpdate != null &&
        widget.controller.updateDialogOpen &&
        !_showingUpdateDialog) {
      _showingUpdateDialog = true;
      WidgetsBinding.instance.addPostFrameCallback((_) async {
        if (!mounted) {
          _showingUpdateDialog = false;
          return;
        }
        await showUpdateDialog(context, widget.controller);
        _showingUpdateDialog = false;
      });
    }

    if (widget.controller.errorDetail != null && !_showingErrorDialog) {
      _showingErrorDialog = true;
      WidgetsBinding.instance.addPostFrameCallback((_) async {
        if (!mounted) {
          _showingErrorDialog = false;
          return;
        }
        await showErrorDetailDialog(context, widget.controller);
        _showingErrorDialog = false;
      });
    }
  }

  @override
  void onWindowClose() {
    _setWindowHidden(true);
    if (widget.enableNativeWindowIntegration) {
      unawaited(windowManager.hide());
    }
  }

  @override
  void onWindowMinimize() {
    _setWindowHidden(true);
  }

  @override
  void onWindowRestore() {
    _setWindowHidden(false);
  }

  @override
  void onWindowFocus() {
    _setWindowHidden(false);
  }

  Future<void> _handleTrayAction(TrayActionKind action) async {
    switch (action) {
      case TrayActionKind.openWindow:
        _setWindowHidden(false);
        if (widget.enableNativeWindowIntegration) {
          await windowManager.show();
          await windowManager.focus();
        }
      case TrayActionKind.toggleVpn:
        await widget.controller.toggleVpn();
      case TrayActionKind.openSettings:
        _setWindowHidden(false);
        if (widget.enableNativeWindowIntegration) {
          await windowManager.show();
          await windowManager.focus();
        }
        if (mounted) _openSettings();
      case TrayActionKind.openAbout:
        _setWindowHidden(false);
        if (widget.enableNativeWindowIntegration) {
          await windowManager.show();
          await windowManager.focus();
        }
        if (mounted) {
          unawaited(showAboutFreetonDialog(context, widget.controller));
        }
      case TrayActionKind.exit:
        await widget.controller.shutdownOnExit();
        await widget.controller.disposeController();
        if (widget.enableNativeWindowIntegration) {
          await windowManager.setPreventClose(false);
          await windowManager.destroy();
        }
    }
  }

  @override
  void dispose() {
    if (widget.enableNativeWindowIntegration) {
      windowManager.removeListener(this);
    }
    _traySub?.cancel();
    widget.controller.removeListener(_onControllerChanged);
    super.dispose();
  }

  void _openDrawer() {
    final nav = _navKey.currentState;
    if (nav == null) return;
    final builder = widget.drawerBuilder ??
        (_) => ServerDrawerScreen(controller: widget.controller);
    nav.popUntil((route) => route.isFirst);
    nav.push(MaterialPageRoute<void>(builder: builder));
  }

  void _openGameMode() {
    final ctrl = widget.controller;
    if (!ctrl.hasAnyProvider) {
      ctrl.openLoginFromAccounts();
      return;
    }
    final nav = _navKey.currentState;
    if (nav == null) return;
    ctrl.openGameModeReset();
    nav.popUntil((route) => route.isFirst);
    nav.push(
      MaterialPageRoute<void>(
        builder: (_) => GameModeScreen(controller: ctrl),
      ),
    );
  }

  void _openSettings() {
    if (widget.onOpenSettings != null) {
      widget.onOpenSettings!();
      return;
    }
    final nav = _navKey.currentState;
    if (nav != null && widget.controller.canEnterHome) {
      nav.popUntil((route) => route.isFirst);
      nav.push(
        MaterialPageRoute<void>(
          builder: (_) => SettingsScreen(controller: widget.controller),
        ),
      );
      return;
    }
    showModalBottomSheet<void>(
      context: context,
      isScrollControlled: true,
      showDragHandle: true,
      builder: (_) => SizedBox(
        height: MediaQuery.of(context).size.height * 0.85,
        child: SettingsScreen(controller: widget.controller),
      ),
    );
  }

  void _openAccounts() {
    if (widget.onOpenAccounts != null) {
      widget.onOpenAccounts!();
      return;
    }
    showModalBottomSheet<void>(
      context: context,
      isScrollControlled: true,
      showDragHandle: true,
      builder: (_) => AccountsSheet(controller: widget.controller),
    );
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return ListenableBuilder(
      listenable: widget.controller,
      builder: (context, _) {
        final ctrl = widget.controller;
        return Scaffold(
          backgroundColor: scheme.surface,
          body: TickerMode(
            key: const Key('desktop_shell_ticker_mode'),
            enabled: !_windowHidden,
            child: Column(
            children: [
              SizedBox(
                height: 48,
                child: Padding(
                  padding: const EdgeInsets.only(left: 14, right: 6),
                  child: Row(
                    children: [
                      Expanded(
                        child: DragToMoveArea(
                          child: Row(
                            children: [
                              Image.asset(
                                'assets/logo.png',
                                width: 26,
                                height: 26,
                                errorBuilder: (_, _, _) => Icon(
                                  Icons.shield_rounded,
                                  size: 24,
                                  color: scheme.primary,
                                ),
                              ),
                              const SizedBox(width: 8),
                              Column(
                                mainAxisAlignment: MainAxisAlignment.center,
                                crossAxisAlignment: CrossAxisAlignment.start,
                                children: [
                                  Text(
                                    'Freeton VPN',
                                    style: Theme.of(context).textTheme.titleSmall?.copyWith(
                                          fontWeight: FontWeight.w700,
                                          height: 1.1,
                                        ),
                                  ),
                                  Text(
                                    'by pishun',
                                    style: Theme.of(context).textTheme.labelSmall?.copyWith(
                                          color: scheme.onSurfaceVariant,
                                          fontSize: 10,
                                          height: 1.1,
                                        ),
                                  ),
                                ],
                              ),
                            ],
                          ),
                        ),
                      ),
                      IconButton(
                        tooltip: 'Game Mode — Đo ping tối ưu cho game',
                        onPressed: _openGameMode,
                        iconSize: 20,
                        visualDensity: VisualDensity.compact,
                        icon: Icon(
                          Icons.sports_esports_rounded,
                          color: ctrl.gameScanning ? scheme.primary : scheme.onSurfaceVariant,
                        ),
                      ),
                      IconButton(
                        tooltip: 'Quét lại danh sách máy chủ',
                        onPressed: ctrl.isScanning ? null : ctrl.scanServers,
                        iconSize: 20,
                        visualDensity: VisualDensity.compact,
                        icon: AnimatedRefreshIcon(
                          spinning: ctrl.isScanning,
                          enabled: ctrl.animationsEnabled,
                          color: ctrl.isScanning ? scheme.primary : scheme.onSurfaceVariant,
                        ),
                      ),
                      IconButton(
                        tooltip: 'Tài khoản & Nguồn VPN',
                        onPressed: _openAccounts,
                        iconSize: 20,
                        visualDensity: VisualDensity.compact,
                        icon: Stack(
                          clipBehavior: Clip.none,
                          children: [
                            Icon(
                              Icons.person_outline_rounded,
                              color: ctrl.hasAnyProvider
                                  ? scheme.onSurface
                                  : scheme.onSurfaceVariant,
                            ),
                            if (ctrl.hasAnyProvider)
                              Positioned(
                                right: -1,
                                top: -1,
                                child: Container(
                                  width: 7,
                                  height: 7,
                                  decoration: BoxDecoration(
                                    color: scheme.primary,
                                    shape: BoxShape.circle,
                                  ),
                                ),
                              ),
                          ],
                        ),
                      ),
                      IconButton(
                        tooltip: 'Cài Đặt Hệ Thống',
                        onPressed: _openSettings,
                        iconSize: 20,
                        visualDensity: VisualDensity.compact,
                        icon: Icon(
                          Icons.settings_outlined,
                          color: scheme.onSurfaceVariant,
                        ),
                      ),
                      IconButton(
                        tooltip: 'Thu nhỏ',
                        onPressed: () {
                          if (widget.enableNativeWindowIntegration) {
                            windowManager.minimize();
                          }
                        },
                        iconSize: 18,
                        visualDensity: VisualDensity.compact,
                        icon: Icon(
                          Icons.remove_rounded,
                          color: scheme.onSurfaceVariant,
                        ),
                      ),
                      IconButton(
                        tooltip: widget.enableNativeWindowIntegration
                            ? 'Thu gọn xuống khay hệ thống'
                            : 'Đóng',
                        onPressed: () {
                          if (widget.enableNativeWindowIntegration) {
                            windowManager.hide();
                          }
                        },
                        iconSize: 18,
                        visualDensity: VisualDensity.compact,
                        icon: Icon(
                          Icons.close_rounded,
                          color: scheme.onSurfaceVariant,
                        ),
                      ),
                    ],
                  ),
                ),
              ),
              Builder(
                builder: (context) {
                  final showScan = ctrl.isScanning || ctrl.scanBannerVisible;
                  return MotionReveal(
                    enabled: ctrl.animationsEnabled,
                    visible: showScan,
                    child: Padding(
                      padding: const EdgeInsets.fromLTRB(14, 2, 14, 6),
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.stretch,
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          Text(
                            ctrl.scanStatusText ?? '● Đang quét máy chủ...',
                            key: const Key('scan_progress_label'),
                            style: Theme.of(context).textTheme.labelSmall?.copyWith(
                                  color: scheme.primary,
                                  fontWeight: FontWeight.w600,
                                ),
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                          ),
                          const SizedBox(height: 4),
                          AnimatedProgressBar(
                            barKey: const Key('scan_progress_bar'),
                            value: ctrl.scanProgress,
                            enabled: ctrl.animationsEnabled,
                            minHeight: 4,
                            backgroundColor: scheme.surfaceContainerHigh,
                            borderRadius: BorderRadius.circular(3),
                          ),
                        ],
                      ),
                    ),
                  );
                },
              ),
              MotionReveal(
                enabled: ctrl.animationsEnabled,
                visible: ctrl.lastErrorMessage != null,
                child: ctrl.lastErrorMessage == null
                    ? const SizedBox.shrink()
                    : Padding(
                        padding: const EdgeInsets.fromLTRB(14, 2, 14, 6),
                        child: Material(
                          color: scheme.errorContainer,
                          borderRadius: BorderRadius.circular(14),
                          child: Padding(
                            padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
                            child: Row(
                              children: [
                                Icon(Icons.error_outline_rounded, size: 18, color: scheme.onErrorContainer),
                                const SizedBox(width: 8),
                                Expanded(
                                  child: Text(
                                    ctrl.lastErrorMessage!,
                                    style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                          color: scheme.onErrorContainer,
                                        ),
                                    maxLines: 3,
                                    overflow: TextOverflow.ellipsis,
                                  ),
                                ),
                                if (ctrl.lastErrorCommand == 'start' || ctrl.lastErrorCommand == 'process')
                                  TextButton(
                                    onPressed: ctrl.restartBridge,
                                    style: TextButton.styleFrom(
                                      foregroundColor: scheme.onErrorContainer,
                                      padding: const EdgeInsets.symmetric(horizontal: 8),
                                    ),
                                    child: const Text('Khởi động lại'),
                                  ),
                                IconButton(
                                  onPressed: ctrl.clearError,
                                  icon: Icon(Icons.close_rounded, size: 16, color: scheme.onErrorContainer),
                                  visualDensity: VisualDensity.compact,
                                  tooltip: 'Đóng thông báo',
                                ),
                              ],
                            ),
                          ),
                        ),
                      ),
              ),
              Expanded(
                child: MotionEnter(
                  key: ValueKey(ctrl.canEnterHome ? 'home' : 'login'),
                  enabled: ctrl.animationsEnabled,
                  beginScale: 0.96,
                  duration: FreetonMotion.long,
                  child: !ctrl.canEnterHome
                      ? (widget.loginBuilder != null
                          ? widget.loginBuilder!(context)
                          : LoginScreen(controller: ctrl))
                      : Navigator(
                          key: _navKey,
                          onGenerateRoute: (_) => MaterialPageRoute<void>(
                            builder: (_) => HomeScreen(
                              controller: ctrl,
                              onOpenDrawer: _openDrawer,
                            ),
                          ),
                        ),
                ),
              ),
            ],
          ),
          ),
        );
      },
    );
  }
}
