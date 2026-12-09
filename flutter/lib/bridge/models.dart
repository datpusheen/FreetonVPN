import 'dart:ui';

import 'package:flutter/foundation.dart';
import 'package:freeton_flutter/theme/freeton_theme.dart';

enum NoticeLevel { info, warning, success, error }

NoticeLevel parseNoticeLevel(String? raw) {
  return switch (raw) {
    'warning' => NoticeLevel.warning,
    'success' => NoticeLevel.success,
    'error' => NoticeLevel.error,
    _ => NoticeLevel.info,
  };
}

enum TunnelStatus { disconnected, connecting, disconnecting, verifying, connected, unverified }

TunnelStatus parseTunnelStatus(String? raw) {
  return switch (raw) {
    'connecting' => TunnelStatus.connecting,
    'disconnecting' => TunnelStatus.disconnecting,
    'verifying' => TunnelStatus.verifying,
    'connected' => TunnelStatus.connected,
    'unverified' => TunnelStatus.unverified,
    _ => TunnelStatus.disconnected,
  };
}

@immutable
class ServerNode {
  const ServerNode({
    required this.name,
    required this.country,
    this.entryCountry = '',
    this.city = '',
    this.load,
    this.status = 1,
    this.domain = '',
    this.entryIp = '',
    this.exitIp = '',
    this.x25519PublicKey = '',
    this.activePhysicalServers = 1,
    this.pingTarget = '',
    this.pingMs,
    this.latitude,
    this.longitude,
  });

  final String name;
  final String country;
  final String entryCountry;
  final String city;
  final double? load;
  final int status;
  final String domain;
  final String entryIp;
  final String exitIp;
  final String x25519PublicKey;
  final int activePhysicalServers;
  final String pingTarget;
  final double? pingMs;
  final double? latitude;
  final double? longitude;

  bool get isWarp => domain == 'engage.cloudflareclient.com';

  factory ServerNode.fromJson(Map<String, dynamic> json) {
    return ServerNode(
      name: (json['name'] as String?) ?? '',
      country: (json['country'] as String?) ?? '',
      entryCountry: (json['entryCountry'] as String?) ?? '',
      city: (json['city'] as String?) ?? '',
      load: (json['load'] as num?)?.toDouble(),
      status: (json['status'] as num?)?.toInt() ?? 0,
      domain: (json['domain'] as String?) ?? '',
      entryIp: (json['entryIP'] as String?) ?? '',
      exitIp: (json['exitIP'] as String?) ?? '',
      x25519PublicKey: (json['x25519PublicKey'] as String?) ?? '',
      activePhysicalServers: (json['activePhysicalServers'] as num?)?.toInt() ?? 0,
      pingTarget: (json['pingTarget'] as String?) ?? '',
      pingMs: (json['pingMs'] as num?)?.toDouble(),
      latitude: (json['latitude'] as num?)?.toDouble(),
      longitude: (json['longitude'] as num?)?.toDouble(),
    );
  }

  Map<String, dynamic> toJson() => <String, dynamic>{
        'name': name,
        'country': country,
        'entryCountry': entryCountry,
        'city': city,
        'load': load,
        'status': status,
        'domain': domain,
        'entryIP': entryIp,
        'exitIP': exitIp,
        'x25519PublicKey': x25519PublicKey,
        'activePhysicalServers': activePhysicalServers,
        'pingTarget': pingTarget,
        'pingMs': pingMs,
        'latitude': latitude,
        'longitude': longitude,
      };
}

@immutable
class UserLocation {
  const UserLocation({
    this.country,
    required this.lat,
    required this.lon,
  });

  final String? country;
  final double lat;
  final double lon;

  factory UserLocation.fromJson(Map<String, dynamic> json) {
    return UserLocation(
      country: json['country'] as String?,
      lat: (json['lat'] as num?)?.toDouble() ?? 21.0278,
      lon: (json['lon'] as num?)?.toDouble() ?? 105.8342,
    );
  }
}

