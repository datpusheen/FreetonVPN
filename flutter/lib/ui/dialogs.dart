import 'package:flutter/material.dart';
import 'package:freeton_flutter/ui/motion.dart';
import 'package:flutter/services.dart';
import 'package:freeton_flutter/bridge/models.dart';
import 'package:freeton_flutter/state/app_controller.dart';
import 'package:freeton_flutter/theme/freeton_theme.dart';

Future<void> showAboutFreetonDialog(
  BuildContext context,
  AppController controller,
) {
  return showDialog<void>(
    context: context,
    builder: (ctx) => _AboutFreetonDialog(controller: controller),
  );
}

class _AboutFreetonDialog extends StatelessWidget {
  const _AboutFreetonDialog({required this.controller});

  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return ListenableBuilder(
      listenable: controller,
      builder: (context, _) {
        return AlertDialog(
          shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(28)),
          contentPadding: const EdgeInsets.fromLTRB(22, 20, 22, 14),
          content: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 328),
            child: SmoothScroll(
              enabled: controller.animationsEnabled,
              builder: (context, scrollCtrl) => SingleChildScrollView(
                controller: scrollCtrl,
                child: Column(
                mainAxisSize: MainAxisSize.min,
                children: [
                  Image.asset(
                    'assets/logo.png',
                    width: 44,
                    height: 44,
                    errorBuilder: (_, _, _) => Icon(
                      Icons.shield_rounded,
                      size: 40,
                      color: scheme.primary,
                    ),
                  ),
                  const SizedBox(height: 8),
                  Text(
                    'Freeton VPN',
                    style: Theme.of(context).textTheme.titleMedium?.copyWith(
                          fontWeight: FontWeight.w700,
                        ),
                  ),
                  GestureDetector(
                    key: const Key('about_version_tap_target'),
                    onTap: controller.registerDevModeTap,
                    child: Padding(
                      padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 4),
                      child: Text(
                        'by pishun • v${controller.appVersion}',
                        style: Theme.of(context).textTheme.bodySmall?.copyWith(
                              color: scheme.primary,
                              fontWeight: FontWeight.w600,
                            ),
                      ),
                    ),
                  ),
                  const SizedBox(height: 8),
                  Text(
                    'Phần mềm kết nối WireGuard tốc độ cao, siêu nhẹ cho các cụm máy chủ Proton VPN Free với thuật toán tự động chọn node tối ưu.',
                    style: Theme.of(context).textTheme.bodySmall?.copyWith(
                          color: scheme.onSurfaceVariant,
                          height: 1.35,
                        ),
                  ),
                  const SizedBox(height: 10),
                  Container(
                    width: double.infinity,
                    padding: const EdgeInsets.all(12),
                    decoration: BoxDecoration(
                      color: scheme.surfaceContainer,
                      borderRadius: BorderRadius.circular(16),
                    ),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          'TUYÊN BỐ PHÁP LÝ (LEGAL DISCLAIMER)',
                          style: Theme.of(context).textTheme.labelSmall?.copyWith(
                                color: scheme.onSurfaceVariant,
                                fontWeight: FontWeight.w700,
                              ),
                        ),
                        const SizedBox(height: 4),
                        Text(
                          'Freeton VPN là một dự án mã nguồn mở độc lập và KHÔNG thuộc sở hữu, KHÔNG liên kết, cũng như KHÔNG được ủy quyền hay tài trợ bởi Proton AG hoặc Proton VPN. Tất cả tên nhãn hiệu, logo và thương hiệu đều thuộc bản quyền của chủ sở hữu tương ứng.',
                          style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                color: scheme.onSurfaceVariant,
                                fontSize: 11,
                                height: 1.3,
                              ),
                        ),
                      ],
                    ),
                  ),
                  if (controller.updateChecking) ...[
                    const SizedBox(height: 10),
                    Row(
                      children: [
                        const SizedBox(
                          width: 14,
                          height: 14,
                          child: CircularProgressIndicator(strokeWidth: 2),
                        ),
                        const SizedBox(width: 8),
                        Text(
                          'Đang kiểm tra phiên bản mới...',
                          style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                color: scheme.primary,
                              ),
                        ),
                      ],
                    ),
                  ] else if (controller.updateCheckMessage != null) ...[
                    const SizedBox(height: 10),
                    Container(
                      width: double.infinity,
                      padding: const EdgeInsets.all(10),
                      decoration: BoxDecoration(
                        color: scheme.surfaceContainer,
                        borderRadius: BorderRadius.circular(12),
                      ),
                      child: Text(
                        controller.updateCheckMessage!,
                        style: Theme.of(context).textTheme.bodySmall?.copyWith(
                              color: scheme.onSurfaceVariant,
                            ),
                      ),
                    ),
                  ],
                ],
              ),
            ),
            ),
          ),
          actions: [
            FilledButton.tonalIcon(
              onPressed: controller.updateChecking
                  ? null
                  : () => controller.checkForUpdates(manual: true),
              icon: const Icon(Icons.refresh_rounded, size: 16),
              label: Text(
                controller.updateChecking ? 'Đang kiểm tra...' : 'Kiểm tra bản mới',
              ),
            ),
            FilledButton(
              onPressed: () => Navigator.of(context).pop(),
              child: const Text('Đóng'),
            ),
          ],
        );
      },
    );
  }
}

