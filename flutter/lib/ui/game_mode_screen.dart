import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';
import 'package:freeton_flutter/ui/motion.dart';
import 'package:freeton_flutter/bridge/models.dart';
import 'package:freeton_flutter/state/app_controller.dart';
import 'package:freeton_flutter/theme/freeton_theme.dart';
import 'package:freeton_flutter/ui/country_flag_badge.dart';

const String _gameRequestIssueUrl =
    'https://github.com/datpusheen/FreetonVPN/issues/new?template=game-request.yml';

class GameModeScreen extends StatefulWidget {
  const GameModeScreen({
    super.key,
    required this.controller,
    this.embeddedInTab = false,
    this.onConnectedNavigateHome,
  });

  final AppController controller;
  final bool embeddedInTab;
  final VoidCallback? onConnectedNavigateHome;

  @override
  State<GameModeScreen> createState() => _GameModeScreenState();
}

class _GameModeScreenState extends State<GameModeScreen> {
  final _searchCtrl = TextEditingController();
  late final SmoothScrollController _regionScrollCtrl;
  late final SmoothScrollController _gamesScrollCtrl;
  late final SmoothScrollController _serversScrollCtrl;
  late final SmoothScrollController _benchScrollCtrl;
  late int _lastStep;
  bool _forward = true;

  @override
  void initState() {
    super.initState();
    bool smooth() => widget.controller.animationsEnabled;
    _regionScrollCtrl = SmoothScrollController(smoothEnabled: smooth);
    _gamesScrollCtrl = SmoothScrollController(smoothEnabled: smooth);
    _serversScrollCtrl = SmoothScrollController(smoothEnabled: smooth);
    _benchScrollCtrl = SmoothScrollController(smoothEnabled: smooth);
    _searchCtrl.text = widget.controller.gameSearchQuery;
    _lastStep = widget.controller.gameStep;
  }

  @override
  void dispose() {
    _searchCtrl.dispose();
    _regionScrollCtrl.dispose();
    _gamesScrollCtrl.dispose();
    _serversScrollCtrl.dispose();
    _benchScrollCtrl.dispose();
    super.dispose();
  }

  GameProfileModel? _currentGame(AppController ctrl) {
    if (ctrl.gameCatalog.isEmpty) return null;
    return ctrl.gameCatalog.where((g) => g.id == ctrl.selectedGameId).firstOrNull ??
        ctrl.gameCatalog.first;
  }

  GameServerTargetModel? _currentServer(GameProfileModel? game, AppController ctrl) {
    if (game == null || game.servers.isEmpty) return null;
    return game.servers.where((s) => s.id == ctrl.selectedGameServerId).firstOrNull ??
        game.servers.first;
  }

  Widget _fallbackGameIcon(double size) {
    return Container(
      width: size,
      height: size,
      decoration: BoxDecoration(
        color: const Color(0xFF2D3748),
        borderRadius: BorderRadius.circular((size * 0.24).clamp(4.0, 12.0)),
      ),
      alignment: Alignment.center,
      child: Icon(Icons.sports_esports_rounded, size: size * 0.56, color: Colors.white),
    );
  }

  Widget _gameLogo(String gameId, double size, {String? iconUrl}) {
    final safeUrl = (iconUrl != null && iconUrl.trim().toLowerCase().startsWith('https://'))
        ? iconUrl.trim()
        : null;
    final px = (size * 2).round().clamp(32, 256);
    final Widget fallback = safeUrl != null
        ? Image.network(
            safeUrl,
            width: size,
            height: size,
            fit: BoxFit.cover,
            cacheWidth: px,
            cacheHeight: px,
            errorBuilder: (_, _, _) => _fallbackGameIcon(size),
          )
        : _fallbackGameIcon(size);

    return ClipRRect(
      borderRadius: BorderRadius.circular((size * 0.24).clamp(4.0, 12.0)),
      child: Image.asset(
        'assets/games/$gameId.png',
        width: size,
        height: size,
        fit: BoxFit.cover,
        errorBuilder: (_, _, _) => fallback,
      ),
    );
  }

