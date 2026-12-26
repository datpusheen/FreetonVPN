import 'dart:ui';

import 'package:flutter/foundation.dart';
import 'package:freeton_flutter/platform/platform_profile.dart';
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

enum GameRegionGroup {
  asia('Châu Á'),
  europe('Châu Âu'),
  americas('Châu Mỹ');

  const GameRegionGroup(this.label);
  final String label;
}

GameRegionGroup parseGameRegionGroup(String? raw) {
  return switch (raw) {
    'europe' => GameRegionGroup.europe,
    'americas' => GameRegionGroup.americas,
    _ => GameRegionGroup.asia,
  };
}

enum TrayActionKind { openWindow, toggleVpn, openSettings, openAbout, exit }

TrayActionKind? parseTrayActionKind(String? raw) {
  return switch (raw) {
    'open_window' => TrayActionKind.openWindow,
    'toggle_vpn' => TrayActionKind.toggleVpn,
    'open_settings' => TrayActionKind.openSettings,
    'open_about' => TrayActionKind.openAbout,
    'exit' => TrayActionKind.exit,
    _ => null,
  };
}

enum ServiceRepairPhase { idle, launching, succeeded, failed }

@immutable
class ErrorDetailInfo {
  const ErrorDetailInfo({
    required this.title,
    required this.message,
    required this.detail,
  });

  final String title;
  final String message;
  final String detail;
}

@immutable
class ClientConfigModel {
  const ClientConfigModel({
    this.privateKey = '',
    this.publicKey = '',
    this.expiration = 0,
    this.address = '10.2.0.2/32',
    this.dns = '10.2.0.1, 1.1.1.1',
    this.port = '51820',
    this.animationsEnabled = true,
    this.autoCheckUpdate = true,
    this.debugMode = false,
    this.customUpdateUrl = '',
    this.allowLanAccess = false,
    this.excludedIps = '',
    this.uiTheme = FreetonThemeMode.teal,
    this.startMinimized = false,
  });

  final String privateKey;
  final String publicKey;
  final int expiration;
  final String address;
  final String dns;
  final String port;
  final bool animationsEnabled;
  final bool autoCheckUpdate;
  final bool debugMode;
  final String customUpdateUrl;
  final bool allowLanAccess;
  final String excludedIps;
  final FreetonThemeMode uiTheme;
  final bool startMinimized;

  ClientConfigModel copyWith({
    String? privateKey,
    String? publicKey,
    int? expiration,
    String? address,
    String? dns,
    String? port,
    bool? animationsEnabled,
    bool? autoCheckUpdate,
    bool? debugMode,
    String? customUpdateUrl,
    bool? allowLanAccess,
    String? excludedIps,
    FreetonThemeMode? uiTheme,
    bool? startMinimized,
  }) {
    return ClientConfigModel(
      privateKey: privateKey ?? this.privateKey,
      publicKey: publicKey ?? this.publicKey,
      expiration: expiration ?? this.expiration,
      address: address ?? this.address,
      dns: dns ?? this.dns,
      port: port ?? this.port,
      animationsEnabled: animationsEnabled ?? this.animationsEnabled,
      autoCheckUpdate: autoCheckUpdate ?? this.autoCheckUpdate,
      debugMode: debugMode ?? this.debugMode,
      customUpdateUrl: customUpdateUrl ?? this.customUpdateUrl,
      allowLanAccess: allowLanAccess ?? this.allowLanAccess,
      excludedIps: excludedIps ?? this.excludedIps,
      uiTheme: uiTheme ?? this.uiTheme,
      startMinimized: startMinimized ?? this.startMinimized,
    );
  }

  factory ClientConfigModel.fromJson(Map<String, dynamic> json) {
    return ClientConfigModel(
      privateKey: (json['private_key'] as String?) ?? '',
      publicKey: (json['public_key'] as String?) ?? '',
      expiration: (json['expiration'] as num?)?.toInt() ?? 0,
      address: (json['address'] as String?) ?? '10.2.0.2/32',
      dns: (json['dns'] as String?) ?? '10.2.0.1, 1.1.1.1',
      port: (json['port'] as String?) ?? '51820',
      animationsEnabled: (json['animations_enabled'] as bool?) ?? true,
      autoCheckUpdate: (json['auto_check_update'] as bool?) ?? true,
      debugMode: (json['debug_mode'] as bool?) ?? false,
      customUpdateUrl: (json['custom_update_url'] as String?) ?? '',
      allowLanAccess: (json['allow_lan_access'] as bool?) ?? false,
      excludedIps: (json['excluded_ips'] as String?) ?? '',
      uiTheme: FreetonThemeMode.fromWire(json['ui_theme'] as String?),
      startMinimized: (json['start_minimized'] as bool?) ?? false,
    );
  }

