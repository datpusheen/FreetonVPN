// ignore_for_file: deprecated_member_use
import 'package:flutter/material.dart';
import 'package:freeton_flutter/bridge/bridge_client.dart';
import 'package:freeton_flutter/state/app_controller.dart';
import 'package:freeton_flutter/theme/freeton_theme.dart';
import 'package:freeton_flutter/ui/app_shell.dart';
import 'package:freeton_flutter/ui/motion.dart';
import 'package:window_manager/legacy.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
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
    await windowManager.show();
    await windowManager.focus();
  });

  final controller = AppController(ProcessBridgeClient());
  await controller.initialize();
  runApp(FreetonApp(controller: controller));
}

class FreetonApp extends StatefulWidget {
  const FreetonApp({super.key, required this.controller});

  final AppController controller;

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
            enableNativeWindowIntegration: true,
          ),
        );
      },
    );
  }
}
