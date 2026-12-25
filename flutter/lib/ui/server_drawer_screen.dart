import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';
import 'package:freeton_flutter/ui/motion.dart';
import 'package:freeton_flutter/bridge/models.dart';
import 'package:freeton_flutter/globe/globe_data.dart';
import 'package:freeton_flutter/state/app_controller.dart';
import 'package:freeton_flutter/theme/freeton_theme.dart';
import 'package:freeton_flutter/ui/country_flag_badge.dart';

class ServerDrawerScreen extends StatefulWidget {
  const ServerDrawerScreen({
    super.key,
    required this.controller,
    this.embeddedInTab = false,
    this.onConnectedNavigateHome,
  });

  final AppController controller;
  final bool embeddedInTab;
  final VoidCallback? onConnectedNavigateHome;

  @override
  State<ServerDrawerScreen> createState() => _ServerDrawerScreenState();
}

class _ServerDrawerScreenState extends State<ServerDrawerScreen> {
  final _searchCtrl = TextEditingController();
  late final SmoothScrollController _chipScrollCtrl;
  late final SmoothScrollController _listScrollCtrl;
  String? _countryFilter;
  ServerSortMode _sortMode = ServerSortMode.best;

  @override
  void initState() {
    super.initState();
    _chipScrollCtrl = SmoothScrollController(
      smoothEnabled: () => widget.controller.animationsEnabled,
    );
    _listScrollCtrl = SmoothScrollController(
      smoothEnabled: () => widget.controller.animationsEnabled,
    );
  }

  List<(String, String?)> _buildCountryPills(List<ServerNode> servers) {
    final pills = <(String, String?)>[('Tất cả', null)];
    if (servers.any((s) => s.isWarp)) {
      pills.add(('WARP', '__WARP__'));
    }
    final stats = <String, ({double bestPing, int count})>{};
    for (final s in servers) {
      final code = s.country.trim().toUpperCase();
      if (code.isEmpty) continue;
      final ping = (s.pingMs != null && s.pingMs!.isFinite && s.pingMs! >= 0)
          ? s.pingMs!
          : 9999.0;
      final prev = stats[code];
      if (prev == null) {
        stats[code] = (bestPing: ping, count: 1);
      } else {
        stats[code] = (
          bestPing: ping < prev.bestPing ? ping : prev.bestPing,
          count: prev.count + 1,
        );
      }
    }
    final codes = stats.keys.toList()
      ..sort((a, b) {
        final sa = stats[a]!;
        final sb = stats[b]!;
        final byPing = sa.bestPing.compareTo(sb.bestPing);
        if (byPing != 0) return byPing;
        final byCount = sb.count.compareTo(sa.count);
        if (byCount != 0) return byCount;
        return a.compareTo(b);
      });
    for (final code in codes) {
      pills.add((countryShortName(code), code));
    }
    return pills;
  }