  Map<String, dynamic> toJson() => <String, dynamic>{
        'private_key': privateKey,
        'public_key': publicKey,
        'expiration': expiration,
        'address': address,
        'dns': dns,
        'port': port,
        'animations_enabled': animationsEnabled,
        'auto_check_update': autoCheckUpdate,
        'debug_mode': debugMode,
        'custom_update_url': customUpdateUrl,
        'allow_lan_access': allowLanAccess,
        'excluded_ips': excludedIps,
        'ui_theme': uiTheme.wireName,
        'start_minimized': startMinimized,
      };
}

@immutable
class GameServerTargetModel {
  const GameServerTargetModel({
    required this.id,
    required this.displayName,
    required this.region,
    required this.probeHost,
    required this.probePort,
    required this.protocol,
    required this.latitude,
    required this.longitude,
  });

  final String id;
  final String displayName;
  final GameRegionGroup region;
  final String probeHost;
  final int probePort;
  final String protocol;
  final double latitude;
  final double longitude;

  factory GameServerTargetModel.fromJson(Map<String, dynamic> json) {
    return GameServerTargetModel(
      id: (json['id'] as String?) ?? '',
      displayName: (json['display_name'] as String?) ?? '',
      region: parseGameRegionGroup(json['region'] as String?),
      probeHost: (json['probe_host'] as String?) ?? '',
      probePort: (json['probe_port'] as num?)?.toInt() ?? 80,
      protocol: (json['protocol'] as String?) ?? 'http_keep_alive',
      latitude: (json['latitude'] as num?)?.toDouble() ?? 0.0,
      longitude: (json['longitude'] as num?)?.toDouble() ?? 0.0,
    );
  }
}

@immutable
class GameCatalogMetaModel {
  const GameCatalogMetaModel({
    required this.source,
    required this.revision,
    required this.updatedAt,
  });

  final String source;
  final int revision;
  final String updatedAt;

  String get sourceLabel => switch (source) {
        'remote' => 'Trực tuyến',
        'cache' => 'Bộ nhớ đệm',
        _ => 'Mặc định',
      };

  factory GameCatalogMetaModel.fromJson(Map<String, dynamic> json) {
    return GameCatalogMetaModel(
      source: (json['source'] as String?) ?? 'bundled',
      revision: (json['revision'] as num?)?.toInt() ?? 1,
      updatedAt: (json['updated_at'] as String?) ?? '',
    );
  }
}

@immutable
class GameProfileModel {
  const GameProfileModel({
    required this.id,
    required this.displayName,
    required this.servers,
    this.platforms = const [],
    this.iconUrl,
  });

  final String id;
  final String displayName;
  final List<GameServerTargetModel> servers;
  final List<String> platforms;
  final String? iconUrl;

  factory GameProfileModel.fromJson(Map<String, dynamic> json) {
    final rawServers = json['servers'];
    final parsedServers = rawServers is List
        ? rawServers
            .whereType<Map<String, dynamic>>()
            .map(GameServerTargetModel.fromJson)
            .toList()
        : const <GameServerTargetModel>[];
    final rawPlatforms = json['platforms'];
    final parsedPlatforms = rawPlatforms is List
        ? rawPlatforms.whereType<String>().toList()
        : const <String>[];
    final rawIcon = (json['icon_url'] as String?)?.trim();
    return GameProfileModel(
      id: (json['id'] as String?) ?? '',
      displayName: (json['display_name'] as String?) ?? '',
      servers: parsedServers,
      platforms: parsedPlatforms,
      iconUrl: (rawIcon != null && rawIcon.isNotEmpty) ? rawIcon : null,
    );
  }
}

@immutable
class DirectProbeResultModel {
  const DirectProbeResultModel({
    this.samplesMs = const [],
    this.medianMs,
    this.jitterMs,
    this.error,
  });

  final List<double> samplesMs;
  final double? medianMs;
  final double? jitterMs;
  final String? error;

