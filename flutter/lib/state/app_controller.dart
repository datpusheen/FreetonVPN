import 'dart:async';
import 'dart:ui';

import 'package:flutter/foundation.dart';
import 'package:freeton_flutter/bridge/bridge_client.dart';
import 'package:freeton_flutter/bridge/models.dart';
import 'package:freeton_flutter/theme/freeton_theme.dart';

enum ServerSortMode {
  best('Tối ưu'),
  ping('Ping'),
  load('Tải'),
  name('A-Z');

  const ServerSortMode(this.label);
  final String label;
}

class AppController extends ChangeNotifier {
  AppController(this._transport, {this.enablePolling = true});

  final BridgeTransport _transport;
  final bool enablePolling;

  StreamSubscription<BridgeEvent>? _sub;
  Timer? _pollTimer;
  Timer? _sessionTimer;

  bool initialized = false;
  bool isLoggedIn = false;
  String? activeAccount;
  FreetonThemeMode themeMode = FreetonThemeMode.teal;
  bool animationsEnabled = true;
  Color? windowsAccent;
  UserLocation userLocation = const UserLocation(country: 'VN', lat: 21.0278, lon: 105.8342);
  List<ServerNode> servers = const [];
  ServerNode? selectedServer;
  WarpSummary? warp;
  bool warpBusy = false;
  ServiceHealth serviceHealth = const ServiceHealth(healthy: true);
  TunnelState tunnelState = const TunnelState(status: TunnelStatus.disconnected);
  Duration sessionDuration = Duration.zero;

  bool isScanning = false;
  String? scanStatusText;
  bool isLoggingIn = false;
  bool needsTwoFactor = false;
  String? _pendingSessionId;
  String? loginStatusText;
  NoticeLevel loginStatusLevel = NoticeLevel.info;
  String? loginErrorTitle;
  String? loginErrorMessage;
  String? loginCaptchaMessage;
  String? lastErrorMessage;
  String? lastErrorCommand;
  bool _manualLoginScreen = false;
  int? _activeSessionStartUnix;

  bool get hasAnyProvider => isLoggedIn || warp != null;
  bool get canEnterHome => hasAnyProvider && !_manualLoginScreen;
  bool get showBackOnLogin => hasAnyProvider && _manualLoginScreen;

  Future<void> initialize() async {
    _sub = _transport.events.listen(_handleEvent);
    await _transport.start();
    await _transport.send(const {'type': 'init'});
    if (enablePolling) {
      _pollTimer = Timer.periodic(
        const Duration(milliseconds: 3500),
        (_) => refreshStatus(),
      );
    }
  }

