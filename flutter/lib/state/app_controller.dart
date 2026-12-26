import 'dart:async';
import 'dart:ui';

import 'package:flutter/foundation.dart';
import 'package:freeton_flutter/bridge/bridge_client.dart';
import 'package:freeton_flutter/bridge/models.dart';
import 'package:freeton_flutter/platform/platform_profile.dart';
import 'package:freeton_flutter/theme/freeton_theme.dart';

enum ServerSortMode {
  best('Tối ưu'),
  ping('Ping'),
  load('Tải'),
  name('A-Z');

  const ServerSortMode(this.label);
  final String label;
}

class DevModeTapTracker {
  int _count = 0;
  DateTime? _lastTapAt;

  void reset() {
    _count = 0;
    _lastTapAt = null;
  }

  bool registerTap([DateTime? now]) {
    final ts = now ?? DateTime.now();
    final within =
        _lastTapAt != null && ts.difference(_lastTapAt!) <= const Duration(seconds: 3);
    _count = within ? _count + 1 : 1;
    _lastTapAt = ts;
    if (_count >= 10) {
      reset();
      return true;
    }
    return false;
  }
}

class AppController extends ChangeNotifier {
  AppController(this._transport, {this.enablePolling = true});

  final BridgeTransport _transport;
  final bool enablePolling;

  StreamSubscription<BridgeEvent>? _sub;
  Timer? _pollTimer;
  Timer? _sessionTimer;
  Timer? _autoUpdateTimer;
  Timer? _scanHideTimer;
  final _trayActionCtrl = StreamController<TrayActionKind>.broadcast();
  final _devTapTracker = DevModeTapTracker();

  Stream<TrayActionKind> get trayActions => _trayActionCtrl.stream;

  bool initialized = false;
  bool isLoggedIn = false;
  String? activeAccount;
  String appVersion = '3.4.1';
  FreetonThemeMode themeMode = FreetonThemeMode.teal;
  bool animationsEnabled = true;
  Color? windowsAccent;
  UserLocation userLocation = const UserLocation(country: 'VN', lat: 21.0278, lon: 105.8342);
  List<ServerNode> servers = const [];
  ServerNode? selectedServer;
  WarpSummary? warp;
  bool warpBusy = false;
  String? warpNotice;
  ServiceHealth serviceHealth = const ServiceHealth(healthy: true);
  TunnelState tunnelState = const TunnelState(status: TunnelStatus.disconnected);
  Duration sessionDuration = Duration.zero;
  ClientConfigModel clientConfig = const ClientConfigModel();
  bool startupEnabled = false;
  String platformName = 'windows';
  PlatformCapabilitiesModel capabilities = PlatformCapabilitiesModel.desktopDefault;
  GameCatalogMetaModel? gameCatalogMeta;
  bool gameCatalogRefreshing = false;
  String? gameCatalogNotice;
  int mobileTabIndex = 0;
  Set<String> _gamePlatformFilter = <String>{};
  bool _gamePlatformFilterCustomized = false;
  List<GameProfileModel> gameCatalog = const [];

  bool isScanning = false;
  bool scanBannerVisible = false;
  String? scanStatusText;
  double? scanProgress;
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
  ErrorDetailInfo? errorDetail;
  bool _manualLoginScreen = false;
  int? _activeSessionStartUnix;

  // Settings / WG state
  bool settingsSaving = false;
  String? settingsNotice;
  bool settingsNoticeIsError = false;
  bool fetchingWgKey = false;
  bool importingWgConf = false;
  WgConfImportedEvent? lastImportedWgConf;
  WgKeyFetchedEvent? lastFetchedWgKey;
  bool exportingConf = false;
  String? exportNotice;

  // Service repair state
  ServiceRepairPhase repairPhase = ServiceRepairPhase.idle;
  String? repairError;
  String? repairDetail;