@immutable
class WarpSummary {
  const WarpSummary({
    required this.displayBrand,
    required this.isWarpPlus,
    required this.accountId,
    this.colo,
    this.country,
    this.city,
    this.pingMs,
  });

  final String displayBrand;
  final bool isWarpPlus;
  final String accountId;
  final String? colo;
  final String? country;
  final String? city;
  final double? pingMs;

  factory WarpSummary.fromJson(Map<String, dynamic> json) {
    return WarpSummary(
      displayBrand: (json['display_brand'] as String?) ?? 'Cloudflare WARP',
      isWarpPlus: (json['is_warp_plus'] as bool?) ?? false,
      accountId: (json['account_id'] as String?) ?? '',
      colo: json['colo'] as String?,
      country: json['country'] as String?,
      city: json['city'] as String?,
      pingMs: (json['ping_ms'] as num?)?.toDouble(),
    );
  }
}

@immutable
class ServiceHealth {
  const ServiceHealth({
    required this.healthy,
    this.error,
  });

  final bool healthy;
  final String? error;

  factory ServiceHealth.fromJson(Map<String, dynamic> json) {
    return ServiceHealth(
      healthy: (json['healthy'] as bool?) ?? false,
      error: json['error'] as String?,
    );
  }
}

@immutable
class ActiveTunnelInfo {
  const ActiveTunnelInfo({
    required this.serverName,
    required this.country,
    required this.entryIp,
    required this.x25519Pubkey,
    required this.address,
    required this.dns,
    required this.port,
    required this.connectedAtUnix,
  });

  final String serverName;
  final String country;
  final String entryIp;
  final String x25519Pubkey;
  final String address;
  final String dns;
  final int port;
  final int connectedAtUnix;

  factory ActiveTunnelInfo.fromJson(Map<String, dynamic> json) {
    return ActiveTunnelInfo(
      serverName: (json['server_name'] as String?) ?? '',
      country: (json['country'] as String?) ?? '',
      entryIp: (json['entry_ip'] as String?) ?? '',
      x25519Pubkey: (json['x25519_pubkey'] as String?) ?? '',
      address: (json['address'] as String?) ?? '',
      dns: (json['dns'] as String?) ?? '',
      port: (json['port'] as num?)?.toInt() ?? 51820,
      connectedAtUnix: (json['connected_at_unix'] as num?)?.toInt() ?? 0,
    );
  }
}

@immutable
class TunnelState {
  const TunnelState({
    required this.status,
    this.activeTunnel,
    this.reason,
    this.livePublicIp,
  });

  final TunnelStatus status;
  final ActiveTunnelInfo? activeTunnel;
  final String? reason;
  final String? livePublicIp;

  bool get isRunning =>
      status == TunnelStatus.verifying ||
      status == TunnelStatus.connected ||
      status == TunnelStatus.unverified;

  bool get isVerified => status == TunnelStatus.connected;

  bool get isConnecting => status == TunnelStatus.connecting;

  bool get isDisconnecting => status == TunnelStatus.disconnecting;

  factory TunnelState.fromJson(Map<String, dynamic> json) {
    final activeRaw = json['active_tunnel'];
    return TunnelState(
      status: parseTunnelStatus(json['status'] as String?),
      activeTunnel: activeRaw is Map<String, dynamic>
          ? ActiveTunnelInfo.fromJson(activeRaw)
          : null,
      reason: json['reason'] as String?,
      livePublicIp: json['live_public_ip'] as String?,
    );
  }
}

sealed class BridgeEvent {
  const BridgeEvent();