Future<void> showServiceRepairDialog(
  BuildContext context,
  AppController controller,
) {
  return showDialog<void>(
    context: context,
    builder: (ctx) => _ServiceRepairDialog(controller: controller),
  );
}

class _ServiceRepairDialog extends StatelessWidget {
  const _ServiceRepairDialog({required this.controller});

  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final extra = Theme.of(context).extension<FreetonExtraColors>()!;

    return ListenableBuilder(
      listenable: controller,
      builder: (context, _) {
        final isHealthy = controller.serviceHealth.healthy ||
            controller.repairPhase == ServiceRepairPhase.succeeded;
        final isBusy = controller.repairPhase == ServiceRepairPhase.launching;

        return AlertDialog(
          shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(28)),
          title: Row(
            children: [
              Icon(
                isHealthy ? Icons.check_circle_rounded : Icons.build_rounded,
                size: 20,
                color: isHealthy ? extra.success : extra.warning,
              ),
              const SizedBox(width: 8),
              Expanded(
                child: Text(
                  'Sửa dịch vụ FreetonVPNService',
                  style: Theme.of(context).textTheme.titleMedium?.copyWith(
                        fontWeight: FontWeight.w700,
                        color: isHealthy ? extra.success : extra.warning,
                      ),
                ),
              ),
            ],
          ),
          content: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 328),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                if (isHealthy)
                  Container(
                    padding: const EdgeInsets.all(12),
                    decoration: BoxDecoration(
                      color: scheme.primaryContainer,
                      borderRadius: BorderRadius.circular(14),
                    ),
                    child: Text(
                      'Dịch vụ nền FreetonVPNService đã sẵn sàng hoạt động.\n\nBạn có thể bật/tắt kết nối WireGuard mà không cần hộp thoại UAC.',
                      style: Theme.of(context).textTheme.bodySmall?.copyWith(
                            color: scheme.onPrimaryContainer,
                            height: 1.35,
                          ),
                    ),
                  )
                else
                  Text(
                    'Freeton VPN sử dụng dịch vụ hệ thống FreetonVPNService để quản lý WireGuard an toàn mà không hỏi quyền quản trị mỗi lần kết nối.\n\nDịch vụ hiện chưa chạy hoặc chưa được cài đặt. Bấm nút bên dưới để cấp quyền UAC một lần và tự động cài đặt/khởi động lại dịch vụ.',
                    style: Theme.of(context).textTheme.bodySmall?.copyWith(
                          color: scheme.onSurfaceVariant,
                          height: 1.35,
                        ),
                  ),
                if (isBusy) ...[
                  const SizedBox(height: 10),
                  Container(
                    padding: const EdgeInsets.all(10),
                    decoration: BoxDecoration(
                      color: scheme.primaryContainer,
                      borderRadius: BorderRadius.circular(12),
                    ),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          'Đang khởi chạy FreetonVPNService.exe --install và chờ dịch vụ phản hồi...',
                          style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                color: scheme.onPrimaryContainer,
                              ),
                        ),
                        const SizedBox(height: 8),
                        const LinearProgressIndicator(minHeight: 3),
                      ],
                    ),
                  ),
                ] else if (controller.repairPhase == ServiceRepairPhase.failed &&
                    controller.repairError != null) ...[
                  const SizedBox(height: 10),
                  Container(
                    padding: const EdgeInsets.all(10),
                    decoration: BoxDecoration(
                      color: scheme.errorContainer,
                      borderRadius: BorderRadius.circular(12),
                    ),
                    child: Text(
                      'Lỗi: ${controller.repairError}',
                      style: Theme.of(context).textTheme.bodySmall?.copyWith(
                            color: scheme.onErrorContainer,
                          ),
                    ),
                  ),
                ],
                if (controller.debugMode) ...[
                  const SizedBox(height: 10),
                  Builder(builder: (context) {
                    final diag = controller.repairDetail ??
                        controller.serviceHealth.error ??
                        '';
                    if (diag.isEmpty) return const SizedBox.shrink();
                    return Container(
                      padding: const EdgeInsets.all(10),
                      decoration: BoxDecoration(
                        color: scheme.surfaceContainer,
                        borderRadius: BorderRadius.circular(12),
                      ),
                      child: SelectableText(
                        '[DEBUG]\n$diag',
                        style: Theme.of(context).textTheme.bodySmall?.copyWith(
                              fontFamily: 'monospace',
                              fontSize: 10.5,
                              color: scheme.onSurfaceVariant,
                            ),
                      ),
                    );
                  }),
                ],
              ],
            ),
          ),
          actions: [
            TextButton(
              onPressed: isBusy ? null : () => Navigator.of(context).pop(),
              child: const Text('Đóng'),
            ),
            if (!isHealthy)
              FilledButton.tonalIcon(
                onPressed: isBusy ? null : controller.refreshStatus,
                icon: const Icon(Icons.refresh_rounded, size: 16),
                label: const Text('Kiểm tra'),
              ),
            if (isHealthy)
              FilledButton.icon(
                onPressed: () => Navigator.of(context).pop(),
                icon: const Icon(Icons.check_rounded, size: 16),
                label: const Text('Xong'),
              )
            else
              FilledButton.icon(
                onPressed: isBusy ? null : controller.repairService,
                icon: const Icon(Icons.build_rounded, size: 16),
                label: Text(isBusy ? 'Đang sửa...' : 'Sửa dịch vụ (UAC)'),
              ),
          ],
        );
      },
    );
  }
}