  factory DirectProbeResultModel.fromJson(Map<String, dynamic> json) {
    final rawSamples = json['samples_ms'];
    return DirectProbeResultModel(
      samplesMs: rawSamples is List
          ? rawSamples.whereType<num>().map((n) => n.toDouble()).toList()
          : const [],
      medianMs: (json['median_ms'] as num?)?.toDouble(),
      jitterMs: (json['jitter_ms'] as num?)?.toDouble(),
      error: json['error'] as String?,
    );
  }
}

@immutable
class NodeGameProbeResultModel {
  const NodeGameProbeResultModel({
    required this.server,
    this.handshakeMs,
    this.samplesMs = const [],
    this.medianMs,
    this.jitterMs,
    this.error,
    this.attempts = 0,
  });

  final ServerNode server;
  final double? handshakeMs;
  final List<double> samplesMs;
  final double? medianMs;
  final double? jitterMs;
  final String? error;
  final int attempts;

  factory NodeGameProbeResultModel.fromJson(Map<String, dynamic> json) {
    final rawSamples = json['samples_ms'];
    return NodeGameProbeResultModel(
      server: ServerNode.fromJson(
        (json['server'] as Map<String, dynamic>?) ?? const <String, dynamic>{},
      ),
      handshakeMs: (json['handshake_ms'] as num?)?.toDouble(),
      samplesMs: rawSamples is List
          ? rawSamples.whereType<num>().map((n) => n.toDouble()).toList()
          : const [],
      medianMs: (json['median_ms'] as num?)?.toDouble(),
      jitterMs: (json['jitter_ms'] as num?)?.toDouble(),
      error: json['error'] as String?,
      attempts: (json['attempts'] as num?)?.toInt() ?? 0,
    );
  }
}

sealed class GameRecommendationModel {
  const GameRecommendationModel();

  static GameRecommendationModel? fromJson(Map<String, dynamic>? json) {
    if (json == null) return null;
    return switch (json['kind']) {
      'use_vpn' => UseVpnRecommendation(
          nodeIndex: (json['node_index'] as num?)?.toInt() ?? 0,
          pingMs: (json['ping_ms'] as num?)?.toDouble() ?? 0.0,
          deltaMs: (json['delta_ms'] as num?)?.toDouble() ?? 0.0,
        ),
      'keep_direct' => KeepDirectRecommendation(
          directMs: (json['direct_ms'] as num?)?.toDouble() ?? 0.0,
          bestVpnMs: (json['best_vpn_ms'] as num?)?.toDouble(),
          deltaMs: (json['delta_ms'] as num?)?.toDouble(),
        ),
      'no_reachable_path' => const NoReachablePathRecommendation(),
      _ => null,
    };
  }
}

class UseVpnRecommendation extends GameRecommendationModel {
  const UseVpnRecommendation({
    required this.nodeIndex,
    required this.pingMs,
    required this.deltaMs,
  });
  final int nodeIndex;
  final double pingMs;
  final double deltaMs;
}

class KeepDirectRecommendation extends GameRecommendationModel {
  const KeepDirectRecommendation({
    required this.directMs,
    this.bestVpnMs,
    this.deltaMs,
  });
  final double directMs;
  final double? bestVpnMs;
  final double? deltaMs;
}

class NoReachablePathRecommendation extends GameRecommendationModel {
  const NoReachablePathRecommendation();
}

@immutable
class UpdateInfoModel {
  const UpdateInfoModel({
    required this.version,
    required this.releaseDate,
    required this.title,
    required this.changelog,
    required this.downloadUrl,
    required this.fileSizeBytes,
    required this.sha256,
    required this.mandatory,
    required this.minSupportedVersion,
  });

  final String version;
  final String releaseDate;
  final String title;
  final List<String> changelog;
  final String downloadUrl;
  final int fileSizeBytes;
  final String sha256;
  final bool mandatory;
  final String minSupportedVersion;

  bool get hasValidSha256 =>
      sha256.trim().length == 64 && RegExp(r'^[0-9a-fA-F]{64}$').hasMatch(sha256.trim());

  String get formattedSize {
    if (fileSizeBytes <= 0) return '';
    if (fileSizeBytes >= 1024 * 1024) {
      return '${(fileSizeBytes / (1024 * 1024)).toStringAsFixed(1)} MB';
    }
    return '${(fileSizeBytes / 1024).clamp(1, 1024).round()} KB';
  }