  void _handleEvent(BridgeEvent event) {
    switch (event) {
      case InitStateEvent():
        initialized = true;
        isLoggedIn = event.isLoggedIn;
        activeAccount = event.account;
        themeMode = event.uiTheme;
        animationsEnabled = event.animationsEnabled;
        windowsAccent = event.windowsAccentColor;
        userLocation = event.userLocation;
        servers = event.servers;
        warp = event.warp;
        serviceHealth = event.serviceHealth;
        _updateTunnelState(event.tunnelState);
        selectedServer ??= bestServer(servers);
        if (isLoggedIn && servers.isEmpty) {
          scanServers();
        }
      case ServiceHealthEvent():
        serviceHealth = ServiceHealth(healthy: event.healthy, error: event.error);
      case TunnelStateEvent():
        _updateTunnelState(event.tunnelState);
      case LoginStatusEvent():
        loginStatusText = event.text;
        loginStatusLevel = event.level;
      case LoginNeedsTwoFactorEvent():
        isLoggingIn = false;
        needsTwoFactor = true;
        _pendingSessionId = event.pendingSessionId;
        loginStatusText = 'Tài khoản ${event.account} yêu cầu mã xác thực 2 bước (2FA).';
        loginStatusLevel = NoticeLevel.warning;
      case LoginSuccessEvent():
        isLoggingIn = false;
        needsTwoFactor = false;
        _pendingSessionId = null;
        isLoggedIn = true;
        activeAccount = event.account;
        _manualLoginScreen = false;
        loginErrorTitle = null;
        loginErrorMessage = null;
        loginCaptchaMessage = null;
        loginStatusText = null;
        scanServers();
      case LoginCaptchaRequiredEvent():
        isLoggingIn = false;
        loginCaptchaMessage = event.message;
        loginErrorTitle = 'Cần xác minh CAPTCHA';
        loginErrorMessage = event.message;
      case LoginErrorEvent():
        isLoggingIn = false;
        if (event.detail == 'pending_session_id not found') {
          needsTwoFactor = false;
          _pendingSessionId = null;
        }
        loginErrorTitle = event.title;
        loginErrorMessage = event.message;
        loginStatusText = event.message;
        loginStatusLevel = NoticeLevel.error;
      case LoggedOutEvent():
        isLoggedIn = false;
        activeAccount = null;
        needsTwoFactor = false;
        _pendingSessionId = null;
        servers = event.servers;
        selectedServer = bestServer(servers);
        _manualLoginScreen = false;
      case ScanProgressEvent():
        isScanning = true;
        scanStatusText = event.text;
      case ScanCompleteEvent():
        isScanning = false;
        scanStatusText = event.warning;
        servers = event.servers;
        if (event.userLocation != null) {
          userLocation = event.userLocation!;
        }
        if (selectedServer == null || !servers.any((s) => s.name == selectedServer!.name)) {
          selectedServer = bestServer(servers);
        } else {
          selectedServer = servers.firstWhere((s) => s.name == selectedServer!.name);
        }
      case ScanNeedsLoginEvent():
        isScanning = false;
        isLoggedIn = false;
        activeAccount = null;
        scanStatusText = event.message;
      case ScanErrorEvent():
        isScanning = false;
        scanStatusText = event.message;
        lastErrorMessage = event.message;
        lastErrorCommand = 'scan_servers';
      case PrefsUpdatedEvent():
        themeMode = event.uiTheme;
        animationsEnabled = event.animationsEnabled;
      case WarpUpdatedEvent():
        warpBusy = false;
        if (event.error != null) {
          lastErrorMessage = event.error;
          lastErrorCommand = 'warp';
        } else {
          warp = event.warp;
          if (event.serverNode != null) {
            final updated = servers.where((s) => !s.isWarp).toList()..add(event.serverNode!);
            servers = updated;
            if (selectedServer == null || selectedServer!.isWarp) {
              selectedServer = event.serverNode;
            }
          } else {
            servers = servers.where((s) => !s.isWarp).toList();
            if (selectedServer?.isWarp == true) {
              selectedServer = bestServer(servers);
            }
          }
        }
      case BridgeErrorEvent():
        isLoggingIn = false;
        isScanning = false;
        warpBusy = false;
        if (tunnelState.isConnecting || tunnelState.isDisconnecting) {
          tunnelState = const TunnelState(status: TunnelStatus.disconnected);
        }
        lastErrorMessage = event.message;
        lastErrorCommand = event.command;
    }
    notifyListeners();
  }

  void _updateTunnelState(TunnelState next) {
    var effective = next;
    if (next.isVerified &&
        next.activeTunnel != null &&
        next.livePublicIp == null &&
        tunnelState.isVerified &&
        tunnelState.activeTunnel?.connectedAtUnix == next.activeTunnel!.connectedAtUnix &&
        tunnelState.livePublicIp != null) {
      effective = TunnelState(
        status: next.status,
        activeTunnel: next.activeTunnel,
        reason: next.reason,
        livePublicIp: tunnelState.livePublicIp,
      );
    }
    tunnelState = effective;
    if (effective.isVerified && effective.activeTunnel != null) {
      final startedAt = effective.activeTunnel!.connectedAtUnix;
      if (_sessionTimer == null || _activeSessionStartUnix != startedAt) {
        _sessionTimer?.cancel();
        _activeSessionStartUnix = startedAt;
        _recomputeSessionDuration();
        _sessionTimer = Timer.periodic(const Duration(seconds: 1), (_) {
          _recomputeSessionDuration();
          notifyListeners();
        });
      }
    } else {
      _sessionTimer?.cancel();
      _sessionTimer = null;
      _activeSessionStartUnix = null;
      sessionDuration = Duration.zero;
    }
  }

  void _recomputeSessionDuration() {
    final started = tunnelState.activeTunnel?.connectedAtUnix ?? 0;
    if (started <= 0) {
      sessionDuration = Duration.zero;
      return;
    }
    final now = DateTime.now().millisecondsSinceEpoch ~/ 1000;
    final secs = (now - started).clamp(0, 86400 * 365);
    sessionDuration = Duration(seconds: secs);
  }

  static double scoreServer(ServerNode node) {
    final ping = (node.pingMs != null && node.pingMs!.isFinite && node.pingMs! >= 0)
        ? node.pingMs!
        : 9999.0;
    final load = (node.load != null && node.load!.isFinite) ? node.load! : 50.0;
    return (ping * 0.7) + (load * 0.8);
  }

  static ServerNode? bestServer(List<ServerNode> list) {
    if (list.isEmpty) return null;
    final sorted = List<ServerNode>.from(list)
      ..sort((a, b) => scoreServer(a).compareTo(scoreServer(b)));
    return sorted.first;
  }

