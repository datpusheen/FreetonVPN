import 'package:flutter/material.dart';
import 'package:freeton_flutter/ui/motion.dart';
import 'package:freeton_flutter/globe/globe_data.dart';
import 'package:freeton_flutter/globe/globe_widget.dart';
import 'package:freeton_flutter/state/app_controller.dart';
import 'package:freeton_flutter/theme/freeton_theme.dart';
import 'package:freeton_flutter/ui/country_flag_badge.dart';
import 'package:freeton_flutter/ui/dialogs.dart';
import 'package:freeton_flutter/ui/status_card.dart';

class HomeScreen extends StatelessWidget {
  const HomeScreen({
    super.key,
    required this.controller,
    required this.onOpenDrawer,
  });

  final AppController controller;
  final VoidCallback onOpenDrawer;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final extra = Theme.of(context).extension<FreetonExtraColors>()!;

    return ListenableBuilder(
      listenable: controller,
      builder: (context, _) {
        final curSelected = controller.selectedServer ?? AppController.bestServer(controller.servers);
        final tunnel = controller.tunnelState;
        final activeTunnel = tunnel.activeTunnel;
        final connectedServer = (tunnel.isRunning && activeTunnel != null)
            ? (controller.servers
                    .where((s) => s.name == activeTunnel.serverName)
                    .firstOrNull ??
                curSelected)
            : null;
        return Padding(
          padding: const EdgeInsets.fromLTRB(14, 4, 14, 14),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              StatusCard(controller: controller),
              MotionReveal(
                enabled: controller.animationsEnabled,
                visible: controller.capabilities.serviceRepair && !controller.serviceHealth.healthy,
                child: Padding(
                  padding: const EdgeInsets.only(top: 8),
                  child: Container(
                    decoration: BoxDecoration(
                      color: scheme.errorContainer,
                      borderRadius: BorderRadius.circular(16),
                    ),
                    padding: const EdgeInsets.fromLTRB(12, 8, 8, 6),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        Row(
                          children: [
                            Icon(Icons.warning_amber_rounded, color: scheme.onErrorContainer, size: 18),
                            const SizedBox(width: 8),
                            Expanded(
                              child: Text(
                                'FreetonVPNService chưa phản hồi (${controller.serviceHealth.error ?? "không kết nối được"}).',
                                style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                      color: scheme.onErrorContainer,
                                    ),
                                maxLines: 2,
                                overflow: TextOverflow.ellipsis,
                              ),
                            ),
                          ],
                        ),
                        Align(
                          alignment: Alignment.centerRight,
                          child: Wrap(
                            spacing: 4,
                            children: [
                              TextButton(
                                onPressed: () => showServiceRepairDialog(context, controller),
                                style: TextButton.styleFrom(
                                  foregroundColor: scheme.onErrorContainer,
                                  padding: const EdgeInsets.symmetric(horizontal: 8),
                                  minimumSize: const Size(0, 30),
                                  tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                                ),
                                child: const Text('Sửa (UAC)'),
                              ),
                              TextButton(
                                onPressed: controller.refreshStatus,
                                style: TextButton.styleFrom(
                                  foregroundColor: scheme.onErrorContainer,
                                  padding: const EdgeInsets.symmetric(horizontal: 8),
                                  minimumSize: const Size(0, 30),
                                  tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                                ),
                                child: const Text('Thử kiểm tra lại'),
                              ),
                            ],
                          ),
                        ),
                      ],
                    ),
                  ),
                ),
              ),
              Expanded(
                child: Padding(
                  padding: const EdgeInsets.symmetric(vertical: 6),
                  child: GlobeWidget(
                    servers: controller.servers,
                    userOrigin: (controller.userLocation.lat, controller.userLocation.lon),
                    isConnecting: tunnel.isConnecting,
                    tunnelRunning: tunnel.isRunning,
                    tunnelVerified: tunnel.isVerified,
                    animationsEnabled: controller.animationsEnabled,
                    selectedServer: curSelected,
                    connectedServer: connectedServer,
                    onSelectCountry: controller.selectAndConnect,
                  ),
                ),
              ),
              Card(
                color: scheme.surfaceContainer,
                shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(20)),
                clipBehavior: Clip.antiAlias,
                child: InkWell(
                  onTap: onOpenDrawer,
                  child: Padding(
                    padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 12),
                    child: MotionSwitcher(
                      enabled: controller.animationsEnabled,
                      alignment: Alignment.centerLeft,
                      child: KeyedSubtree(
                        key: ValueKey(curSelected?.name ?? '_auto'),
                        child: Row(
                          children: [
                            CountryFlagBadge(
                              countryCode: curSelected?.country,
                              isWarp: curSelected?.isWarp ?? false,
                              width: 40,
                              height: 28,
                              borderRadius: 8,
                              badgeBorderColor: scheme.surfaceContainer,
                            ),
                            const SizedBox(width: 12),
                            Expanded(
                              child: Column(
                                crossAxisAlignment: CrossAxisAlignment.start,
                                mainAxisSize: MainAxisSize.min,
                                children: [
                                  Text(
                                    curSelected?.name ?? 'Tự động chọn tốt nhất',
                                    style: Theme.of(context).textTheme.titleSmall?.copyWith(
                                          color: scheme.onSurface,
                                          fontWeight: FontWeight.w600,
                                        ),
                                    maxLines: 1,
                                    overflow: TextOverflow.ellipsis,
                                  ),
                                  Text(
                                    curSelected == null
                                        ? 'Chạm để mở danh sách máy chủ'
                                        : '${countryDisplayName(curSelected.country)}${curSelected.city.isNotEmpty ? " • ${curSelected.city}" : ""}',
                                    style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                          color: scheme.onSurfaceVariant,
                                        ),
                                    maxLines: 1,
                                    overflow: TextOverflow.ellipsis,
                                  ),
                                ],
                              ),
                            ),
                            if (curSelected != null) ...[
                              const SizedBox(width: 6),
                              _MetricPill(
                                text: curSelected.pingMs != null
                                    ? '${curSelected.pingMs!.round()} ms'
                                    : '-- ms',
                                color: extra.pingColor(curSelected.pingMs),
                              ),
                              const SizedBox(width: 4),
                              _MetricPill(
                                text: curSelected.load != null
                                    ? '${curSelected.load!.round()}%'
                                    : '--%',
                                color: extra.loadColor(curSelected.load),
                              ),
                            ],
                            const SizedBox(width: 4),
                            Icon(Icons.chevron_right_rounded, color: scheme.onSurfaceVariant),
                          ],
                        ),
                      ),
                    ),
                  ),
                ),
              ),
            ],
          ),
        );
      },
    );
  }
}

class _MetricPill extends StatelessWidget {
  const _MetricPill({required this.text, required this.color});

  final String text;
  final Color color;

  @override
  Widget build(BuildContext context) {
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 7, vertical: 3),
      decoration: BoxDecoration(
        color: color.withValues(alpha: 0.14),
        borderRadius: BorderRadius.circular(8),
      ),
      child: Text(
        text,
        style: Theme.of(context).textTheme.labelSmall?.copyWith(
              color: color,
              fontWeight: FontWeight.w600,
            ),
      ),
    );
  }
}