  static BridgeEvent? fromJson(Map<String, dynamic> json) {
    final type = json['type'] as String?;
    return switch (type) {
      'init_state' => InitStateEvent.fromJson(json),
      'service_health' => ServiceHealthEvent(
          healthy: (json['healthy'] as bool?) ?? false,
          error: json['error'] as String?,
        ),
      'tunnel_state' => TunnelStateEvent(TunnelState.fromJson(json)),
      'login_status' => LoginStatusEvent(
          text: (json['text'] as String?) ?? '',
          level: parseNoticeLevel(json['level'] as String?),
        ),
      'login_needs_two_factor' => LoginNeedsTwoFactorEvent(
          account: (json['account'] as String?) ?? '',
          pendingSessionId: (json['pending_session_id'] as String?) ?? '',
        ),
      'login_success' => LoginSuccessEvent(
          account: (json['account'] as String?) ?? '',
        ),
      'login_captcha_required' => LoginCaptchaRequiredEvent(
          message: (json['message'] as String?) ?? '',
        ),
      'login_error' => LoginErrorEvent(
          title: (json['title'] as String?) ?? 'Đăng nhập thất bại',
          message: (json['message'] as String?) ?? '',
          detail: (json['detail'] as String?) ?? '',
        ),
      'logged_out' => LoggedOutEvent(
          servers: _parseServerList(json['servers']),
        ),
      'scan_progress' => ScanProgressEvent(
          text: (json['text'] as String?) ?? '',
        ),
      'scan_complete' => ScanCompleteEvent(
          servers: _parseServerList(json['servers']),
          userLocation: json['user_location'] is Map<String, dynamic>
              ? UserLocation.fromJson(json['user_location'] as Map<String, dynamic>)
              : null,
          fromCache: (json['from_cache'] as bool?) ?? false,
          warning: json['warning'] as String?,
        ),
      'scan_needs_login' => ScanNeedsLoginEvent(
          message: (json['message'] as String?) ?? '',
        ),
      'scan_error' => ScanErrorEvent(
          message: (json['message'] as String?) ?? '',
          detail: (json['detail'] as String?) ?? '',
        ),
      'prefs_updated' => PrefsUpdatedEvent(
          uiTheme: FreetonThemeMode.fromWire(json['ui_theme'] as String?),
          animationsEnabled: (json['animations_enabled'] as bool?) ?? true,
        ),
      'warp_updated' => WarpUpdatedEvent(
          warp: json['warp'] is Map<String, dynamic>
              ? WarpSummary.fromJson(json['warp'] as Map<String, dynamic>)
              : null,
          serverNode: json['server_node'] is Map<String, dynamic>
              ? ServerNode.fromJson(json['server_node'] as Map<String, dynamic>)
              : null,
          error: json['error'] as String?,
        ),
      'error' => BridgeErrorEvent(
          command: json['command'] as String?,
          message: (json['message'] as String?) ?? 'Unknown bridge error',
        ),
      _ => null,
    };
  }

  static List<ServerNode> _parseServerList(dynamic raw) {
    if (raw is! List) return const [];
    return raw
        .whereType<Map<String, dynamic>>()
        .map(ServerNode.fromJson)
        .toList();
  }
}

class InitStateEvent extends BridgeEvent {
  const InitStateEvent({
    required this.isLoggedIn,
    required this.account,
    required this.uiTheme,
    required this.animationsEnabled,
    required this.windowsAccentRgb,
    required this.userLocation,
    required this.servers,
    required this.warp,
    required this.serviceHealth,
    required this.tunnelState,
  });

  final bool isLoggedIn;
  final String? account;
  final FreetonThemeMode uiTheme;
  final bool animationsEnabled;
  final List<int>? windowsAccentRgb;
  final UserLocation userLocation;
  final List<ServerNode> servers;
  final WarpSummary? warp;
  final ServiceHealth serviceHealth;
  final TunnelState tunnelState;

  Color? get windowsAccentColor {
    final rgb = windowsAccentRgb;
    if (rgb == null || rgb.length != 3) return null;
    return Color.fromARGB(255, rgb[0], rgb[1], rgb[2]);
  }

