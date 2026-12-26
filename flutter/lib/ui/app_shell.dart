import 'package:flutter/material.dart';
import 'package:freeton_flutter/platform/platform_profile.dart';
import 'package:freeton_flutter/state/app_controller.dart';
import 'package:freeton_flutter/ui/desktop_shell.dart';
import 'package:freeton_flutter/ui/mobile_shell.dart';

/// Platform-aware application shell dispatching to `DesktopShell` (Windows)
/// or `MobileShell` (Android 4-tab bottom NavigationBar).
class AppShell extends StatelessWidget {
  const AppShell({
    super.key,
    required this.controller,
    this.platformProfile,
    this.loginBuilder,
    this.drawerBuilder,
    this.onOpenSettings,
    this.onOpenAccounts,
    this.enableNativeWindowIntegration = false,
    this.initialWindowHidden = false,
  });

  final AppController controller;
  final AppPlatformProfile? platformProfile;
  final WidgetBuilder? loginBuilder;
  final WidgetBuilder? drawerBuilder;
  final VoidCallback? onOpenSettings;
  final VoidCallback? onOpenAccounts;
  final bool enableNativeWindowIntegration;
  final bool initialWindowHidden;

  @override
  Widget build(BuildContext context) {
    final profile = platformProfile ?? AppPlatformProfile.current();
    if (profile.isMobile) {
      return MobileShell(
        controller: controller,
        loginBuilder: loginBuilder,
        onOpenAccounts: onOpenAccounts,
      );
    }
    return DesktopShell(
      controller: controller,
      loginBuilder: loginBuilder,
      drawerBuilder: drawerBuilder,
      onOpenSettings: onOpenSettings,
      onOpenAccounts: onOpenAccounts,
      enableNativeWindowIntegration: enableNativeWindowIntegration,
      initialWindowHidden: initialWindowHidden,
    );
  }
}
