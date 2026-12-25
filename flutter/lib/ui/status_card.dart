import 'package:flutter/material.dart';
import 'package:freeton_flutter/bridge/models.dart';
import 'package:freeton_flutter/ui/motion.dart';
import 'package:freeton_flutter/globe/globe_data.dart';
import 'package:freeton_flutter/state/app_controller.dart';
import 'package:freeton_flutter/theme/freeton_theme.dart';

class StatusCard extends StatelessWidget {
  const StatusCard({
    super.key,
    required this.controller,
  });

  final AppController controller;

  String _formatDuration(Duration d) {
    final h = d.inHours.toString().padLeft(2, '0');
    final m = (d.inMinutes % 60).toString().padLeft(2, '0');
    final s = (d.inSeconds % 60).toString().padLeft(2, '0');
    return '$h:$m:$s';
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final extra = Theme.of(context).extension<FreetonExtraColors>()!;
    final tunnel = controller.tunnelState;
    final animDur = controller.animationsEnabled
        ? FreetonMotion.medium
        : Duration.zero;

    final Color cardFill;
    final String headline;
    final Color headlineColor;
    final String subtitle;
    final Color subtitleColor;
    final String badgeText;
    final Color badgeBg;
    final Color badgeFg;

    if (tunnel.isConnecting) {
      final srv = controller.selectedServer;
      final srvName = srv?.name ?? 'Proton Server';
      final ip = srv?.entryIp.isNotEmpty == true ? srv!.entryIp : (srv?.domain ?? '');
      final customReason = tunnel.reason?.trim();
      cardFill = extra.warningContainer;
      headline = 'ĐANG KẾT NỐI...';
      headlineColor = extra.onWarningContainer;
      subtitle = (customReason != null && customReason.isNotEmpty)
          ? customReason
          : (ip.isEmpty ? srvName : '$srvName • $ip');
      subtitleColor = extra.onWarningContainer;
      badgeText = 'Đang kết nối';
      badgeBg = Color.lerp(extra.warningContainer, scheme.surface, 0.25)!;
      badgeFg = extra.warning;
    } else if (tunnel.isDisconnecting) {
      cardFill = extra.warningContainer;
      headline = 'ĐANG NGẮT KẾT NỐI...';
      headlineColor = extra.onWarningContainer;
      subtitle = 'Đang ngắt WireGuard Tunnel & hoàn trả mạng...';
      subtitleColor = extra.onWarningContainer;
      badgeText = 'Đang ngắt';
      badgeBg = Color.lerp(extra.warningContainer, scheme.surface, 0.25)!;
      badgeFg = extra.warning;
    } else if (tunnel.isVerified && tunnel.activeTunnel != null) {
      final info = tunnel.activeTunnel!;
      final countryLabel = countryDisplayName(info.country);
      cardFill = scheme.primaryContainer;
      headline = 'ĐÃ KẾT NỐI';
      headlineColor = scheme.onPrimaryContainer;
      subtitle = tunnel.livePublicIp != null
          ? 'Exit IP: ${tunnel.livePublicIp} ($countryLabel)\n${info.entryIp}:${info.port} • ${info.address}'
          : 'Mã hóa qua $countryLabel • ${info.entryIp}:${info.port}\nIP Nội bộ: ${info.address}';
      subtitleColor = scheme.onPrimaryContainer;
      badgeText = _formatDuration(controller.sessionDuration);
      badgeBg = Color.lerp(scheme.primaryContainer, scheme.surface, 0.25)!;
      badgeFg = scheme.onPrimaryContainer;
    } else if (tunnel.status == TunnelStatus.verifying) {
      final srv = tunnel.activeTunnel;
      final srvName = srv?.serverName ?? controller.selectedServer?.name ?? 'VPN Server';
      cardFill = extra.warningContainer;
      headline = 'ĐANG XÁC MINH...';
      headlineColor = extra.onWarningContainer;
      subtitle = 'Đã bắt tay với $srvName — đang xác minh DNS qua đường hầm...';
      subtitleColor = extra.onWarningContainer;
      badgeText = 'Đang xác minh';
      badgeBg = Color.lerp(extra.warningContainer, scheme.surface, 0.25)!;
      badgeFg = extra.warning;
    } else if (tunnel.isRunning) {
      final reason = (tunnel.reason != null && tunnel.reason!.trim().isNotEmpty)
          ? tunnel.reason!.trim()
          : 'Tunnel đang bật nhưng chưa xác minh handshake/DNS.';
      cardFill = extra.warningContainer;
      headline = 'VPN CHƯA XÁC MINH';
      headlineColor = extra.onWarningContainer;
      subtitle = '$reason\nBấm công tắc để ngắt hoặc chọn nước khác.';
      subtitleColor = extra.onWarningContainer;
      badgeText = 'Chưa xác minh';
      badgeBg = Color.lerp(extra.warningContainer, scheme.surface, 0.25)!;
      badgeFg = extra.warning;
    } else {
      cardFill = scheme.surfaceContainer;
      headline = 'CHƯA BẬT VPN';
      headlineColor = scheme.onSurface;
      subtitle = 'Gạt công tắc hoặc chạm quốc gia trên địa cầu';
      subtitleColor = scheme.onSurfaceVariant;
      badgeText = 'Sẵn sàng';
      badgeBg = scheme.surfaceContainerHigh;
      badgeFg = scheme.onSurfaceVariant;
    }

    final switchOn = tunnel.isRunning || tunnel.isConnecting;
    final switchBusy = tunnel.isDisconnecting;

    final textColumn = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        MotionSwitcher(
          enabled: controller.animationsEnabled,
          alignment: Alignment.centerLeft,
          child: Wrap(
            key: ValueKey(headline),
            spacing: 8,
            runSpacing: 4,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              Text(
                headline,
                style: Theme.of(context).textTheme.titleMedium?.copyWith(
                      color: headlineColor,
                      fontWeight: FontWeight.w700,
                      letterSpacing: 0.2,
                    ),
              ),
              AnimatedContainer(
                duration: animDur,
                curve: FreetonMotion.decelerate,
                padding: const EdgeInsets.symmetric(horizontal: 9, vertical: 3),
                decoration: BoxDecoration(
                  color: badgeBg,
                  borderRadius: BorderRadius.circular(10),
                ),
                child: Text(
                  badgeText,
                  style: Theme.of(context).textTheme.labelSmall?.copyWith(
                        color: badgeFg,
                        fontWeight: FontWeight.w600,
                        fontFeatures: const [FontFeature.tabularFigures()],
                      ),
                ),
              ),
            ],
          ),
        ),
        const SizedBox(height: 5),
        MotionSwitcher(
          enabled: controller.animationsEnabled,
          alignment: Alignment.centerLeft,
          child: Text(
            subtitle,
            key: ValueKey(headline),
            style: Theme.of(context).textTheme.bodySmall?.copyWith(
                  color: subtitleColor.withValues(alpha: 0.92),
                  height: 1.3,
                ),
          ),
        ),
      ],
    );

    return AnimatedContainer(
      duration: animDur,
      curve: Curves.easeOutCubic,
      clipBehavior: Clip.antiAlias,
      decoration: BoxDecoration(
        color: cardFill,
        borderRadius: BorderRadius.circular(24),
      ),
      child: Material(
        type: MaterialType.transparency,
        child: InkWell(
          onTap: switchBusy ? null : controller.toggleVpn,
          borderRadius: BorderRadius.circular(24),
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 14),
            child: Row(
              children: [
                Expanded(
                  child: controller.animationsEnabled
                      ? AnimatedSize(
                          duration: FreetonMotion.medium,
                          curve: FreetonMotion.emphasized,
                          alignment: Alignment.topLeft,
                          child: textColumn,
                        )
                      : textColumn,
                ),
                const SizedBox(width: 10),
                Switch(
                  value: switchOn,
                  onChanged: switchBusy ? null : (_) => controller.toggleVpn(),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
