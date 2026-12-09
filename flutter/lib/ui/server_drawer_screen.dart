import 'package:flutter/material.dart';
import 'package:freeton_flutter/bridge/models.dart';
import 'package:freeton_flutter/globe/globe_data.dart';
import 'package:freeton_flutter/state/app_controller.dart';
import 'package:freeton_flutter/theme/freeton_theme.dart';

class ServerDrawerScreen extends StatefulWidget {
  const ServerDrawerScreen({super.key, required this.controller});

  final AppController controller;

  @override
  State<ServerDrawerScreen> createState() => _ServerDrawerScreenState();
}

class _ServerDrawerScreenState extends State<ServerDrawerScreen> {
  final _searchCtrl = TextEditingController();
  String? _countryFilter;
  ServerSortMode _sortMode = ServerSortMode.best;

  static const _quickPills = <(String, String?)>[
    ('Tất cả', null),
    ('Singapore', 'SG'),
    ('Nhật Bản', 'JP'),
    ('Hoa Kỳ', 'US'),
    ('Hà Lan', 'NL'),
  ];

  @override
  void dispose() {
    _searchCtrl.dispose();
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
        final list = ctrl.filteredServers(
          query: _searchCtrl.text,
          countryCode: _countryFilter,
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
                    IconButton(
                      onPressed: () {
                        if (Navigator.canPop(context)) Navigator.pop(context);
                      },
                      icon: const Icon(Icons.arrow_back_rounded),
                      tooltip: 'Quay lại',
                      visualDensity: VisualDensity.compact,
                    ),
                    const SizedBox(width: 4),
                    Expanded(
                      child: Text(
                        'Danh sách máy chủ',
                        style: Theme.of(context).textTheme.titleMedium?.copyWith(
                              fontWeight: FontWeight.w700,
                            ),
                      ),
                    ),
                    PopupMenuButton<ServerSortMode>(
                      initialValue: _sortMode,
                      tooltip: 'Sắp xếp',
                      onSelected: (mode) => setState(() => _sortMode = mode),
                      itemBuilder: (_) => ServerSortMode.values
                          .map((m) => PopupMenuItem(value: m, child: Text(m.label)))
                          .toList(),
                      child: Container(
                        padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 6),
                        decoration: BoxDecoration(
                          color: scheme.surfaceContainerHigh,
                          borderRadius: BorderRadius.circular(12),
                        ),
                        child: Row(
                          mainAxisSize: MainAxisSize.min,
                          children: [
                            Icon(Icons.sort_rounded, size: 16, color: scheme.onSurfaceVariant),
                            const SizedBox(width: 4),
                            Text(
                              _sortMode.label,
                              style: Theme.of(context).textTheme.labelMedium,
                            ),
                          ],
                        ),
                      ),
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
                  height: 36,
                  child: ListView.separated(
                    scrollDirection: Axis.horizontal,
                    itemCount: _quickPills.length,
                    separatorBuilder: (_, _) => const SizedBox(width: 6),
                    itemBuilder: (context, idx) {
                      final (label, code) = _quickPills[idx];
                      final selected = _countryFilter == code;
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
                const SizedBox(height: 8),
                Expanded(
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
                                if (Navigator.canPop(context)) {
                                  Navigator.pop(context);
                                }
                              },
                            );
                          },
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
              Container(
                width: 34,
                height: 34,
                decoration: BoxDecoration(
                  color: server.isWarp
                      ? extra.warpOrange.withValues(alpha: 0.18)
                      : scheme.surfaceContainerHigh,
                  borderRadius: BorderRadius.circular(10),
                ),
                alignment: Alignment.center,
                child: Text(
                  server.isWarp ? 'CF' : server.country.toUpperCase(),
                  style: Theme.of(context).textTheme.labelMedium?.copyWith(
                        color: server.isWarp ? extra.warpOrange : fg,
                        fontWeight: FontWeight.w700,
                      ),
                ),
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