  List<ServerNode> filteredServers({
    String query = '',
    String? countryCode,
    ServerSortMode sortMode = ServerSortMode.best,
  }) {
    final q = query.trim().toLowerCase();
    final c = countryCode?.trim().toUpperCase();
    final out = servers.where((s) {
      if (c != null && c.isNotEmpty && s.country.toUpperCase() != c) {
        return false;
      }
      if (q.isEmpty) return true;
      return s.name.toLowerCase().contains(q) ||
          s.city.toLowerCase().contains(q) ||
          s.country.toLowerCase().contains(q) ||
          s.domain.toLowerCase().contains(q);
    }).toList();

    out.sort((a, b) {
      return switch (sortMode) {
        ServerSortMode.best => scoreServer(a).compareTo(scoreServer(b)),
        ServerSortMode.ping => ((a.pingMs ?? 9999.0)).compareTo(b.pingMs ?? 9999.0),
        ServerSortMode.load => ((a.load ?? 999.0)).compareTo(b.load ?? 999.0),
        ServerSortMode.name => a.name.compareTo(b.name),
      };
    });
    return out;
  }

  Future<void> login(String username, String password, String twoFactor) async {
    isLoggingIn = true;
    loginErrorTitle = null;
    loginErrorMessage = null;
    loginCaptchaMessage = null;
    notifyListeners();
    await _transport.send({
      'type': 'srp_login',
      'username': username,
      'password': password,
      'two_factor': twoFactor,
      'pending_session_id': _pendingSessionId,
    });
  }

  void resetTwoFactor() {
    needsTwoFactor = false;
    _pendingSessionId = null;
    loginStatusText = null;
    loginErrorTitle = null;
    loginErrorMessage = null;
    notifyListeners();
  }

  void clearError() {
    lastErrorMessage = null;
    lastErrorCommand = null;
    notifyListeners();
  }

  Future<void> restartBridge() async {
    clearError();
    await _transport.restart();
    await _transport.send(const {'type': 'init'});
  }

  void openLoginFromAccounts() {
    _manualLoginScreen = true;
    notifyListeners();
  }

  void closeLoginOverride() {
    _manualLoginScreen = false;
    notifyListeners();
  }

  Future<void> logout() async {
    await _transport.send(const {'type': 'logout'});
  }

  Future<void> scanServers() async {
    if (isScanning) return;
    isScanning = true;
    notifyListeners();
    await _transport.send({
      'type': 'scan_servers',
      'fetch_location': !tunnelState.isRunning && !tunnelState.isConnecting,
    });
  }

  Future<void> refreshStatus() async {
    if (tunnelState.isConnecting || tunnelState.isDisconnecting) return;
    await _transport.send(const {'type': 'refresh_status'});
  }

  Future<void> toggleVpn() async {
    if (tunnelState.isConnecting || tunnelState.isDisconnecting) return;
    if (tunnelState.isRunning) {
      await disconnect();
      return;
    }
    final target = selectedServer ?? bestServer(servers);
    if (target == null) {
      lastErrorMessage = 'Chưa có máy chủ khả dụng để kết nối.';
      lastErrorCommand = 'connect';
      notifyListeners();
      return;
    }
    await selectAndConnect(target);
  }

  Future<void> selectAndConnect(ServerNode server) async {
    selectedServer = server;
    lastErrorMessage = null;
    lastErrorCommand = null;
    tunnelState = const TunnelState(status: TunnelStatus.connecting);
    notifyListeners();
    await _transport.send({
      'type': 'connect',
      'server': server.toJson(),
    });
  }

  Future<void> disconnect() async {
    tunnelState = TunnelState(
      status: TunnelStatus.disconnecting,
      activeTunnel: tunnelState.activeTunnel,
    );
    notifyListeners();
    await _transport.send(const {'type': 'disconnect'});
  }

  Future<void> setThemeMode(FreetonThemeMode mode) async {
    themeMode = mode;
    notifyListeners();
    await _transport.send({
      'type': 'update_ui_prefs',
      'ui_theme': mode.wireName,
    });
  }

  Future<void> setAnimationsEnabled(bool enabled) async {
    animationsEnabled = enabled;
    notifyListeners();
    await _transport.send({
      'type': 'update_ui_prefs',
      'animations_enabled': enabled,
    });
  }

  Future<void> registerWarp() async {
    warpBusy = true;
    notifyListeners();
    await _transport.send(const {'type': 'warp_register'});
  }

  Future<void> deleteWarp() async {
    warpBusy = true;
    notifyListeners();
    await _transport.send(const {'type': 'warp_delete'});
  }

  Future<void> disposeController() async {
    _pollTimer?.cancel();
    _sessionTimer?.cancel();
    await _sub?.cancel();
    await _transport.dispose();
  }
}