Future<void> showUpdateDialog(
  BuildContext context,
  AppController controller,
) {
  return showDialog<void>(
    context: context,
    barrierDismissible: !controller.updateDownloading,
    builder: (ctx) => _UpdateDialog(controller: controller),
  );
}

class _UpdateDialog extends StatelessWidget {
  const _UpdateDialog({required this.controller});

  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;

    return ListenableBuilder(
      listenable: controller,
      builder: (context, _) {
        final info = controller.availableUpdate;
        if (info == null) {
          return const SizedBox.shrink();
        }
        final downloading = controller.updateDownloading;

        return AlertDialog(
          shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(28)),
          title: Row(
            children: [
              Icon(Icons.system_update_rounded, color: scheme.primary, size: 22),
              const SizedBox(width: 8),
              Expanded(
                child: Text(
                  'Có bản cập nhật mới',
                  style: Theme.of(context).textTheme.titleMedium?.copyWith(
                        fontWeight: FontWeight.w700,
                      ),
                ),
              ),
            ],
          ),
          content: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 336, maxHeight: 360),
            child: SmoothScroll(
              enabled: controller.animationsEnabled,
              builder: (context, scrollCtrl) => SingleChildScrollView(
                controller: scrollCtrl,
                child: Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Text(
                    'v${controller.appVersion}  →  v${info.version}${info.formattedSize.isNotEmpty ? " (${info.formattedSize})" : ""}',
                    style: Theme.of(context).textTheme.titleSmall?.copyWith(
                          color: scheme.primary,
                          fontWeight: FontWeight.w700,
                        ),
                  ),
                  if (info.title.isNotEmpty) ...[
                    const SizedBox(height: 2),
                    Text(
                      info.title,
                      style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                            fontWeight: FontWeight.w600,
                          ),
                    ),
                  ],
                  if (info.releaseDate.isNotEmpty)
                    Text(
                      'Ngày phát hành: ${info.releaseDate}',
                      style: Theme.of(context).textTheme.bodySmall?.copyWith(
                            color: scheme.onSurfaceVariant,
                          ),
                    ),
                  const SizedBox(height: 10),
                  Container(
                    padding: const EdgeInsets.all(12),
                    decoration: BoxDecoration(
                      color: scheme.surfaceContainer,
                      borderRadius: BorderRadius.circular(14),
                    ),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: info.changelog.isEmpty
                          ? [
                              Text(
                                'Không có thông tin thay đổi.',
                                style: Theme.of(context).textTheme.bodySmall,
                              ),
                            ]
                          : info.changelog.map((line) {
                              final t = line.trim();
                              final text = (t.startsWith('•') ||
                                      t.startsWith('-') ||
                                      t.startsWith('*'))
                                  ? t
                                  : '• $t';
                              return Padding(
                                padding: const EdgeInsets.only(bottom: 4),
                                child: Text(
                                  text,
                                  style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                        color: scheme.onSurfaceVariant,
                                        height: 1.3,
                                      ),
                                ),
                              );
                            }).toList(),
                    ),
                  ),
                  if (!controller.capabilities.autoInstallUpdate && info.hasValidSha256) ...[
                    const SizedBox(height: 10),
                    Container(
                      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
                      decoration: BoxDecoration(
                        color: scheme.surfaceContainer,
                        borderRadius: BorderRadius.circular(12),
                      ),
                      child: Row(
                        children: [
                          Expanded(
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.start,
                              children: [
                                Text(
                                  'MÃ XÁC THỰC SHA-256',
                                  style: Theme.of(context).textTheme.labelSmall?.copyWith(
                                        color: scheme.onSurfaceVariant,
                                        fontWeight: FontWeight.w700,
                                        fontSize: 10,
                                      ),
                                ),
                                const SizedBox(height: 2),
                                SelectableText(
                                  info.sha256,
                                  style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                        fontFamily: 'monospace',
                                        fontSize: 10,
                                        color: scheme.onSurfaceVariant,
                                      ),
                                ),
                              ],
                            ),
                          ),
                          IconButton(
                            tooltip: 'Sao chép SHA-256',
                            visualDensity: VisualDensity.compact,
                            icon: Icon(
                              Icons.copy_rounded,
                              size: 16,
                              color: scheme.onSurfaceVariant,
                            ),
                            onPressed: () {
                              Clipboard.setData(ClipboardData(text: info.sha256));
                              ScaffoldMessenger.maybeOf(context)?.showSnackBar(
                                const SnackBar(content: Text('Đã sao chép mã SHA-256.')),
                              );
                            },
                          ),
                        ],
                      ),
                    ),
                  ],
                  if (downloading) ...[
                    Builder(
                      builder: (context) {
                        final normalizedProgress = controller.updateProgress > 1.0
                            ? (controller.updateProgress / 100.0).clamp(0.0, 1.0)
                            : controller.updateProgress.clamp(0.0, 1.0);
                        return Column(
                          crossAxisAlignment: CrossAxisAlignment.stretch,
                          mainAxisSize: MainAxisSize.min,
                          children: [
                            const SizedBox(height: 12),
                            AnimatedProgressBar(
                              value: normalizedProgress > 0 ? normalizedProgress : null,
                              enabled: controller.animationsEnabled,
                              borderRadius: BorderRadius.circular(4),
                            ),
                            const SizedBox(height: 6),
                            Text(
                              controller.updateTotalBytes > 0
                                  ? 'Đang tải: ${(controller.updateDownloadedBytes / (1024 * 1024)).toStringAsFixed(1)} / ${(controller.updateTotalBytes / (1024 * 1024)).toStringAsFixed(1)} MB (${(normalizedProgress * 100).round()}%)'
                                  : 'Đang tải & xác thực SHA-256...',
                              style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                    color: scheme.primary,
                                  ),
                            ),
                          ],
                        );
                      },
                    ),
                  ],
                  if (controller.updateError != null) ...[
                    const SizedBox(height: 10),
                    Container(
                      padding: const EdgeInsets.all(10),
                      decoration: BoxDecoration(
                        color: scheme.errorContainer,
                        borderRadius: BorderRadius.circular(12),
                      ),
                      child: Text(
                        controller.updateError!,
                        style: Theme.of(context).textTheme.bodySmall?.copyWith(
                              color: scheme.onErrorContainer,
                            ),
                      ),
                    ),
                  ],
                ],
              ),
            ),
            ),
          ),
          actions: [
            if (downloading)
              OutlinedButton(
                onPressed: () {
                  controller.cancelUpdateDownload();
                  Navigator.of(context).pop();
                },
                child: const Text('Hủy tải'),
              )
            else ...[
              TextButton(
                onPressed: () {
                  controller.dismissUpdateDialog();
                  Navigator.of(context).pop();
                },
                child: const Text('Để sau'),
              ),
              FilledButton.icon(
                onPressed: () {
                  if (controller.capabilities.autoInstallUpdate) {
                    controller.downloadUpdate(info);
                  } else {
                    controller.openUrl(info.downloadUrl);
                    controller.dismissUpdateDialog();
                    Navigator.of(context).pop();
                  }
                },
                icon: Icon(
                  controller.capabilities.autoInstallUpdate && info.hasValidSha256
                      ? Icons.download_rounded
                      : Icons.open_in_new_rounded,
                  size: 16,
                ),
                label: Text(
                  controller.capabilities.autoInstallUpdate && info.hasValidSha256
                      ? 'Cập nhật ngay'
                      : 'Tải bản mới',
                ),
              ),
            ],
          ],
        );
      },
    );
  }
}