  factory UpdateInfoModel.fromJson(Map<String, dynamic> json) {
    final rawLog = json['changelog'];
    return UpdateInfoModel(
      version: (json['version'] as String?) ?? '',
      releaseDate: (json['release_date'] as String?) ?? '',
      title: (json['title'] as String?) ?? '',
      changelog: rawLog is List ? rawLog.whereType<String>().toList() : const [],
      downloadUrl: (json['download_url'] as String?) ?? '',
      fileSizeBytes: (json['file_size_bytes'] as num?)?.toInt() ?? 0,
      sha256: (json['sha256'] as String?) ?? '',
      mandatory: (json['mandatory'] as bool?) ?? false,
      minSupportedVersion: (json['min_supported_version'] as String?) ?? '',
    );
  }

  Map<String, dynamic> toJson() => <String, dynamic>{
        'version': version,
        'release_date': releaseDate,
        'title': title,
        'changelog': changelog,
        'download_url': downloadUrl,
        'file_size_bytes': fileSizeBytes,
        'sha256': sha256,
        'mandatory': mandatory,
        'min_supported_version': minSupportedVersion,
      };
}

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
      'game_catalog_updated' => GameCatalogUpdatedEvent.fromJson(json),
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
          progress: (json['progress'] as num?)?.toDouble(),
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
          notice: json['notice'] as String?,
        ),
      'settings_saved' => SettingsSavedEvent(
          clientConfig: json['client_config'] is Map<String, dynamic>
              ? ClientConfigModel.fromJson(json['client_config'] as Map<String, dynamic>)
              : const ClientConfigModel(),
          startupEnabled: (json['startup_enabled'] as bool?) ?? false,
          warning: json['warning'] as String?,
        ),
      'wg_key_fetched' => WgKeyFetchedEvent(
          privateKey: (json['private_key'] as String?) ?? '',
          publicKey: (json['public_key'] as String?) ?? '',
          expiration: (json['expiration'] as num?)?.toInt() ?? 0,
          address: (json['address'] as String?) ?? '',
          error: json['error'] as String?,
        ),
      'wg_conf_imported' => WgConfImportedEvent(
          privateKey: (json['private_key'] as String?) ?? '',
          address: json['address'] as String?,
          dns: json['dns'] as String?,
          cancelled: (json['cancelled'] as bool?) ?? false,
          error: json['error'] as String?,
        ),
      'conf_exported' => ConfExportedEvent(
          path: json['path'] as String?,
          cancelled: (json['cancelled'] as bool?) ?? false,
          error: json['error'] as String?,
        ),
      'service_repair_status' => ServiceRepairStatusEvent(
          phase: switch (json['phase']) {
            'launching' => ServiceRepairPhase.launching,
            'succeeded' => ServiceRepairPhase.succeeded,
            'failed' => ServiceRepairPhase.failed,
            _ => ServiceRepairPhase.idle,
          },
          error: json['error'] as String?,
          detail: json['detail'] as String?,
        ),
      'update_check_result' => UpdateCheckResultEvent(
          manual: (json['manual'] as bool?) ?? false,
          available: (json['available'] as bool?) ?? false,
          info: json['info'] is Map<String, dynamic>
              ? UpdateInfoModel.fromJson(json['info'] as Map<String, dynamic>)
              : null,
          message: (json['message'] as String?) ?? '',
          error: json['error'] as String?,
        ),
      'update_download_progress' => UpdateDownloadProgressEvent(
          downloadedBytes: (json['downloaded_bytes'] as num?)?.toInt() ?? 0,
          totalBytes: (json['total_bytes'] as num?)?.toInt() ?? 0,
          progress: (json['progress'] as num?)?.toDouble() ?? 0.0,
        ),
      'update_download_finished' => UpdateDownloadFinishedEvent(
          launchedInstaller: (json['launched_installer'] as bool?) ?? false,
          openedBrowserUrl: json['opened_browser_url'] as String?,
          cancelled: (json['cancelled'] as bool?) ?? false,
          error: json['error'] as String?,
        ),
      'game_benchmark_update' => GameBenchmarkUpdateEvent(
          generation: (json['generation'] as num?)?.toInt() ?? 0,
          stage: (json['stage'] as String?) ?? '',
          statusText: json['status_text'] as String?,
          index: (json['index'] as num?)?.toInt(),
          total: (json['total'] as num?)?.toInt(),
          direct: json['direct'] is Map<String, dynamic>
              ? DirectProbeResultModel.fromJson(json['direct'] as Map<String, dynamic>)
              : null,
          nodeResult: json['node_result'] is Map<String, dynamic>
              ? NodeGameProbeResultModel.fromJson(
                  json['node_result'] as Map<String, dynamic>,
                )
              : null,
          recommendation: GameRecommendationModel.fromJson(
            json['recommendation'] as Map<String, dynamic>?,
          ),
          error: json['error'] as String?,
        ),
      'tray_action' => TrayActionEvent(
          action: parseTrayActionKind(json['action'] as String?),
        ),
      'exit_ready' => ExitReadyEvent(error: json['error'] as String?),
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
    this.platform = 'windows',
    this.capabilities = PlatformCapabilitiesModel.desktopDefault,
    this.gameCatalogMeta,
    this.appVersion = '3.4.1',
    this.clientConfig = const ClientConfigModel(),
    this.startupEnabled = false,
    this.gameCatalog = const [],
  });

  final String platform;
  final PlatformCapabilitiesModel capabilities;
  final GameCatalogMetaModel? gameCatalogMeta;
  final bool isLoggedIn;
  final String? account;
  final String appVersion;
  final FreetonThemeMode uiTheme;
  final bool animationsEnabled;
  final List<int>? windowsAccentRgb;
  final UserLocation userLocation;
  final List<ServerNode> servers;
  final WarpSummary? warp;
  final ServiceHealth serviceHealth;
  final TunnelState tunnelState;
  final ClientConfigModel clientConfig;
  final bool startupEnabled;
  final List<GameProfileModel> gameCatalog;

  Color? get windowsAccentColor {
    final rgb = windowsAccentRgb;
    if (rgb == null || rgb.length != 3) return null;
    return Color.fromARGB(255, rgb[0], rgb[1], rgb[2]);
  }

  factory InitStateEvent.fromJson(Map<String, dynamic> json) {
    final rgbRaw = json['windows_accent_rgb'];
    final rgb = rgbRaw is List ? rgbRaw.whereType<num>().map((n) => n.toInt()).toList() : null;
    final catalogRaw = json['game_catalog'];
    final catalog = catalogRaw is List
        ? catalogRaw
            .whereType<Map<String, dynamic>>()
            .map(GameProfileModel.fromJson)
            .toList()
        : const <GameProfileModel>[];
    final theme = FreetonThemeMode.fromWire(json['ui_theme'] as String?);
    final anim = (json['animations_enabled'] as bool?) ?? true;
    final cfg = json['client_config'] is Map<String, dynamic>
        ? ClientConfigModel.fromJson(json['client_config'] as Map<String, dynamic>)
        : ClientConfigModel(uiTheme: theme, animationsEnabled: anim);
    final platform = (json['platform'] as String?) ?? 'windows';
    final capFallback = platform == 'android'
        ? PlatformCapabilitiesModel.androidDefault
        : PlatformCapabilitiesModel.desktopDefault;
    final caps = PlatformCapabilitiesModel.fromJson(
      json['capabilities'] is Map<String, dynamic>
          ? json['capabilities'] as Map<String, dynamic>
          : null,
      fallback: capFallback,
    );
    final meta = json['game_catalog_meta'] is Map<String, dynamic>
        ? GameCatalogMetaModel.fromJson(json['game_catalog_meta'] as Map<String, dynamic>)
        : null;
    return InitStateEvent(
      platform: platform,
      capabilities: caps,
      gameCatalogMeta: meta,
      isLoggedIn: (json['is_logged_in'] as bool?) ?? false,
      account: json['account'] as String?,
      appVersion: (json['app_version'] as String?) ?? '3.4.1',
      uiTheme: theme,
      animationsEnabled: anim,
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
      clientConfig: cfg,
      startupEnabled: (json['startup_enabled'] as bool?) ?? false,
      gameCatalog: catalog,
    );
  }
}

