// ignore_for_file: deprecated_member_use
import 'dart:io';

import 'package:flutter/material.dart';
import 'package:freeton_flutter/bridge/bridge_client.dart';
import 'package:freeton_flutter/bridge/method_channel_bridge_client.dart';
import 'package:freeton_flutter/platform/platform_profile.dart';
import 'package:freeton_flutter/state/app_controller.dart';
import 'package:freeton_flutter/theme/freeton_theme.dart';
import 'package:freeton_flutter/ui/app_shell.dart';
import 'package:freeton_flutter/ui/motion.dart';
import 'package:window_manager/legacy.dart';

Future<void> main(List<String> args) async {
  WidgetsFlutterBinding.ensureInitialized();
  final profile = AppPlatformProfile.current();
  final startMinimized = Platform.isWindows && args.contains('--minimized');

  if (Platform.isWindows) {
    await windowManager.ensureInitialized();
    const windowOptions = WindowOptions(
      size: Size(400, 640),
      minimumSize: Size(400, 640),
      maximumSize: Size(400, 640),
      center: true,
      backgroundColor: Color(0xFF0E1513),
      titleBarStyle: TitleBarStyle.hidden,
      title: 'Freeton VPN',
    );
    await windowManager.waitUntilReadyToShow(windowOptions, () async {
      if (startMinimized) {
        await windowManager.hide();
      } else {
        await windowManager.show();
        await windowManager.focus();
      }
    });
  }

  final BridgeTransport transport =
      Platform.isAndroid ? MethodChannelBridgeClient() : ProcessBridgeClient();
  final controller = AppController(transport);
  await controller.initialize();
  runApp(
    FreetonApp(
      controller: controller,
      platformProfile: profile,
      initialWindowHidden: startMinimized,
    ),
  );
}

class FreetonApp extends StatefulWidget {
  const FreetonApp({
    super.key,
    required this.controller,
    this.platformProfile,
    this.initialWindowHidden = false,
  });

  final AppController controller;
  final AppPlatformProfile? platformProfile;
  final bool initialWindowHidden;

  @override
  State<FreetonApp> createState() => _FreetonAppState();
}

class _FreetonAppState extends State<FreetonApp> {
  @override
  void dispose() {
    widget.controller.disposeController();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final profile = widget.platformProfile ?? AppPlatformProfile.current();
    return ListenableBuilder(
      listenable: widget.controller,
      builder: (context, _) {
        final ctrl = widget.controller;
        return MaterialApp(
          title: 'Freeton VPN',
          debugShowCheckedModeBanner: false,
          theme: buildFreetonTheme(
            ctrl.themeMode,
            windowsAccent: ctrl.windowsAccent,
            animationsEnabled: ctrl.animationsEnabled,
          ),
          scrollBehavior: FreetonScrollBehavior(animationsEnabled: ctrl.animationsEnabled),
          home: AppShell(
            controller: ctrl,
            platformProfile: profile,
            enableNativeWindowIntegration: profile.isDesktop && Platform.isWindows,
            initialWindowHidden: widget.initialWindowHidden,
          ),
        );
      },
    );
  }
}