Future<void> showErrorDetailDialog(
  BuildContext context,
  AppController controller,
) {
  return showDialog<void>(
    context: context,
    builder: (ctx) => _ErrorDetailDialog(controller: controller),
  );
}

class _ErrorDetailDialog extends StatelessWidget {
  const _ErrorDetailDialog({required this.controller});

  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final info = controller.errorDetail;
    if (info == null) return const SizedBox.shrink();

    final displayTitle =
        controller.debugMode ? '${info.title} [Debug Mode]' : info.title;
    final showTechnical =
        controller.debugMode && info.detail.isNotEmpty && info.detail != info.message;

    return AlertDialog(
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(28)),
      title: Row(
        children: [
          Icon(Icons.warning_amber_rounded, color: scheme.error, size: 22),
          const SizedBox(width: 8),
          Expanded(
            child: Text(
              displayTitle,
              style: Theme.of(context).textTheme.titleMedium?.copyWith(
                    color: scheme.error,
                    fontWeight: FontWeight.w700,
                  ),
            ),
          ),
        ],
      ),
      content: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 336),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text(info.message, style: Theme.of(context).textTheme.bodyMedium),
            if (showTechnical) ...[
              const SizedBox(height: 12),
              Text(
                'CHI TIẾT KỸ THUẬT (DEBUG)',
                style: Theme.of(context).textTheme.labelSmall?.copyWith(
                      color: Theme.of(context).extension<FreetonExtraColors>()!.warning,
                      fontWeight: FontWeight.w700,
                    ),
              ),
              const SizedBox(height: 6),
              Container(
                constraints: const BoxConstraints(maxHeight: 160),
                padding: const EdgeInsets.all(10),
                decoration: BoxDecoration(
                  color: scheme.surfaceContainer,
                  borderRadius: BorderRadius.circular(12),
                ),
                child: SmoothScroll(
                  enabled: controller.animationsEnabled,
                  builder: (context, scrollCtrl) => SingleChildScrollView(
                    controller: scrollCtrl,
                    child: SelectableText(
                      info.detail,
                      style: Theme.of(context).textTheme.bodySmall?.copyWith(
                            fontFamily: 'monospace',
                            fontSize: 10.5,
                            color: scheme.onSurfaceVariant,
                          ),
                    ),
                  ),
                ),
              ),
            ],
          ],
        ),
      ),
      actions: [
        if (showTechnical)
          FilledButton.tonalIcon(
            onPressed: () {
              Clipboard.setData(ClipboardData(text: info.detail));
              ScaffoldMessenger.of(context).showSnackBar(
                const SnackBar(content: Text('Đã sao chép chi tiết lỗi.')),
              );
            },
            icon: const Icon(Icons.copy_rounded, size: 16),
            label: const Text('Sao chép lỗi'),
          ),
        FilledButton(
          onPressed: () {
            controller.clearErrorDetail();
            Navigator.of(context).pop();
          },
          child: const Text('Đóng'),
        ),
      ],
    );
  }
}
