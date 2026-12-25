import 'dart:io';

import 'package:flutter/foundation.dart';

enum AppPlatformProfile {
  desktop,
  mobile;

  bool get isDesktop => this == AppPlatformProfile.desktop;
  bool get isMobile => this == AppPlatformProfile.mobile;

  /// Resolves the active UI profile for the current runtime target platform.
  static AppPlatformProfile current() {
    if (!kIsWeb && (Platform.isAndroid || Platform.isIOS)) {
      return AppPlatformProfile.mobile;
    }
    return AppPlatformProfile.desktop;
  }
}

/// Host platform capabilities mirroring `PlatformCapabilities` in `data-model.md`.
@immutable
class PlatformCapabilitiesModel {
  const PlatformCapabilitiesModel({
    required this.tray,
    required this.windowControls,
    required this.windowsStartup,
    required this.serviceRepair,
    required this.autoInstallUpdate,
    required this.dynamicSystemAccent,
  });

  final bool tray;
  final bool windowControls;
  final bool windowsStartup;
  final bool serviceRepair;
  final bool autoInstallUpdate;
  final bool dynamicSystemAccent;

  static const PlatformCapabilitiesModel desktopDefault = PlatformCapabilitiesModel(
    tray: true,
    windowControls: true,
    windowsStartup: true,
    serviceRepair: true,
    autoInstallUpdate: true,
    dynamicSystemAccent: true,
  );

  static const PlatformCapabilitiesModel androidDefault = PlatformCapabilitiesModel(
    tray: false,
    windowControls: false,
    windowsStartup: false,
    serviceRepair: false,
    autoInstallUpdate: false,
    dynamicSystemAccent: true,
  );

  factory PlatformCapabilitiesModel.fromJson(
    Map<String, dynamic>? json, {
    PlatformCapabilitiesModel fallback = desktopDefault,
  }) {
    if (json == null) return fallback;
    return PlatformCapabilitiesModel(
      tray: (json['tray'] as bool?) ?? fallback.tray,
      windowControls: (json['window_controls'] as bool?) ?? fallback.windowControls,
      windowsStartup: (json['windows_startup'] as bool?) ?? fallback.windowsStartup,
      serviceRepair: (json['service_repair'] as bool?) ?? fallback.serviceRepair,
      autoInstallUpdate: (json['auto_install_update'] as bool?) ?? fallback.autoInstallUpdate,
      dynamicSystemAccent:
          (json['dynamic_system_accent'] as bool?) ?? fallback.dynamicSystemAccent,
    );
  }

  Map<String, dynamic> toJson() => <String, dynamic>{
        'tray': tray,
        'window_controls': windowControls,
        'windows_startup': windowsStartup,
        'service_repair': serviceRepair,
        'auto_install_update': autoInstallUpdate,
        'dynamic_system_accent': dynamicSystemAccent,
      };
}