  @override
  void dispose() {
    _searchCtrl.dispose();
    _chipScrollCtrl.dispose();
    _listScrollCtrl.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final extra = Theme.of(context).extension<FreetonExtraColors>()!;

    return ListenableBuilder(
      listenable: widget.controller,
      builder: (context, _) {
        final ctrl = widget.controller;
        final pills = _buildCountryPills(ctrl.servers);
        final activeFilter = pills.any((p) => p.$2 == _countryFilter) ? _countryFilter : null;
        final list = ctrl.filteredServers(
          query: _searchCtrl.text,
          countryCode: activeFilter,
          sortMode: _sortMode,
        );

        return Material(
          color: scheme.surface,
          child: Padding(
            padding: const EdgeInsets.fromLTRB(14, 4, 14, 12),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Row(
                  children: [
                    if (!widget.embeddedInTab) ...[
                      IconButton(
                        onPressed: () {
                          if (Navigator.canPop(context)) Navigator.pop(context);
                        },
                        icon: const Icon(Icons.arrow_back_rounded),
                        tooltip: 'Quay lại',
                        visualDensity: VisualDensity.compact,
                      ),
                      const SizedBox(width: 4),
                    ],
                    Expanded(
                      child: Text(
                        'Danh sách máy chủ',
                        style: Theme.of(context).textTheme.titleMedium?.copyWith(
                              fontWeight: FontWeight.w700,
                            ),
                      ),
                    ),
                    MenuAnchor(
                      builder: (context, menuCtrl, child) {
                        return FilledButton.tonalIcon(
                          key: const Key('drawer_sort_button'),
                          onPressed: () {
                            if (menuCtrl.isOpen) {
                              menuCtrl.close();
                            } else {
                              menuCtrl.open();
                            }
                          },
                          style: FilledButton.styleFrom(
                            shape: const StadiumBorder(),
                            backgroundColor: scheme.surfaceContainerHigh,
                            foregroundColor: scheme.onSurface,
                            padding: const EdgeInsets.symmetric(horizontal: 12),
                            minimumSize: const Size(0, 32),
                            tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                          ),
                          icon: Icon(Icons.sort_rounded, size: 16, color: scheme.onSurfaceVariant),
                          label: Text(
                            _sortMode.label,
                            style: Theme.of(context).textTheme.labelMedium,
                          ),
                        );
                      },
                      menuChildren: ServerSortMode.values
                          .map(
                            (m) => MenuItemButton(
                              onPressed: () => setState(() => _sortMode = m),
                              leadingIcon: _sortMode == m
                                  ? Icon(Icons.check_rounded, size: 16, color: scheme.primary)
                                  : const SizedBox(width: 16),
                              child: Text(m.label),
                            ),
                          )
                          .toList(),
                    ),
                  ],
                ),
                const SizedBox(height: 8),
                TextField(
                  controller: _searchCtrl,
                  onChanged: (_) => setState(() {}),
                  decoration: InputDecoration(
                    hintText: 'Tìm server, thành phố, quốc gia...',
                    prefixIcon: const Icon(Icons.search_rounded, size: 20),
                    suffixIcon: _searchCtrl.text.isEmpty
                        ? null
                        : IconButton(
                            icon: const Icon(Icons.close_rounded, size: 18),
                            onPressed: () {
                              _searchCtrl.clear();
                              setState(() {});
                            },
                          ),
                    border: OutlineInputBorder(
                      borderRadius: BorderRadius.circular(24),
                      borderSide: BorderSide.none,
                    ),
                    focusedBorder: OutlineInputBorder(
                      borderRadius: BorderRadius.circular(24),
                      borderSide: BorderSide(color: scheme.primary, width: 1.5),
                    ),
                    contentPadding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
                  ),
                ),
                const SizedBox(height: 8),
                SizedBox(
                  height: 38,
                  child: Listener(
                    key: const Key('drawer_country_wheel_area'),
                    onPointerSignal: (event) {
                      if (event is PointerScrollEvent && _chipScrollCtrl.hasClients) {
                        final delta = event.scrollDelta.dy != 0
                            ? event.scrollDelta.dy
                            : event.scrollDelta.dx;
                        _chipScrollCtrl.smoothScrollBy(delta);
                      }
                    },
                    child: ScrollConfiguration(
                      behavior: ScrollConfiguration.of(context).copyWith(
                        dragDevices: const {
                          PointerDeviceKind.touch,
                          PointerDeviceKind.mouse,
                          PointerDeviceKind.trackpad,
                        },
                        scrollbars: false,
                      ),
                      child: ListView.separated(
                        controller: _chipScrollCtrl,
                        scrollDirection: Axis.horizontal,
                        itemCount: pills.length,
                        separatorBuilder: (_, _) => const SizedBox(width: 6),
                        itemBuilder: (context, idx) {
                          final (label, code) = pills[idx];
                          final selected = activeFilter == code;
                          return FilterChip(
                            label: Text(label),
                            selected: selected,
                            showCheckmark: false,
                            visualDensity: VisualDensity.compact,
                            onSelected: (_) => setState(() => _countryFilter = code),
                          );
                        },
                      ),
                    ),
                  ),
                ),
                const SizedBox(height: 8),
                Expanded(
                  child: MotionEnter(
                    key: ValueKey('${activeFilter ?? 'all'}|${_sortMode.name}'),
                    enabled: ctrl.animationsEnabled,
                    beginOffset: const Offset(0, 0.02),
                    duration: FreetonMotion.medium,
                    child: list.isEmpty
                        ? Center(
                            child: Text(
                              'Không tìm thấy máy chủ phù hợp.',
                              style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                                    color: scheme.onSurfaceVariant,
                                  ),
                            ),
                          )
                        : ListView.separated(
                            controller: _listScrollCtrl,
                            itemCount: list.length,
                            separatorBuilder: (_, _) => const SizedBox(height: 6),
                            itemBuilder: (context, idx) {
                              final srv = list[idx];
                              final isSelected = ctrl.selectedServer?.name == srv.name;
                              return _ServerRowCard(
                                server: srv,
                                selected: isSelected,
                                extra: extra,
                                onTap: () {
                                  ctrl.selectAndConnect(srv);
                                  if (widget.embeddedInTab) {
                                    widget.onConnectedNavigateHome?.call();
                                  } else if (Navigator.canPop(context)) {
                                    Navigator.pop(context);
                                  }
                                },
                              );
                            },
                          ),
                  ),
                ),
              ],
            ),
          ),
        );
      },
    );
  }
}

class _ServerRowCard extends StatelessWidget {
  const _ServerRowCard({
    required this.server,
    required this.selected,
    required this.extra,
    required this.onTap,
  });

  final ServerNode server;
  final bool selected;
  final FreetonExtraColors extra;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final bg = selected ? scheme.primaryContainer : scheme.surfaceContainer;
    final fg = selected ? scheme.onPrimaryContainer : scheme.onSurface;
    final subFg = selected ? scheme.onPrimaryContainer.withValues(alpha: 0.8) : scheme.onSurfaceVariant;

    return Card(
      color: bg,
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(16)),
      clipBehavior: Clip.antiAlias,
      child: InkWell(
        onTap: onTap,
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
          child: Row(
            children: [
              CountryFlagBadge(
                countryCode: server.country,
                isWarp: server.isWarp,
                width: 36,
                height: 26,
                borderRadius: 7,
                badgeBorderColor: bg,
              ),
              const SizedBox(width: 10),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      server.name,
                      style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                            color: fg,
                            fontWeight: FontWeight.w600,
                          ),
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                    ),
                    Text(
                      '${countryDisplayName(server.country)}${server.city.isNotEmpty ? " • ${server.city}" : ""}',
                      style: Theme.of(context).textTheme.bodySmall?.copyWith(color: subFg),
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                    ),
                  ],
                ),
              ),
              const SizedBox(width: 6),
              Text(
                server.pingMs != null ? '${server.pingMs!.round()} ms' : '-- ms',
                style: Theme.of(context).textTheme.labelSmall?.copyWith(
                      color: extra.pingColor(server.pingMs),
                      fontWeight: FontWeight.w700,
                    ),
              ),
              const SizedBox(width: 8),
              Text(
                server.load != null ? '${server.load!.round()}%' : '--%',
                style: Theme.of(context).textTheme.labelSmall?.copyWith(
                      color: extra.loadColor(server.load),
                      fontWeight: FontWeight.w600,
                    ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