  // Auto-updater state
  bool updateChecking = false;
  String? updateCheckMessage;
  UpdateInfoModel? availableUpdate;
  bool updateDialogOpen = false;
  bool updateDownloading = false;
  int updateDownloadedBytes = 0;
  int updateTotalBytes = 0;
  double updateProgress = 0.0;
  String? updateError;

  // Game Mode state
  int gameStep = 0; // 0: SelectGame, 1: SelectServer, 2: Benchmark
  String gameSearchQuery = '';
  String selectedGameId = 'valorant';
  String selectedGameServerId = 'ap-hongkong';
  GameRegionGroup? gameRegionFilter = GameRegionGroup.asia;
  bool gameScanning = false;
  int gameGeneration = 0;
  String gameStatusText = '';
  int gameProgressDone = 0;
  int gameProgressTotal = 0;
  DirectProbeResultModel? gameDirectResult;
  List<NodeGameProbeResultModel> gameNodeResults = const [];
  GameRecommendationModel? gameRecommendation;
  String? gameError;
  bool pendingGameScanAfterDisconnect = false;

  bool get hasAnyProvider => isLoggedIn || warp != null;
  bool get canEnterHome => hasAnyProvider && !_manualLoginScreen;
  bool get showBackOnLogin => hasAnyProvider && _manualLoginScreen;
  bool get debugMode => clientConfig.debugMode;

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
        platformName = event.platform;
        capabilities = event.capabilities;
        gameCatalogMeta = event.gameCatalogMeta;
        isLoggedIn = event.isLoggedIn;
        activeAccount = event.account;
        appVersion = event.appVersion;
        themeMode = event.uiTheme;
        animationsEnabled = event.animationsEnabled;
        windowsAccent = event.windowsAccentColor;
        userLocation = event.userLocation;
        servers = event.servers;
        warp = event.warp;
        serviceHealth = event.serviceHealth;
        clientConfig = event.clientConfig.copyWith(
          uiTheme: event.uiTheme,
          animationsEnabled: event.animationsEnabled,
        );
        startupEnabled = event.startupEnabled;
        if (event.gameCatalog.isNotEmpty) {
          gameCatalog = event.gameCatalog;
          _syncSelectedGameAfterCatalogChange();
        }
        final looksLikeLegacyBridge = event.platform == 'windows' &&
            event.gameCatalog.isNotEmpty &&
            event.gameCatalogMeta == null &&
            event.gameCatalog.every((g) => g.platforms.isEmpty);
        if (looksLikeLegacyBridge) {
          gameCatalogNotice =
              'Tiến trình freeton-bridge.exe đang là bản cũ (thiếu nhãn nền tảng PC/Mobile). Hãy build lại freeton-bridge hoặc cài đặt lại bản 3.4.1.';
        } else {
          gameCatalogNotice = null;
        }
        _updateTunnelState(event.tunnelState);
        selectedServer ??= bestServer(servers);
        if (isLoggedIn && servers.isEmpty) {
          scanServers();
        }
        if (enablePolling && clientConfig.autoCheckUpdate && _autoUpdateTimer == null) {
          _autoUpdateTimer = Timer(const Duration(seconds: 3), () {
            checkForUpdates(manual: false);
          });
        }
        if (enablePolling) {
          unawaited(refreshGameCatalog(force: false));
        }
      case GameCatalogUpdatedEvent():
        gameCatalogRefreshing = false;
        gameCatalogMeta = event.meta;
        if (event.gameCatalog.isNotEmpty) {
          gameCatalog = event.gameCatalog;
          _syncSelectedGameAfterCatalogChange();
        }
        gameCatalogNotice = event.notice;
      case ServiceHealthEvent():
        serviceHealth = ServiceHealth(healthy: event.healthy, error: event.error);
        if (event.healthy && repairPhase == ServiceRepairPhase.launching) {
          repairPhase = ServiceRepairPhase.succeeded;
          repairError = null;
        }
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
        if (clientConfig.debugMode && event.detail.isNotEmpty) {
          errorDetail = ErrorDetailInfo(
            title: event.title,
            message: event.message,
            detail: event.detail,
          );
        }
      case LoggedOutEvent():
        isLoggedIn = false;
        activeAccount = null;
        needsTwoFactor = false;
        _pendingSessionId = null;
        servers = event.servers;
        selectedServer = bestServer(servers);
        _manualLoginScreen = false;
      case ScanProgressEvent():
        _scanHideTimer?.cancel();
        isScanning = true;
        scanBannerVisible = true;
        scanStatusText = event.text;
        scanProgress = event.progress;
      case ScanCompleteEvent():
        _scanHideTimer?.cancel();
        isScanning = false;
        scanProgress = 1.0;
        scanStatusText = event.warning ??
            '● Hoàn tất! Đã cập nhật ${event.servers.length} máy chủ.';
        if (enablePolling) {
          scanBannerVisible = true;
          _scanHideTimer = Timer(const Duration(milliseconds: 1400), () {
            scanBannerVisible = false;
            notifyListeners();
          });
        } else {
          scanBannerVisible = false;
        }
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
        _scanHideTimer?.cancel();
        isScanning = false;
        scanBannerVisible = false;
        scanProgress = null;
        isLoggedIn = false;
        activeAccount = null;
        scanStatusText = event.message;
      case ScanErrorEvent():
        _scanHideTimer?.cancel();
        isScanning = false;
        scanBannerVisible = false;
        scanProgress = null;
        scanStatusText = event.message;
        lastErrorMessage = event.message;
        lastErrorCommand = 'scan_servers';
        if (clientConfig.debugMode && event.detail.isNotEmpty) {
          errorDetail = ErrorDetailInfo(
            title: 'Lỗi quét máy chủ',
            message: event.message,
            detail: event.detail,
          );
        }
      case PrefsUpdatedEvent():
        themeMode = event.uiTheme;
        animationsEnabled = event.animationsEnabled;
        clientConfig = clientConfig.copyWith(
          uiTheme: event.uiTheme,
          animationsEnabled: event.animationsEnabled,
        );
      case WarpUpdatedEvent():
        warpBusy = false;
        if (event.error != null) {
          warpNotice = event.error;
          lastErrorMessage = event.error;
          lastErrorCommand = 'warp';
        } else {
          warpNotice = event.notice;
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
      case SettingsSavedEvent():
        settingsSaving = false;
        clientConfig = event.clientConfig;
        themeMode = event.clientConfig.uiTheme;
        animationsEnabled = event.clientConfig.animationsEnabled;
        startupEnabled = event.startupEnabled;
        settingsNoticeIsError = event.warning != null;
        settingsNotice = event.warning ?? 'Đã lưu & áp dụng cài đặt!';
      case WgKeyFetchedEvent():
        fetchingWgKey = false;
        if (event.error != null) {
          settingsNoticeIsError = true;
          settingsNotice = 'Không thể cấp Key WireGuard: ${event.error}';
        } else {
          lastFetchedWgKey = event;
          clientConfig = clientConfig.copyWith(
            privateKey: event.privateKey,
            publicKey: event.publicKey,
            expiration: event.expiration,
            address: event.address.isNotEmpty ? event.address : clientConfig.address,
          );
          settingsNoticeIsError = false;
          settingsNotice = 'Đã cấp Key WireGuard mới thành công!';
        }
      case WgConfImportedEvent():
        importingWgConf = false;
        if (event.error != null) {
          settingsNoticeIsError = true;
          settingsNotice = event.error;
        } else if (!event.cancelled) {
          lastImportedWgConf = event;
          settingsNoticeIsError = false;
          settingsNotice = 'Đã đọc thông số từ .conf — bấm "Lưu & Áp dụng" để ghi nhận.';
        }
      case ConfExportedEvent():
        exportingConf = false;
        if (event.error != null) {
          exportNotice = 'Lỗi xuất .conf: ${event.error}';
        } else if (!event.cancelled && event.path != null) {
          exportNotice = 'Đã xuất cấu hình tới ${event.path}';
        }
      case ServiceRepairStatusEvent():
        repairPhase = event.phase;
        repairError = event.error;
        repairDetail = event.detail;
      case UpdateCheckResultEvent():
        updateChecking = false;
        updateCheckMessage = event.message;
        if (event.available && event.info != null) {
          availableUpdate = event.info;
          updateError = null;
          updateDialogOpen = true;
        } else if (event.manual && event.error != null) {
          updateError = event.error;
        }
      case UpdateDownloadProgressEvent():
        updateDownloading = true;
        updateDownloadedBytes = event.downloadedBytes;
        updateTotalBytes = event.totalBytes;
        updateProgress = event.progress;
      case UpdateDownloadFinishedEvent():
        updateDownloading = false;
        if (event.cancelled) {
          updateCheckMessage = 'Đã hủy tải bản cập nhật.';
        } else if (event.error != null) {
          updateError = event.error;
        } else if (event.launchedInstaller || event.openedBrowserUrl != null) {
          updateDialogOpen = false;
        }
      case GameBenchmarkUpdateEvent():
        if (event.generation == gameGeneration) {
          _handleGameBenchmarkEvent(event);
        }
      case TrayActionEvent():
        if (event.action != null && !_trayActionCtrl.isClosed) {
          _trayActionCtrl.add(event.action!);
        }
      case ExitReadyEvent():
        break;
      case BridgeErrorEvent():
        if (event.command == 'save_settings') {
          settingsSaving = false;
          settingsNoticeIsError = true;
          settingsNotice = event.message;
          break;
        }
        final isTransportError = event.command == null ||
            event.command == 'process' ||
            event.command == 'start' ||
            event.command == 'stdout';
        _scanHideTimer?.cancel();
        isLoggingIn = false;
        isScanning = false;
        scanBannerVisible = false;
        scanProgress = null;
        warpBusy = false;
        if (isTransportError && settingsSaving) {
          settingsSaving = false;
          settingsNoticeIsError = true;
          settingsNotice = event.message;
        }
        fetchingWgKey = false;
        importingWgConf = false;
        exportingConf = false;
        if ((isTransportError ||
                event.command == 'connect' ||
                event.command == 'disconnect') &&
            (tunnelState.isConnecting || tunnelState.isDisconnecting)) {
          tunnelState = const TunnelState(status: TunnelStatus.disconnected);
        }
        lastErrorMessage = event.message;
        lastErrorCommand = event.command;
    }
    notifyListeners();
  }

  void _handleGameBenchmarkEvent(GameBenchmarkUpdateEvent event) {
    if (event.statusText != null) {
      gameStatusText = event.statusText!;
    }
    if (event.index != null) {
      gameProgressDone = event.index!;
    }
    if (event.total != null) {
      gameProgressTotal = event.total!;
    }
    switch (event.stage) {
      case 'direct_complete':
        gameDirectResult = event.direct;
      case 'node_complete':
        if (event.nodeResult != null) {
          final updated = List<NodeGameProbeResultModel>.from(gameNodeResults)
            ..add(event.nodeResult!);
          gameNodeResults = updated;
        }
      case 'finished':
        gameScanning = false;
        if (event.direct != null) {
          gameDirectResult = event.direct;
        }
        final sorted = List<NodeGameProbeResultModel>.from(gameNodeResults);
        sortGameNodeResults(sorted);
        gameNodeResults = sorted;
        gameRecommendation = event.recommendation;
      case 'error':
        gameScanning = false;
        gameError = event.error ?? 'Lỗi khi đo ping Game Mode.';
    }
  }

  static void sortGameNodeResults(List<NodeGameProbeResultModel> list) {
    list.sort((a, b) {
      final am = a.medianMs;
      final bm = b.medianMs;
      if (am == null && bm == null) return 0;
      if (am == null) return 1;
      if (bm == null) return -1;
      final aScore = am + (a.jitterMs ?? 0) * 0.25;
      final bScore = bm + (b.jitterMs ?? 0) * 0.25;
      return aScore.compareTo(bScore);
    });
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
    if (pendingGameScanAfterDisconnect &&
        effective.status == TunnelStatus.disconnected) {
      pendingGameScanAfterDisconnect = false;
      startGameBenchmark();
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
      if (c != null && c.isNotEmpty) {
        if (c == '__WARP__') {
          if (!s.isWarp) return false;
        } else if (s.country.toUpperCase() != c) {
          return false;
        }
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
    _scanHideTimer?.cancel();
    isScanning = true;
    scanBannerVisible = true;
    scanProgress = null;
    scanStatusText = '● Đang bắt đầu quét máy chủ...';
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
    if (tunnelState.isDisconnecting) return;
    if (tunnelState.isRunning || tunnelState.isConnecting) {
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
    warpNotice = null;
    notifyListeners();
    await _transport.send(const {'type': 'warp_register'});
  }

  Future<void> importWarpConf() async {
    warpBusy = true;
    warpNotice = null;
    notifyListeners();
    await _transport.send(const {'type': 'import_warp_conf'});
  }

  Future<void> deleteWarp() async {
    warpBusy = true;
    warpNotice = null;
    notifyListeners();
    await _transport.send(const {'type': 'warp_delete'});
  }

  Future<bool> registerDevModeTap() async {
    if (_devTapTracker.registerTap()) {
      final toggled = clientConfig.copyWith(debugMode: !clientConfig.debugMode);
      await saveSettings(toggled);
      return true;
    }
    return false;
  }

  void clearSettingsNotice() {
    if (settingsNotice != null || settingsNoticeIsError) {
      settingsNotice = null;
      settingsNoticeIsError = false;
      notifyListeners();
    }
  }

  Future<void> saveSettings(
    ClientConfigModel config, {
    bool? newStartupEnabled,
  }) async {
    settingsSaving = true;
    settingsNotice = null;
    settingsNoticeIsError = false;
    clientConfig = config;
    themeMode = config.uiTheme;
    animationsEnabled = config.animationsEnabled;
    notifyListeners();
    await _transport.send({
      'type': 'save_settings',
      'private_key': config.privateKey,
      'address': config.address,
      'dns': config.dns,
      'port': config.port,
      'animations_enabled': config.animationsEnabled,
      'auto_check_update': config.autoCheckUpdate,
      'debug_mode': config.debugMode,
      'custom_update_url': config.customUpdateUrl,
      'allow_lan_access': config.allowLanAccess,
      'excluded_ips': config.excludedIps,
      'ui_theme': config.uiTheme.wireName,
      'startup_enabled': ?newStartupEnabled,
      'start_minimized': config.startMinimized,
    });
  }

  Future<void> fetchWgKey() async {
    fetchingWgKey = true;
    settingsNotice = null;
    notifyListeners();
    await _transport.send(const {'type': 'fetch_wg_key'});
  }

  Future<void> importWgConf() async {
    importingWgConf = true;
    settingsNotice = null;
    notifyListeners();
    await _transport.send(const {'type': 'import_wg_conf'});
  }

  Future<void> exportWgConf(ServerNode server) async {
    exportingConf = true;
    exportNotice = null;
    notifyListeners();
    await _transport.send({
      'type': 'export_wg_conf',
      'server': server.toJson(),
    });
  }

  Future<void> repairService() async {
    if (repairPhase == ServiceRepairPhase.launching) return;
    repairPhase = ServiceRepairPhase.launching;
    repairError = null;
    repairDetail = null;
    notifyListeners();
    await _transport.send(const {'type': 'repair_service'});
  }

  Future<void> checkForUpdates({bool manual = true, String? customUrl}) async {
    if (updateChecking) return;
    updateChecking = true;
    if (manual) {
      updateCheckMessage = 'Đang kiểm tra bản cập nhật...';
    }
    notifyListeners();
    await _transport.send({
      'type': 'check_update',
      'manual': manual,
      if (customUrl != null && customUrl.trim().isNotEmpty) 'custom_url': customUrl.trim(),
    });
  }

  Future<void> downloadUpdate(UpdateInfoModel info) async {
    updateDownloading = true;
    updateDownloadedBytes = 0;
    updateTotalBytes = info.fileSizeBytes;
    updateProgress = 0.0;
    updateError = null;
    notifyListeners();
    await _transport.send({
      'type': 'download_update',
      'info': info.toJson(),
    });
  }

  Future<void> cancelUpdateDownload() async {
    updateDownloading = false;
    updateDialogOpen = false;
    notifyListeners();
    await _transport.send(const {'type': 'cancel_update_download'});
  }

  void dismissUpdateDialog() {
    updateDialogOpen = false;
    notifyListeners();
  }

  void clearErrorDetail() {
    errorDetail = null;
    notifyListeners();
  }

  void openGameModeReset() {
    gameStep = 0;
    gameSearchQuery = '';
    if (gameCatalog.isNotEmpty &&
        !gameCatalog.any((g) => g.id == selectedGameId)) {
      selectedGameId = gameCatalog.first.id;
    }
    notifyListeners();
  }

  void selectGameProfile(String gameId) {
    selectedGameId = gameId;
    final profile = gameCatalog.where((g) => g.id == gameId).firstOrNull;
    if (profile != null && profile.servers.isNotEmpty) {
      selectedGameServerId = profile.servers.first.id;
    }
    gameRegionFilter = GameRegionGroup.asia;
    gameStep = 1;
    notifyListeners();
  }

  void setGameRegionFilter(GameRegionGroup? region) {
    gameRegionFilter = region;
    notifyListeners();
  }

  void selectGameServerAndStart(String serverId) {
    selectedGameServerId = serverId;
    gameStep = 2;
    notifyListeners();
    if (!tunnelState.isRunning && !tunnelState.isConnecting) {
      startGameBenchmark();
    }
  }

  void gameModeGoBack() {
    if (gameStep == 2) {
      if (gameScanning) {
        cancelGameBenchmark();
      }
      gameStep = 1;
      notifyListeners();
    } else if (gameStep == 1) {
      gameStep = 0;
      notifyListeners();
    }
  }

  Future<void> startGameBenchmark() async {
    final usable = servers
        .where(
          (s) => s.entryIp.trim().isNotEmpty && s.x25519PublicKey.trim().isNotEmpty,
        )
        .toList();
    if (usable.isEmpty) {
      gameError = 'Không tìm thấy node WireGuard khả dụng trong danh sách máy chủ.';
      notifyListeners();
      return;
    }
    gameGeneration += 1;
    final gen = gameGeneration;
    pendingGameScanAfterDisconnect = false;
    gameScanning = true;
    gameDirectResult = null;
    gameNodeResults = const [];
    gameRecommendation = null;
    gameError = null;
    gameProgressDone = 0;
    gameProgressTotal = usable.length.clamp(1, 10);
    gameStatusText = 'Đang chuẩn bị đo ping Game Mode...';
    notifyListeners();
    await _transport.send({
      'type': 'start_game_benchmark',
      'generation': gen,
      'game_id': selectedGameId,
      'server_id': selectedGameServerId,
      'candidates': usable.map((s) => s.toJson()).toList(),
      'user_location': [userLocation.lat, userLocation.lon],
    });
  }

  Future<void> disconnectAndStartGameBenchmark() async {
    if (tunnelState.isConnecting || tunnelState.isDisconnecting) return;
    if (!tunnelState.isRunning) {
      await startGameBenchmark();
      return;
    }
    pendingGameScanAfterDisconnect = true;
    await disconnect();
  }

  Future<void> cancelGameBenchmark() async {
    pendingGameScanAfterDisconnect = false;
    if (!gameScanning) return;
    final cancelledGen = gameGeneration;
    gameGeneration += 1;
    gameScanning = false;
    gameStatusText = 'Đã dừng đo ping.';
    notifyListeners();
    await _transport.send({
      'type': 'cancel_game_benchmark',
      'generation': cancelledGen,
    });
  }

  void _syncSelectedGameAfterCatalogChange() {
    if (gameCatalog.isEmpty) return;
    final matchedGame =
        gameCatalog.where((g) => g.id == selectedGameId).firstOrNull ?? gameCatalog.first;
    selectedGameId = matchedGame.id;
    if (matchedGame.servers.isNotEmpty) {
      final matchedSrv =
          matchedGame.servers.where((s) => s.id == selectedGameServerId).firstOrNull ??
              matchedGame.servers.first;
      selectedGameServerId = matchedSrv.id;
    }
  }

  String get defaultGamePlatformTag => platformName == 'android' ? 'mobile' : 'pc';

  Set<String> get activeGamePlatformFilter =>
      (_gamePlatformFilterCustomized && _gamePlatformFilter.isNotEmpty)
          ? _gamePlatformFilter
          : <String>{defaultGamePlatformTag};

  bool isGamePlatformSelected(String tag) => activeGamePlatformFilter.contains(tag);

  bool get isGamePlatformFilterCustom =>
      activeGamePlatformFilter.length != 1 ||
      !activeGamePlatformFilter.contains(defaultGamePlatformTag);

  void toggleGamePlatformFilter(String tag) {
    final next = Set<String>.from(activeGamePlatformFilter);
    if (next.contains(tag)) {
      if (next.length <= 1) return; // Always keep at least 1 platform checked.
      next.remove(tag);
    } else {
      next.add(tag);
    }
    _gamePlatformFilter = next;
    _gamePlatformFilterCustomized = true;
    notifyListeners();
  }

  void setMobileTab(int index) {
    final clamped = index.clamp(0, 3);
    if (mobileTabIndex == clamped) return;
    mobileTabIndex = clamped;
    notifyListeners();
  }

  Future<void> refreshGameCatalog({bool force = true}) async {
    if (force) {
      gameCatalogRefreshing = true;
      gameCatalogNotice = null;
      notifyListeners();
    }
    await _transport.send({
      'type': 'refresh_game_catalog',
      'force': force,
    });
  }

  Future<void> importConfContent({
    required String kind,
    required String content,
  }) async {
    await _transport.send({
      'type': 'import_conf_content',
      'kind': kind,
      'content': content,
    });
  }

  Future<void> openUrl(String url) async {
    await _transport.send({'type': 'open_url', 'url': url});
  }

  Future<void> openLogFolder() async {
    await _transport.send(const {'type': 'open_log_folder'});
  }

  Future<void> openRealtimeLogCli() async {
    await _transport.send(const {'type': 'open_realtime_log_cli'});
  }

  Future<void> startTray() async {
    await _transport.send(const {'type': 'start_tray'});
  }

  Future<void> shutdownOnExit() async {
    await _transport.send(const {'type': 'shutdown_on_exit'});
  }

  Future<void> disposeController() async {
    _pollTimer?.cancel();
    _sessionTimer?.cancel();
    _autoUpdateTimer?.cancel();
    _scanHideTimer?.cancel();
    if (!_trayActionCtrl.isClosed) {
      await _trayActionCtrl.close();
    }
    await _sub?.cancel();
    await _transport.dispose();
  }
}