  factory InitStateEvent.fromJson(Map<String, dynamic> json) {
    final rgbRaw = json['windows_accent_rgb'];
    final rgb = rgbRaw is List ? rgbRaw.whereType<num>().map((n) => n.toInt()).toList() : null;
    return InitStateEvent(
      isLoggedIn: (json['is_logged_in'] as bool?) ?? false,
      account: json['account'] as String?,
      uiTheme: FreetonThemeMode.fromWire(json['ui_theme'] as String?),
      animationsEnabled: (json['animations_enabled'] as bool?) ?? true,
      windowsAccentRgb: rgb,
      userLocation: json['user_location'] is Map<String, dynamic>
          ? UserLocation.fromJson(json['user_location'] as Map<String, dynamic>)
          : const UserLocation(country: 'VN', lat: 21.0278, lon: 105.8342),
      servers: BridgeEvent._parseServerList(json['servers']),
      warp: json['warp'] is Map<String, dynamic>
          ? WarpSummary.fromJson(json['warp'] as Map<String, dynamic>)
          : null,
      serviceHealth: json['service_health'] is Map<String, dynamic>
          ? ServiceHealth.fromJson(json['service_health'] as Map<String, dynamic>)
          : const ServiceHealth(healthy: false),
      tunnelState: json['tunnel_state'] is Map<String, dynamic>
          ? TunnelState.fromJson(json['tunnel_state'] as Map<String, dynamic>)
          : const TunnelState(status: TunnelStatus.disconnected),
    );
  }
}

class ServiceHealthEvent extends BridgeEvent {
  const ServiceHealthEvent({required this.healthy, this.error});
  final bool healthy;
  final String? error;
}

class TunnelStateEvent extends BridgeEvent {
  const TunnelStateEvent(this.tunnelState);
  final TunnelState tunnelState;
}

class LoginStatusEvent extends BridgeEvent {
  const LoginStatusEvent({required this.text, required this.level});
  final String text;
  final NoticeLevel level;
}

class LoginNeedsTwoFactorEvent extends BridgeEvent {
  const LoginNeedsTwoFactorEvent({
    required this.account,
    required this.pendingSessionId,
  });
  final String account;
  final String pendingSessionId;
}

class LoginSuccessEvent extends BridgeEvent {
  const LoginSuccessEvent({required this.account});
  final String account;
}

class LoginCaptchaRequiredEvent extends BridgeEvent {
  const LoginCaptchaRequiredEvent({required this.message});
  final String message;
}

class LoginErrorEvent extends BridgeEvent {
  const LoginErrorEvent({
    required this.title,
    required this.message,
    required this.detail,
  });
  final String title;
  final String message;
  final String detail;
}

class LoggedOutEvent extends BridgeEvent {
  const LoggedOutEvent({required this.servers});
  final List<ServerNode> servers;
}

class ScanProgressEvent extends BridgeEvent {
  const ScanProgressEvent({required this.text});
  final String text;
}

class ScanCompleteEvent extends BridgeEvent {
  const ScanCompleteEvent({
    required this.servers,
    required this.userLocation,
    required this.fromCache,
    required this.warning,
  });
  final List<ServerNode> servers;
  final UserLocation? userLocation;
  final bool fromCache;
  final String? warning;
}

class ScanNeedsLoginEvent extends BridgeEvent {
  const ScanNeedsLoginEvent({required this.message});
  final String message;
}

class ScanErrorEvent extends BridgeEvent {
  const ScanErrorEvent({required this.message, required this.detail});
  final String message;
  final String detail;
}

class PrefsUpdatedEvent extends BridgeEvent {
  const PrefsUpdatedEvent({
    required this.uiTheme,
    required this.animationsEnabled,
  });
  final FreetonThemeMode uiTheme;
  final bool animationsEnabled;
}

class WarpUpdatedEvent extends BridgeEvent {
  const WarpUpdatedEvent({
    required this.warp,
    required this.serverNode,
    required this.error,
  });
  final WarpSummary? warp;
  final ServerNode? serverNode;
  final String? error;
}

class BridgeErrorEvent extends BridgeEvent {
  const BridgeErrorEvent({required this.command, required this.message});
  final String? command;
  final String message;
}