class GameCatalogUpdatedEvent extends BridgeEvent {
  const GameCatalogUpdatedEvent({
    required this.gameCatalog,
    required this.meta,
    this.notice,
  });

  final List<GameProfileModel> gameCatalog;
  final GameCatalogMetaModel meta;
  final String? notice;

  factory GameCatalogUpdatedEvent.fromJson(Map<String, dynamic> json) {
    final catalogRaw = json['game_catalog'];
    final catalog = catalogRaw is List
        ? catalogRaw
            .whereType<Map<String, dynamic>>()
            .map(GameProfileModel.fromJson)
            .toList()
        : const <GameProfileModel>[];
    final meta = json['game_catalog_meta'] is Map<String, dynamic>
        ? GameCatalogMetaModel.fromJson(json['game_catalog_meta'] as Map<String, dynamic>)
        : json['meta'] is Map<String, dynamic>
            ? GameCatalogMetaModel.fromJson(json['meta'] as Map<String, dynamic>)
            : const GameCatalogMetaModel(source: 'bundled', revision: 1, updatedAt: '');
    return GameCatalogUpdatedEvent(
      gameCatalog: catalog,
      meta: meta,
      notice: json['notice'] as String?,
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
  const ScanProgressEvent({required this.text, this.progress});
  final String text;
  final double? progress;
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
    this.notice,
  });
  final WarpSummary? warp;
  final ServerNode? serverNode;
  final String? error;
  final String? notice;
}

