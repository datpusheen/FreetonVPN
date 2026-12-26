import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:freeton_flutter/state/app_controller.dart';
import 'package:freeton_flutter/ui/accounts_sheet.dart';
import 'package:freeton_flutter/ui/dialogs.dart';
import 'package:freeton_flutter/ui/game_mode_screen.dart';
import 'package:freeton_flutter/ui/home_screen.dart';
import 'package:freeton_flutter/ui/login_screen.dart';
import 'package:freeton_flutter/ui/motion.dart';
import 'package:freeton_flutter/ui/server_drawer_screen.dart';
import 'package:freeton_flutter/ui/settings_sheet.dart';

/// Mobile Material 3 shell with 4-tab bottom NavigationBar, minimal top bar,
/// SafeArea, PopScope back-to-home handling, and TickerMode pause for idle GPU/CPU.
/// Has zero dependency on `window_manager` or desktop APIs.
class MobileShell extends StatefulWidget {
  const MobileShell({
    super.key,
    required this.controller,
    this.loginBuilder,
    this.onOpenAccounts,
  });

  final AppController controller;
  final WidgetBuilder? loginBuilder;
  final VoidCallback? onOpenAccounts;

  @override
  State<MobileShell> createState() => _MobileShellState();
}

class _MobileShellState extends State<MobileShell>
    with WidgetsBindingObserver, TickerProviderStateMixin {
  static const Animation<double> _identityOpacity = AlwaysStoppedAnimation<double>(1.0);
  static const Animation<Offset> _identityOffset = AlwaysStoppedAnimation<Offset>(Offset.zero);
  static const Animation<double> _identityScale = AlwaysStoppedAnimation<double>(1.0);

  bool _isResumed = true;
  bool _showingUpdateDialog = false;
  bool _showingErrorDialog = false;
  late final AnimationController _tabAnimCtrl;
  late final CurvedAnimation _tabCurve;
  late final Animation<double> _inScaleAnim;
  late final Animation<double> _outOpacityAnim;
  late final Animation<Offset> _inSlideForward;
  late final Animation<Offset> _inSlideBackward;
  late final Animation<Offset> _outSlideForward;
  late final Animation<Offset> _outSlideBackward;
  late Widget _homeTab;
  late Widget _serverTab;
  late Widget _gameTab;
  late Widget _settingsTab;
  late int _activeTab;
  int? _previousTab;
  int _tabDirection = 1;

  void _initTabWidgets() {
    final ctrl = widget.controller;
    _homeTab = HomeScreen(
      controller: ctrl,
      onOpenDrawer: () => _selectTab(1),
    );
    _serverTab = ServerDrawerScreen(
      controller: ctrl,
      embeddedInTab: true,
      onConnectedNavigateHome: () => _selectTab(0),
    );
    _gameTab = GameModeScreen(
      controller: ctrl,
      embeddedInTab: true,
      onConnectedNavigateHome: () => _selectTab(0),
    );
    _settingsTab = SettingsScreen(
      controller: ctrl,
      embeddedInTab: true,
    );
  }

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    final lifecycle = WidgetsBinding.instance.lifecycleState;
    _isResumed = lifecycle == null || lifecycle == AppLifecycleState.resumed;
    _activeTab = widget.controller.mobileTabIndex;
    _initTabWidgets();
    _tabAnimCtrl = AnimationController(
      vsync: this,
      duration: FreetonMotion.medium,
      value: 1.0,
    );
    _tabCurve = CurvedAnimation(
      parent: _tabAnimCtrl,
      curve: FreetonMotion.emphasized,
    );
    _inScaleAnim = Tween<double>(begin: 0.985, end: 1.0).animate(_tabCurve);
    _outOpacityAnim = Tween<double>(begin: 1.0, end: 0.0).animate(_tabCurve);
    _inSlideForward = Tween<Offset>(
      begin: const Offset(0.045, 0),
      end: Offset.zero,
    ).animate(_tabCurve);
    _inSlideBackward = Tween<Offset>(
      begin: const Offset(-0.045, 0),
      end: Offset.zero,
    ).animate(_tabCurve);
    _outSlideForward = Tween<Offset>(
      begin: Offset.zero,
      end: const Offset(-0.03, 0),
    ).animate(_tabCurve);
    _outSlideBackward = Tween<Offset>(
      begin: Offset.zero,
      end: const Offset(0.03, 0),
    ).animate(_tabCurve);
    _tabAnimCtrl.addStatusListener((status) {
      if (status == AnimationStatus.completed && _previousTab != null && mounted) {
        setState(() => _previousTab = null);
      }
    });
    widget.controller.addListener(_onControllerChanged);
  }

  @override
  void didUpdateWidget(covariant MobileShell oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.controller != widget.controller) {
      oldWidget.controller.removeListener(_onControllerChanged);
      widget.controller.addListener(_onControllerChanged);
      _activeTab = widget.controller.mobileTabIndex;
      _previousTab = null;
      _tabAnimCtrl.stop();
      _tabAnimCtrl.value = 1.0;
      _initTabWidgets();
    }
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    final nextResumed = state == AppLifecycleState.resumed;
    if (nextResumed != _isResumed && mounted) {
      setState(() => _isResumed = nextResumed);
    }
  }

  void _transitionToTab(int nextIndex, {bool haptic = false}) {
    if (nextIndex == _activeTab) return;
    _tabDirection = nextIndex > _activeTab ? 1 : -1;
    if (widget.controller.animationsEnabled) {
      if (haptic) {
        HapticFeedback.selectionClick();
      }
      _previousTab = _activeTab;
      _activeTab = nextIndex;
      _tabAnimCtrl.forward(from: 0.0);
    } else {
      _tabAnimCtrl.stop();
      _tabAnimCtrl.value = 1.0;
      _previousTab = null;
      _activeTab = nextIndex;
    }
  }

  void _onControllerChanged() {
    final nextTab = widget.controller.mobileTabIndex;
    if (nextTab != _activeTab) {
      _transitionToTab(nextTab, haptic: false);
    } else if (!widget.controller.animationsEnabled && _previousTab != null) {
      _tabAnimCtrl.stop();
      _tabAnimCtrl.value = 1.0;
      _previousTab = null;
    }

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
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    widget.controller.removeListener(_onControllerChanged);
    _tabCurve.dispose();
    _tabAnimCtrl.dispose();
    super.dispose();
  }

  void _selectTab(int nextIndex) {
    final ctrl = widget.controller;
    final prev = ctrl.mobileTabIndex;
    if (prev == 2 && nextIndex != 2 && ctrl.gameScanning) {
      ctrl.cancelGameBenchmark();
    }
    _transitionToTab(nextIndex, haptic: true);
    ctrl.setMobileTab(nextIndex);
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
        final tabIndex = ctrl.mobileTabIndex;
        final showNavBar = ctrl.canEnterHome;

        return PopScope(
          canPop: !showNavBar || tabIndex == 0,
          onPopInvokedWithResult: (didPop, _) {
            if (!didPop && showNavBar && tabIndex != 0) {
              _selectTab(0);
            }
          },
          child: Scaffold(
            backgroundColor: scheme.surface,
            body: SafeArea(
              bottom: !showNavBar,
              child: Column(
                children: [
                  SizedBox(
                    height: 52,
                    child: Padding(
                      padding: const EdgeInsets.only(left: 16, right: 8),
                      child: Row(
                        children: [
                          Image.asset(
                            'assets/logo.png',
                            width: 28,
                            height: 28,
                            errorBuilder: (_, _, _) => Icon(
                              Icons.shield_rounded,
                              size: 26,
                              color: scheme.primary,
                            ),
                          ),
                          const SizedBox(width: 10),
                          Expanded(
                            child: Column(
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
                          ),
                          IconButton(
                            tooltip: 'Quét lại danh sách máy chủ',
                            onPressed: ctrl.isScanning ? null : ctrl.scanServers,
                            icon: AnimatedRefreshIcon(
                              spinning: ctrl.isScanning,
                              enabled: ctrl.animationsEnabled,
                              color: ctrl.isScanning ? scheme.primary : scheme.onSurfaceVariant,
                            ),
                          ),
                          IconButton(
                            tooltip: 'Tài khoản & Nguồn VPN',
                            onPressed: _openAccounts,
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
                        ],
                      ),
                    ),
                  ),
                  MotionReveal(
                    enabled: ctrl.animationsEnabled,
                    visible: ctrl.isScanning || ctrl.scanBannerVisible,
                    child: Padding(
                      padding: const EdgeInsets.fromLTRB(16, 2, 16, 6),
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
                  ),
                  MotionReveal(
                    enabled: ctrl.animationsEnabled,
                    visible: ctrl.lastErrorMessage != null,
                    child: ctrl.lastErrorMessage == null
                        ? const SizedBox.shrink()
                        : Padding(
                            padding: const EdgeInsets.fromLTRB(16, 2, 16, 6),
                            child: Material(
                              color: scheme.errorContainer,
                              borderRadius: BorderRadius.circular(14),
                              child: Padding(
                                padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
                                child: Row(
                                  children: [
                                    Icon(
                                      Icons.error_outline_rounded,
                                      size: 18,
                                      color: scheme.onErrorContainer,
                                    ),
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
                                    if (ctrl.lastErrorCommand == 'start' ||
                                        ctrl.lastErrorCommand == 'process')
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
                                      icon: Icon(
                                        Icons.close_rounded,
                                        size: 16,
                                        color: scheme.onErrorContainer,
                                      ),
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
                      child: !showNavBar
                          ? (widget.loginBuilder != null
                              ? widget.loginBuilder!(context)
                              : LoginScreen(controller: ctrl))
                          : _buildAnimatedTabs(ctrl, tabIndex),
                    ),
                  ),
                ],
              ),
            ),
            bottomNavigationBar: MotionReveal(
              enabled: ctrl.animationsEnabled,
              visible: showNavBar,
              alignment: Alignment.bottomCenter,
              child: NavigationBar(
                key: const Key('mobile_bottom_nav'),
                selectedIndex: tabIndex,
                animationDuration: ctrl.animationsEnabled
                    ? FreetonMotion.medium
                    : Duration.zero,
                onDestinationSelected: _selectTab,
                destinations: const [
                  NavigationDestination(
                    icon: Icon(Icons.public_outlined),
                    selectedIcon: Icon(Icons.public_rounded),
                    label: 'Kết nối',
                  ),
                  NavigationDestination(
                    icon: Icon(Icons.dns_outlined),
                    selectedIcon: Icon(Icons.dns_rounded),
                    label: 'Máy chủ',
                  ),
                  NavigationDestination(
                    icon: Icon(Icons.sports_esports_outlined),
                    selectedIcon: Icon(Icons.sports_esports_rounded),
                    label: 'Game Mode',
                  ),
                  NavigationDestination(
                    icon: Icon(Icons.settings_outlined),
                    selectedIcon: Icon(Icons.settings_rounded),
                    label: 'Cài đặt',
                  ),
                ],
              ),
            ),
          ),
        );
      },
    );
  }

  Widget _buildAnimatedTabs(AppController ctrl, int tabIndex) {
    final tabs = <Widget>[
      TickerMode(
        key: const Key('home_globe_ticker_mode'),
        enabled: tabIndex == 0 && _isResumed,
        child: _homeTab,
      ),
      _serverTab,
      _gameTab,
      _settingsTab,
    ];
    final animating =
        ctrl.animationsEnabled && _previousTab != null && _previousTab != tabIndex;

    return Stack(
      fit: StackFit.expand,
      children: [
        for (var i = 0; i < tabs.length; i++)
          _wrapTab(
            index: i,
            child: tabs[i],
            isCurrent: i == tabIndex,
            isOutgoing: animating && _previousTab == i,
            animating: animating,
          ),
      ],
    );
  }

  Widget _wrapTab({
    required int index,
    required Widget child,
    required bool isCurrent,
    required bool isOutgoing,
    required bool animating,
  }) {
    final offstage = !isCurrent && !isOutgoing;
    final Animation<double> opacity;
    final Animation<Offset> slide;
    final Animation<double> scale;

    if (animating && isCurrent) {
      opacity = _tabCurve;
      slide = _tabDirection >= 0 ? _inSlideForward : _inSlideBackward;
      scale = _inScaleAnim;
    } else if (animating && isOutgoing) {
      opacity = _outOpacityAnim;
      slide = _tabDirection >= 0 ? _outSlideForward : _outSlideBackward;
      scale = _identityScale;
    } else {
      opacity = _identityOpacity;
      slide = _identityOffset;
      scale = _identityScale;
    }

    return Offstage(
      key: ValueKey('mobile_tab_slot_$index'),
      offstage: offstage,
      child: IgnorePointer(
        ignoring: !isCurrent,
        child: FadeTransition(
          opacity: opacity,
          child: SlideTransition(
            position: slide,
            child: ScaleTransition(
              scale: scale,
              child: RepaintBoundary(child: child),
            ),
          ),
        ),
      ),
    );
  }
}