  Widget _buildHeader(
    BuildContext context, {
    required String? logoId,
    String? logoUrl,
    required String title,
    required String subtitle,
    required String badge,
    bool showBack = true,
    Widget? trailingAction,
    required VoidCallback onBack,
  }) {
    final scheme = Theme.of(context).colorScheme;
    return Row(
      children: [
        if (showBack) ...[
          IconButton(
            onPressed: onBack,
            icon: const Icon(Icons.arrow_back_rounded),
            tooltip: 'Quay lại',
            visualDensity: VisualDensity.compact,
          ),
          const SizedBox(width: 4),
        ],
        if (logoId != null) ...[
          _gameLogo(logoId, 24, iconUrl: logoUrl),
          const SizedBox(width: 8),
        ],
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            mainAxisSize: MainAxisSize.min,
            children: [
              Text(
                title,
                style: Theme.of(context).textTheme.titleSmall?.copyWith(
                      fontWeight: FontWeight.w700,
                    ),
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
              ),
              Text(
                subtitle,
                style: Theme.of(context).textTheme.bodySmall?.copyWith(
                      color: scheme.onSurfaceVariant,
                      fontSize: 11,
                    ),
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
              ),
            ],
          ),
        ),
        if (trailingAction != null) ...[
          trailingAction,
          const SizedBox(width: 4),
        ],
        const SizedBox(width: 4),
        Container(
          padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
          decoration: BoxDecoration(
            color: scheme.secondaryContainer,
            borderRadius: BorderRadius.circular(12),
          ),
          child: Text(
            badge,
            style: Theme.of(context).textTheme.labelSmall?.copyWith(
                  color: scheme.onSecondaryContainer,
                  fontWeight: FontWeight.w700,
                ),
          ),
        ),
      ],
    );
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return ListenableBuilder(
      listenable: widget.controller,
      builder: (context, _) {
        final ctrl = widget.controller;
        final step = ctrl.gameStep;
        if (step != _lastStep) {
          _forward = step > _lastStep;
          _lastStep = step;
        }

        return Material(
          color: scheme.surface,
          child: Padding(
            padding: const EdgeInsets.fromLTRB(14, 4, 14, 12),
            child: MotionEnter(
              key: ValueKey('game_step_$step'),
              enabled: ctrl.animationsEnabled,
              beginOffset: Offset(_forward ? 0.08 : -0.08, 0),
              duration: FreetonMotion.medium,
              child: switch (step) {
                0 => _buildSelectGameStep(context, ctrl),
                1 => _buildSelectServerStep(context, ctrl),
                _ => _buildBenchmarkStep(context, ctrl),
              },
            ),
          ),
        );
      },
    );
  }

  Future<void> _openPlatformFilterMenu(
    BuildContext buttonContext,
    AppController ctrl,
  ) async {
    final box = buttonContext.findRenderObject() as RenderBox?;
    final overlay = Overlay.of(buttonContext).context.findRenderObject() as RenderBox?;
    if (box == null || overlay == null) return;
    final position = RelativeRect.fromRect(
      Rect.fromPoints(
        box.localToGlobal(Offset(0, box.size.height + 4), ancestor: overlay),
        box.localToGlobal(box.size.bottomRight(Offset.zero), ancestor: overlay),
      ),
      Offset.zero & overlay.size,
    );

    await showMenu<void>(
      context: buttonContext,
      position: position,
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(16)),
      items: [
        PopupMenuItem<void>(
          enabled: false,
          padding: EdgeInsets.zero,
          child: StatefulBuilder(
            builder: (ctx, setMenuState) {
              final scheme = Theme.of(ctx).colorScheme;
              Widget row({
                required Key key,
                required String tag,
                required String label,
                required IconData icon,
              }) {
                final checked = ctrl.isGamePlatformSelected(tag);
                final isLastChecked = checked && ctrl.activeGamePlatformFilter.length <= 1;
                return InkWell(
                  key: key,
                  borderRadius: BorderRadius.circular(10),
                  onTap: isLastChecked
                      ? null
                      : () {
                          ctrl.toggleGamePlatformFilter(tag);
                          setMenuState(() {});
                          if (mounted) setState(() {});
                        },
                  child: Padding(
                    padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
                    child: Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        Icon(
                          checked ? Icons.check_box_rounded : Icons.check_box_outline_blank_rounded,
                          size: 20,
                          color: isLastChecked
                              ? scheme.primary.withValues(alpha: 0.5)
                              : (checked ? scheme.primary : scheme.onSurfaceVariant),
                        ),
                        const SizedBox(width: 8),
                        Icon(icon, size: 17, color: scheme.onSurface),
                        const SizedBox(width: 6),
                        Text(
                          label,
                          style: Theme.of(ctx).textTheme.bodyMedium?.copyWith(
                                color: scheme.onSurface,
                                fontWeight: FontWeight.w600,
                              ),
                        ),
                      ],
                    ),
                  ),
                );
              }

              return Padding(
                padding: const EdgeInsets.symmetric(vertical: 4),
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    row(
                      key: const Key('game_filter_pc'),
                      tag: 'pc',
                      label: 'PC',
                      icon: Icons.desktop_windows_rounded,
                    ),
                    row(
                      key: const Key('game_filter_mobile'),
                      tag: 'mobile',
                      label: 'Mobile',
                      icon: Icons.smartphone_rounded,
                    ),
                  ],
                ),
              );
            },
          ),
        ),
      ],
    );
  }

  Widget _platformBadge(BuildContext context, String tag) {
    final scheme = Theme.of(context).colorScheme;
    final isPc = tag == 'pc';
    return Tooltip(
      message: isPc ? 'PC' : 'Mobile',
      child: Container(
        padding: const EdgeInsets.all(3),
        decoration: BoxDecoration(
          color: scheme.surfaceContainerHighest,
          borderRadius: BorderRadius.circular(6),
        ),
        child: Icon(
          isPc ? Icons.desktop_windows_rounded : Icons.smartphone_rounded,
          size: 13,
          color: scheme.onSurfaceVariant,
        ),
      ),
    );
  }

  Widget _buildSelectGameStep(BuildContext context, AppController ctrl) {
    final scheme = Theme.of(context).colorScheme;
    final needle = _searchCtrl.text.trim().toLowerCase();
    final activePlatforms = ctrl.activeGamePlatformFilter;
    final games = ctrl.gameCatalog
        .where(
          (g) =>
              (g.platforms.isEmpty || g.platforms.any(activePlatforms.contains)) &&
              (needle.isEmpty ||
                  g.displayName.toLowerCase().contains(needle) ||
                  g.id.toLowerCase().contains(needle)),
        )
        .toList()
      ..sort(
        (a, b) => a.displayName.toLowerCase().compareTo(b.displayName.toLowerCase()),
      );

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        _buildHeader(
          context,
          logoId: null,
          title: 'Chế độ Game',
          subtitle: ctrl.gameCatalogMeta != null
              ? 'Danh mục ${ctrl.gameCatalogMeta!.sourceLabel} • rev ${ctrl.gameCatalogMeta!.revision}'
              : 'Chọn game để tìm node ping thấp nhất',
          badge: 'Bước 1/3',
          showBack: !widget.embeddedInTab,
          trailingAction: IconButton(
            tooltip: 'Làm mới danh mục game',
            visualDensity: VisualDensity.compact,
            onPressed: ctrl.gameCatalogRefreshing
                ? null
                : () => ctrl.refreshGameCatalog(force: true),
            icon: AnimatedRefreshIcon(
              spinning: ctrl.gameCatalogRefreshing,
              enabled: ctrl.animationsEnabled,
              color: ctrl.gameCatalogRefreshing ? scheme.primary : scheme.onSurfaceVariant,
            ),
          ),
          onBack: () {
            if (Navigator.canPop(context)) Navigator.pop(context);
          },
        ),
        MotionReveal(
          enabled: ctrl.animationsEnabled,
          visible: ctrl.gameCatalogNotice != null,
          child: ctrl.gameCatalogNotice == null
              ? const SizedBox.shrink()
              : Padding(
                  padding: const EdgeInsets.only(top: 6),
                  child: Container(
                    padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 6),
                    decoration: BoxDecoration(
                      color: scheme.secondaryContainer,
                      borderRadius: BorderRadius.circular(12),
                    ),
                    child: Text(
                      ctrl.gameCatalogNotice!,
                      style: Theme.of(context).textTheme.bodySmall?.copyWith(
                            color: scheme.onSecondaryContainer,
                          ),
                      maxLines: 2,
                      overflow: TextOverflow.ellipsis,
                    ),
                  ),
                ),
        ),
        MotionReveal(
          enabled: ctrl.animationsEnabled,
          visible: ctrl.servers.isEmpty,
          child: Padding(
            padding: const EdgeInsets.only(top: 8),
            child: Container(
              padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
              decoration: BoxDecoration(
                color: scheme.surfaceContainerHigh,
                borderRadius: BorderRadius.circular(14),
              ),
              child: Row(
                children: [
                  Icon(Icons.radar_rounded, size: 18, color: scheme.primary),
                  const SizedBox(width: 8),
                  Expanded(
                    child: Text(
                      'Chưa có danh sách máy chủ VPN để đo ping game.',
                      style: Theme.of(context).textTheme.bodySmall?.copyWith(
                            color: scheme.onSurfaceVariant,
                          ),
                    ),
                  ),
                  TextButton(
                    onPressed: ctrl.isScanning ? null : ctrl.scanServers,
                    child: const Text('Quét ngay'),
                  ),
                ],
              ),
            ),
          ),
        ),
        const SizedBox(height: 10),
        Row(
          children: [
            Expanded(
              child: TextField(
                controller: _searchCtrl,
                onChanged: (v) {
                  ctrl.gameSearchQuery = v;
                  setState(() {});
                },
                decoration: InputDecoration(
                  hintText: 'Tìm game...',
                  prefixIcon: const Icon(Icons.search_rounded, size: 20),
                  suffixIcon: _searchCtrl.text.isEmpty
                      ? null
                      : IconButton(
                          icon: const Icon(Icons.close_rounded, size: 18),
                          onPressed: () {
                            _searchCtrl.clear();
                            ctrl.gameSearchQuery = '';
                            setState(() {});
                          },
                        ),
                  border: OutlineInputBorder(
                    borderRadius: BorderRadius.circular(24),
                    borderSide: BorderSide.none,
                  ),
                  contentPadding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
                ),
              ),
            ),
            const SizedBox(width: 8),
            Builder(
              builder: (btnCtx) => Material(
                color: ctrl.isGamePlatformFilterCustom
                    ? scheme.primaryContainer
                    : scheme.surfaceContainerHigh,
                borderRadius: BorderRadius.circular(18),
                child: InkWell(
                  key: const Key('game_platform_filter_button'),
                  borderRadius: BorderRadius.circular(18),
                  onTap: () => _openPlatformFilterMenu(btnCtx, ctrl),
                  child: Tooltip(
                    message: 'Lọc nền tảng (PC / Mobile)',
                    child: SizedBox(
                      width: 44,
                      height: 44,
                      child: Stack(
                        alignment: Alignment.center,
                        children: [
                          Icon(
                            Icons.tune_rounded,
                            size: 20,
                            color: ctrl.isGamePlatformFilterCustom
                                ? scheme.onPrimaryContainer
                                : scheme.onSurfaceVariant,
                          ),
                          if (ctrl.isGamePlatformFilterCustom)
                            Positioned(
                              right: 9,
                              top: 9,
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
                  ),
                ),
              ),
            ),
          ],
        ),
        const SizedBox(height: 10),
        Expanded(
          child: ListView(
            controller: _gamesScrollCtrl,
            children: [
              if (games.isEmpty)
                Card(
                  color: scheme.surfaceContainer,
                  shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(16)),
                  child: Padding(
                    padding: const EdgeInsets.all(20),
                    child: Center(
                      child: Text(
                        'Không tìm thấy game phù hợp',
                        style: Theme.of(context).textTheme.bodySmall?.copyWith(
                              color: scheme.onSurfaceVariant,
                            ),
                      ),
                    ),
                  ),
                )
              else
                ...games.map((game) {
                  final selected = game.id == ctrl.selectedGameId;
                  return Padding(
                    padding: const EdgeInsets.only(bottom: 8),
                    child: Card(
                      color: selected
                          ? scheme.surfaceContainerHigh
                          : scheme.surfaceContainer,
                      shape: RoundedRectangleBorder(
                        borderRadius: BorderRadius.circular(16),
                        side: BorderSide(
                          color: selected ? scheme.primary : scheme.outlineVariant,
                          width: selected ? 1.4 : 1.0,
                        ),
                      ),
                      clipBehavior: Clip.antiAlias,
                      child: InkWell(
                        onTap: () => ctrl.selectGameProfile(game.id),
                        child: Padding(
                          padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 12),
                          child: Row(
                            children: [
                              _gameLogo(game.id, 42, iconUrl: game.iconUrl),
                              const SizedBox(width: 12),
                              Expanded(
                                child: Column(
                                  crossAxisAlignment: CrossAxisAlignment.start,
                                  children: [
                                    Row(
                                      children: [
                                        Flexible(
                                          child: Text(
                                            game.displayName,
                                            style: Theme.of(context).textTheme.titleSmall?.copyWith(
                                                  fontWeight: FontWeight.w700,
                                                ),
                                            maxLines: 1,
                                            overflow: TextOverflow.ellipsis,
                                          ),
                                        ),
                                        if (game.platforms.isNotEmpty) ...[
                                          const SizedBox(width: 6),
                                          if (game.platforms.contains('pc'))
                                            _platformBadge(context, 'pc'),
                                          if (game.platforms.contains('pc') &&
                                              game.platforms.contains('mobile'))
                                            const SizedBox(width: 4),
                                          if (game.platforms.contains('mobile'))
                                            _platformBadge(context, 'mobile'),
                                        ],
                                      ],
                                    ),
                                    Text(
                                      '${game.servers.length} cụm server',
                                      style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                            color: scheme.onSurfaceVariant,
                                          ),
                                    ),
                                  ],
                                ),
                              ),
                              Icon(
                                Icons.chevron_right_rounded,
                                color: scheme.onSurfaceVariant,
                              ),
                            ],
                          ),
                        ),
                      ),
                    ),
                  );
                }),
              const SizedBox(height: 2),
              Card(
                color: scheme.surfaceContainerLow,
                shape: RoundedRectangleBorder(
                  borderRadius: BorderRadius.circular(14),
                  side: BorderSide(color: scheme.outlineVariant),
                ),
                clipBehavior: Clip.antiAlias,
                child: InkWell(
                  onTap: () => ctrl.openUrl(_gameRequestIssueUrl),
                  child: Padding(
                    padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 12),
                    child: Row(
                      children: [
                        Expanded(
                          child: Text(
                            'Không thấy game bạn cần?',
                            style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                  color: scheme.onSurfaceVariant,
                                ),
                          ),
                        ),
                        Text(
                          'Yêu cầu thêm game',
                          style: Theme.of(context).textTheme.labelMedium?.copyWith(
                                color: scheme.primary,
                                fontWeight: FontWeight.w700,
                              ),
                        ),
                        const SizedBox(width: 4),
                        Icon(Icons.chevron_right_rounded, size: 18, color: scheme.primary),
                      ],
                    ),
                  ),
                ),
              ),
            ],
          ),
        ),
      ],
    );
  }

  Widget _buildSelectServerStep(BuildContext context, AppController ctrl) {
    final scheme = Theme.of(context).colorScheme;
    final game = _currentGame(ctrl);
    if (game == null) {
      return Center(
        child: TextButton(
          onPressed: ctrl.gameModeGoBack,
          child: const Text('Quay lại'),
        ),
      );
    }

    final firstRegion = game.servers.isNotEmpty ? game.servers.first.region : null;
    final hasMultiRegion = game.servers.any((s) => s.region != firstRegion);
    final regionOptions = <(GameRegionGroup?, String)>[
      (GameRegionGroup.asia, 'Châu Á'),
      (GameRegionGroup.europe, 'Châu Âu'),
      (GameRegionGroup.americas, 'Châu Mỹ'),
      (null, 'Tất cả'),
    ];
    final filteredServers = game.servers
        .where(
          (s) =>
              !hasMultiRegion ||
              ctrl.gameRegionFilter == null ||
              s.region == ctrl.gameRegionFilter,
        )
        .toList();

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        _buildHeader(
          context,
          logoId: game.id,
          title: '${game.displayName} • Chọn Server',
          subtitle: 'Chọn cụm máy chủ muốn đo ping',
          badge: 'Bước 2/3',
          onBack: ctrl.gameModeGoBack,
        ),
        if (hasMultiRegion) ...[
          const SizedBox(height: 10),
          SizedBox(
            height: 36,
            child: Listener(
              onPointerSignal: (event) {
                if (event is PointerScrollEvent && _regionScrollCtrl.hasClients) {
                  final delta =
                      event.scrollDelta.dy != 0 ? event.scrollDelta.dy : event.scrollDelta.dx;
                  _regionScrollCtrl.smoothScrollBy(delta);
                }
              },
              child: ListView.separated(
                controller: _regionScrollCtrl,
                scrollDirection: Axis.horizontal,
                itemCount: regionOptions.length,
                separatorBuilder: (_, _) => const SizedBox(width: 6),
                itemBuilder: (context, idx) {
                  final (region, label) = regionOptions[idx];
                  return FilterChip(
                    label: Text(label),
                    selected: ctrl.gameRegionFilter == region,
                    showCheckmark: false,
                    visualDensity: VisualDensity.compact,
                    onSelected: (_) => ctrl.setGameRegionFilter(region),
                  );
                },
              ),
            ),
          ),
        ],
        const SizedBox(height: 10),
        Expanded(
          child: ListView.separated(
            controller: _serversScrollCtrl,
            itemCount: filteredServers.length + 1,
            separatorBuilder: (_, _) => const SizedBox(height: 6),
            itemBuilder: (context, idx) {
              if (idx == filteredServers.length) {
                return Padding(
                  padding: const EdgeInsets.only(top: 4),
                  child: Text(
                    'Mẹo: bấm trực tiếp vào cụm server để tự động bắt đầu đo.',
                    style: Theme.of(context).textTheme.bodySmall?.copyWith(
                          color: scheme.onSurfaceVariant,
                          fontSize: 11,
                        ),
                  ),
                );
              }
              final srv = filteredServers[idx];
              final selected = srv.id == ctrl.selectedGameServerId;
              return Card(
                color: selected ? scheme.surfaceContainerHigh : scheme.surfaceContainer,
                shape: RoundedRectangleBorder(
                  borderRadius: BorderRadius.circular(14),
                  side: BorderSide(
                    color: selected ? scheme.primary : scheme.outlineVariant,
                    width: selected ? 1.3 : 1.0,
                  ),
                ),
                clipBehavior: Clip.antiAlias,
                child: InkWell(
                  onTap: () => ctrl.selectGameServerAndStart(srv.id),
                  child: Padding(
                    padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
                    child: Row(
                      children: [
                        Expanded(
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Text(
                                srv.displayName,
                                style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                                      fontWeight: FontWeight.w700,
                                    ),
                              ),
                              Text(
                                '${srv.region.label} • ${srv.probeHost}',
                                style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                      color: scheme.onSurfaceVariant,
                                      fontSize: 11,
                                    ),
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                              ),
                            ],
                          ),
                        ),
                        const SizedBox(width: 8),
                        Text(
                          'Đo ngay',
                          style: Theme.of(context).textTheme.labelSmall?.copyWith(
                                color: selected ? scheme.primary : scheme.onSurfaceVariant,
                                fontWeight: FontWeight.w700,
                              ),
                        ),
                        const SizedBox(width: 2),
                        Icon(
                          Icons.chevron_right_rounded,
                          size: 18,
                          color: scheme.onSurfaceVariant,
                        ),
                      ],
                    ),
                  ),
                ),
              );
            },
          ),
        ),
      ],
    );
  }

  Widget _buildBenchmarkStep(BuildContext context, AppController ctrl) {
    final scheme = Theme.of(context).colorScheme;
    final extra = Theme.of(context).extension<FreetonExtraColors>()!;
    final game = _currentGame(ctrl);
    final target = _currentServer(game, ctrl);
    final sortedNodes = List<NodeGameProbeResultModel>.from(ctrl.gameNodeResults);
    AppController.sortGameNodeResults(sortedNodes);
    final direct = ctrl.gameDirectResult;
    final tunnelRunning = ctrl.tunnelState.isRunning;

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        _buildHeader(
          context,
          logoId: game?.id,
          title: '${game?.displayName ?? "Game"} • ${target?.displayName ?? ""}',
          subtitle: target == null ? '' : '${target.region.label} (${target.probeHost})',
          badge: 'Bước 3/3',
          onBack: ctrl.gameModeGoBack,
        ),
        const SizedBox(height: 10),
        Expanded(
          child: ListView(
            controller: _benchScrollCtrl,
            children: [
              if (ctrl.pendingGameScanAfterDisconnect)
                _statusBanner(
                  context,
                  bg: scheme.surfaceContainer,
                  fg: scheme.primary,
                  title: 'Đang ngắt VPN để chuẩn bị đo...',
                )
              else if (tunnelRunning && !ctrl.gameScanning)
                Card(
                  color: scheme.surfaceContainerHigh,
                  shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(16)),
                  child: Padding(
                    padding: const EdgeInsets.all(12),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        Text(
                          'VPN đang bật',
                          style: Theme.of(context).textTheme.titleSmall?.copyWith(
                                color: extra.metricYellow,
                                fontWeight: FontWeight.w700,
                              ),
                        ),
                        const SizedBox(height: 4),
                        Text(
                          'Cần ngắt VPN trước để đo chính xác đường truyền trực tiếp và từng node.',
                          style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                color: scheme.onSurfaceVariant,
                              ),
                        ),
                        const SizedBox(height: 10),
                        FilledButton.tonalIcon(
                          onPressed: ctrl.disconnectAndStartGameBenchmark,
                          icon: const Icon(Icons.power_settings_new_rounded, size: 16),
                          label: const Text('Ngắt VPN & đo ngay'),
                        ),
                      ],
                    ),
                  ),
                ),
              if (ctrl.gameError != null) ...[
                const SizedBox(height: 8),
                Card(
                  color: scheme.errorContainer,
                  shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(16)),
                  child: Padding(
                    padding: const EdgeInsets.all(12),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        Text(
                          ctrl.gameError!,
                          style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                color: scheme.onErrorContainer,
                                fontWeight: FontWeight.w600,
                              ),
                        ),
                        if (!ctrl.gameScanning && !tunnelRunning) ...[
                          const SizedBox(height: 8),
                          OutlinedButton.icon(
                            onPressed: ctrl.startGameBenchmark,
                            icon: const Icon(Icons.refresh_rounded, size: 16),
                            label: const Text('Thử đo lại'),
                          ),
                        ],
                      ],
                    ),
                  ),
                ),
              ],
              if (ctrl.gameScanning) ...[
                const SizedBox(height: 8),
                Card(
                  color: scheme.surfaceContainer,
                  shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(16)),
                  child: Padding(
                    padding: const EdgeInsets.all(12),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        Row(
                          children: [
                            Expanded(
                              child: Column(
                                crossAxisAlignment: CrossAxisAlignment.start,
                                children: [
                                  Text(
                                    ctrl.gameStatusText.isEmpty
                                        ? 'Đang khởi tạo bài đo...'
                                        : ctrl.gameStatusText,
                                    style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                                          fontWeight: FontWeight.w600,
                                        ),
                                    maxLines: 1,
                                    overflow: TextOverflow.ellipsis,
                                  ),
                                  if (ctrl.gameProgressTotal > 0)
                                    Text(
                                      'Tiến độ: ${ctrl.gameProgressDone}/${ctrl.gameProgressTotal} bước',
                                      style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                            color: scheme.onSurfaceVariant,
                                          ),
                                    ),
                                ],
                              ),
                            ),
                            const SizedBox(width: 8),
                            FilledButton.tonalIcon(
                              onPressed: ctrl.cancelGameBenchmark,
                              icon: const Icon(Icons.close_rounded, size: 16),
                              label: const Text('Dừng đo'),
                            ),
                          ],
                        ),
                        const SizedBox(height: 8),
                        AnimatedProgressBar(
                          value: ctrl.gameProgressTotal > 0
                              ? (ctrl.gameProgressDone / ctrl.gameProgressTotal).clamp(0.08, 1.0)
                              : null,
                          enabled: ctrl.animationsEnabled,
                          borderRadius: BorderRadius.circular(4),
                        ),
                      ],
                    ),
                  ),
                ),
              ] else if (direct == null &&
                  sortedNodes.isEmpty &&
                  !tunnelRunning &&
                  !ctrl.pendingGameScanAfterDisconnect &&
                  ctrl.gameError == null) ...[
                const SizedBox(height: 8),
                Card(
                  color: scheme.surfaceContainer,
                  shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(16)),
                  child: Padding(
                    padding: const EdgeInsets.all(14),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        Text(
                          'Sẵn sàng đo tới ${target?.displayName ?? "server game"}',
                          style: Theme.of(context).textTheme.titleSmall?.copyWith(
                                fontWeight: FontWeight.w700,
                              ),
                        ),
                        const SizedBox(height: 4),
                        Text(
                          'App sẽ đo ping khi tắt VPN rồi đo lần lượt qua các node WireGuard tốt nhất.',
                          style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                color: scheme.onSurfaceVariant,
                              ),
                        ),
                        const SizedBox(height: 10),
                        FilledButton.icon(
                          onPressed: ctrl.startGameBenchmark,
                          icon: const Icon(Icons.play_arrow_rounded, size: 18),
                          label: const Text('Bắt đầu đo'),
                        ),
                      ],
                    ),
                  ),
                ),
              ],
              if (direct != null) ...[
                const SizedBox(height: 8),
                _buildRecommendationCard(context, ctrl, direct, sortedNodes),
                const SizedBox(height: 8),
                Card(
                  color: scheme.surfaceContainerLow,
                  shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(14)),
                  child: Padding(
                    padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
                    child: Row(
                      children: [
                        Text(
                          'Không bật VPN (Direct)',
                          style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                                fontWeight: FontWeight.w600,
                              ),
                        ),
                        const Spacer(),
                        if (direct.medianMs != null)
                          Text(
                            '${direct.medianMs!.round()} ms${direct.jitterMs != null ? " (±${direct.jitterMs!.round()})" : ""}',
                            style: Theme.of(context).textTheme.labelMedium?.copyWith(
                                  color: extra.pingColor(direct.medianMs),
                                  fontWeight: FontWeight.w700,
                                ),
                          )
                        else
                          Text(
                            direct.error ?? 'Không phản hồi',
                            style: Theme.of(context).textTheme.labelMedium?.copyWith(
                                  color: extra.metricRed,
                                  fontWeight: FontWeight.w700,
                                ),
                          ),
                      ],
                    ),
                  ),
                ),
              ],
              if (!ctrl.gameScanning &&
                  !tunnelRunning &&
                  (direct != null || sortedNodes.isNotEmpty)) ...[
                const SizedBox(height: 10),
                Row(
                  children: [
                    Text(
                      'Kết quả từng node (${sortedNodes.length})',
                      style: Theme.of(context).textTheme.labelLarge?.copyWith(
                            color: scheme.onSurfaceVariant,
                          ),
                    ),
                    const Spacer(),
                    TextButton.icon(
                      onPressed: ctrl.startGameBenchmark,
                      icon: const Icon(Icons.refresh_rounded, size: 16),
                      label: const Text('Đo lại'),
                    ),
                  ],
                ),
              ],
              const SizedBox(height: 4),
              ...List.generate(sortedNodes.length, (idx) {
                final item = sortedNodes[idx];
                return Padding(
                  padding: const EdgeInsets.only(bottom: 6),
                  child: _buildNodeResultRow(
                    context,
                    rank: idx + 1,
                    item: item,
                    directMs: direct?.medianMs,
                    canConnect: !ctrl.gameScanning && !ctrl.tunnelState.isConnecting,
                    onConnect: () {
                      ctrl.selectAndConnect(item.server);
                      widget.onConnectedNavigateHome?.call();
                    },
                  ),
                );
              }),
            ],
          ),
        ),
      ],
    );
  }

  Widget _statusBanner(
    BuildContext context, {
    required Color bg,
    required Color fg,
    required String title,
  }) {
    return Card(
      color: bg,
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(14)),
      child: Padding(
        padding: const EdgeInsets.all(12),
        child: Text(
          title,
          style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                color: fg,
                fontWeight: FontWeight.w600,
              ),
        ),
      ),
    );
  }

  Widget _buildRecommendationCard(
    BuildContext context,
    AppController ctrl,
    DirectProbeResultModel direct,
    List<NodeGameProbeResultModel> sortedNodes,
  ) {
    final scheme = Theme.of(context).colorScheme;
    final extra = Theme.of(context).extension<FreetonExtraColors>()!;
    final rec = ctrl.gameRecommendation;

    if (rec is UseVpnRecommendation &&
        rec.nodeIndex >= 0 &&
        rec.nodeIndex < sortedNodes.length) {
      final best = sortedNodes[rec.nodeIndex];
      final directStr =
          direct.medianMs != null ? '${direct.medianMs!.round()} ms' : 'lỗi';
      return Card(
        color: scheme.surfaceContainerHigh,
        shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(16)),
        child: Padding(
          padding: const EdgeInsets.all(12),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Text(
                'Nên bật VPN • ${best.server.name}',
                style: Theme.of(context).textTheme.titleSmall?.copyWith(
                      color: extra.metricGreen,
                      fontWeight: FontWeight.w700,
                    ),
              ),
              const SizedBox(height: 4),
              Text(
                'Qua node: ${rec.pingMs.round()} ms  •  Không VPN: $directStr  (giảm ${rec.deltaMs.round()} ms)',
                style: Theme.of(context).textTheme.bodySmall?.copyWith(
                      color: scheme.onSurfaceVariant,
                    ),
              ),
              if (!ctrl.gameScanning) ...[
                const SizedBox(height: 10),
                FilledButton.icon(
                  onPressed: ctrl.tunnelState.isConnecting
                      ? null
                      : () {
                          ctrl.selectAndConnect(best.server);
                          widget.onConnectedNavigateHome?.call();
                        },
                  icon: const Icon(Icons.check_rounded, size: 16),
                  label: Text('Kết nối ${best.server.name}'),
                ),
              ],
            ],
          ),
        ),
      );
    }

    if (rec is KeepDirectRecommendation) {
      final detail = (rec.bestVpnMs != null && rec.deltaMs != null)
          ? 'Kết nối trực tiếp nhanh hơn node tốt nhất (${rec.bestVpnMs!.round()} ms, +${rec.deltaMs!.abs().round()} ms)'
          : 'Chưa có node VPN nào nhanh hơn kết nối trực tiếp.';
      return Card(
        color: scheme.surfaceContainerHigh,
        shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(16)),
        child: Padding(
          padding: const EdgeInsets.all(12),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(
                'Không cần bật VPN (${rec.directMs.round()} ms)',
                style: Theme.of(context).textTheme.titleSmall?.copyWith(
                      color: extra.metricGreen,
                      fontWeight: FontWeight.w700,
                    ),
              ),
              const SizedBox(height: 4),
              Text(
                detail,
                style: Theme.of(context).textTheme.bodySmall?.copyWith(
                      color: scheme.onSurfaceVariant,
                    ),
              ),
            ],
          ),
        ),
      );
    }

    if (rec is NoReachablePathRecommendation) {
      return _statusBanner(
        context,
        bg: scheme.surfaceContainer,
        fg: extra.metricRed,
        title: 'Chưa đo được đường truyền tới server game',
      );
    }

    return const SizedBox.shrink();
  }

  Widget _buildNodeResultRow(
    BuildContext context, {
    required int rank,
    required NodeGameProbeResultModel item,
    required double? directMs,
    required bool canConnect,
    required VoidCallback onConnect,
  }) {
    final scheme = Theme.of(context).colorScheme;
    final extra = Theme.of(context).extension<FreetonExtraColors>()!;

    return Card(
      color: scheme.surfaceContainer,
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(14)),
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
        child: Row(
          children: [
            CountryFlagBadge(
              countryCode: item.server.country,
              isWarp: item.server.isWarp,
              width: 34,
              height: 24,
              borderRadius: 6,
              badgeBorderColor: scheme.surfaceContainer,
            ),
            const SizedBox(width: 10),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    '#$rank ${item.server.name}',
                    style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                          fontWeight: FontWeight.w600,
                        ),
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                  ),
                  Text(
                    '${item.server.entryCountry.isNotEmpty ? item.server.entryCountry : item.server.country} • Tải ${item.server.load?.round() ?? "--"}%',
                    style: Theme.of(context).textTheme.bodySmall?.copyWith(
                          color: extra.loadColor(item.server.load),
                          fontSize: 11,
                        ),
                  ),
                ],
              ),
            ),
            const SizedBox(width: 6),
            if (item.medianMs != null) ...[
              Column(
                crossAxisAlignment: CrossAxisAlignment.end,
                children: [
                  Text(
                    '${item.medianMs!.round()} ms',
                    style: Theme.of(context).textTheme.labelMedium?.copyWith(
                          color: extra.pingColor(item.medianMs),
                          fontWeight: FontWeight.w700,
                        ),
                  ),
                  if (directMs != null)
                    Builder(builder: (_) {
                      final diff = item.medianMs! - directMs;
                      final better = diff < 0;
                      return Text(
                        better ? '${diff.round()} ms' : '+${diff.round()} ms',
                        style: Theme.of(context).textTheme.labelSmall?.copyWith(
                              color: better ? extra.metricGreen : extra.metricRed,
                              fontSize: 10,
                            ),
                      );
                    }),
                ],
              ),
              if (canConnect) ...[
                const SizedBox(width: 8),
                FilledButton.tonal(
                  onPressed: onConnect,
                  style: FilledButton.styleFrom(
                    padding: const EdgeInsets.symmetric(horizontal: 10),
                    minimumSize: const Size(0, 30),
                  ),
                  child: const Text('Kết nối'),
                ),
              ],
            ] else
              Text(
                item.error ?? 'Thất bại',
                style: Theme.of(context).textTheme.labelSmall?.copyWith(
                      color: extra.metricRed,
                    ),
              ),
          ],
        ),
      ),
    );
  }
}