class SettingsSavedEvent extends BridgeEvent {
  const SettingsSavedEvent({
    required this.clientConfig,
    required this.startupEnabled,
    this.warning,
  });
  final ClientConfigModel clientConfig;
  final bool startupEnabled;
  final String? warning;
}

class WgKeyFetchedEvent extends BridgeEvent {
  const WgKeyFetchedEvent({
    required this.privateKey,
    required this.publicKey,
    required this.expiration,
    required this.address,
    this.error,
  });
  final String privateKey;
  final String publicKey;
  final int expiration;
  final String address;
  final String? error;
}

class WgConfImportedEvent extends BridgeEvent {
  const WgConfImportedEvent({
    required this.privateKey,
    this.address,
    this.dns,
    this.cancelled = false,
    this.error,
  });
  final String privateKey;
  final String? address;
  final String? dns;
  final bool cancelled;
  final String? error;
}

class ConfExportedEvent extends BridgeEvent {
  const ConfExportedEvent({
    this.path,
    this.cancelled = false,
    this.error,
  });
  final String? path;
  final bool cancelled;
  final String? error;
}

class ServiceRepairStatusEvent extends BridgeEvent {
  const ServiceRepairStatusEvent({
    required this.phase,
    this.error,
    this.detail,
  });
  final ServiceRepairPhase phase;
  final String? error;
  final String? detail;
}

class UpdateCheckResultEvent extends BridgeEvent {
  const UpdateCheckResultEvent({
    required this.manual,
    required this.available,
    this.info,
    required this.message,
    this.error,
  });
  final bool manual;
  final bool available;
  final UpdateInfoModel? info;
  final String message;
  final String? error;
}

class UpdateDownloadProgressEvent extends BridgeEvent {
  const UpdateDownloadProgressEvent({
    required this.downloadedBytes,
    required this.totalBytes,
    required this.progress,
  });
  final int downloadedBytes;
  final int totalBytes;
  final double progress;
}

class UpdateDownloadFinishedEvent extends BridgeEvent {
  const UpdateDownloadFinishedEvent({
    required this.launchedInstaller,
    this.openedBrowserUrl,
    this.cancelled = false,
    this.error,
  });
  final bool launchedInstaller;
  final String? openedBrowserUrl;
  final bool cancelled;
  final String? error;
}

class GameBenchmarkUpdateEvent extends BridgeEvent {
  const GameBenchmarkUpdateEvent({
    required this.generation,
    required this.stage,
    this.statusText,
    this.index,
    this.total,
    this.direct,
    this.nodeResult,
    this.recommendation,
    this.error,
  });
  final int generation;
  final String stage;
  final String? statusText;
  final int? index;
  final int? total;
  final DirectProbeResultModel? direct;
  final NodeGameProbeResultModel? nodeResult;
  final GameRecommendationModel? recommendation;
  final String? error;
}

class TrayActionEvent extends BridgeEvent {
  const TrayActionEvent({this.action});
  final TrayActionKind? action;
}

class ExitReadyEvent extends BridgeEvent {
  const ExitReadyEvent({this.error});
  final String? error;
}

class BridgeErrorEvent extends BridgeEvent {
  const BridgeErrorEvent({required this.command, required this.message});
  final String? command;
  final String message;
}
