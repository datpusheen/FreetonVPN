import 'package:flutter/material.dart';
import 'package:freeton_flutter/state/app_controller.dart';
import 'package:freeton_flutter/theme/freeton_theme.dart';

class AccountsSheet extends StatelessWidget {
  const AccountsSheet({super.key, required this.controller});

  final AppController controller;

  Future<void> _confirmLogout(BuildContext context) async {
    final scheme = Theme.of(context).colorScheme;
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(24)),
        title: const Text('Tài khoản'),
        content: const Text(
          'Đang lưu phiên đăng nhập.\n\nBạn có muốn đăng xuất để đổi tài khoản không?',
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(false),
            child: const Text('Hủy'),
          ),
          FilledButton.icon(
            style: FilledButton.styleFrom(
              backgroundColor: scheme.errorContainer,
              foregroundColor: scheme.onErrorContainer,
            ),
            onPressed: () => Navigator.of(ctx).pop(true),
            icon: const Icon(Icons.logout_rounded, size: 16),
            label: const Text('Đăng xuất'),
          ),
        ],
      ),
    );
    if (confirmed == true) {
      await controller.logout();
      if (context.mounted && Navigator.canPop(context)) {
        Navigator.pop(context);
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final extra = Theme.of(context).extension<FreetonExtraColors>()!;

    return ListenableBuilder(
      listenable: controller,
      builder: (context, _) {
        final warp = controller.warp;
        return SafeArea(
          child: Padding(
            padding: const EdgeInsets.fromLTRB(16, 12, 16, 20),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Text(
                  'Tài khoản & Nguồn VPN',
                  style: Theme.of(context).textTheme.titleMedium?.copyWith(
                        fontWeight: FontWeight.w700,
                      ),
                ),
                const SizedBox(height: 4),
                Text(
                  'Quản lý đăng nhập Proton VPN và cấu hình Cloudflare WARP (WireGuard).',
                  style: Theme.of(context).textTheme.bodySmall?.copyWith(
                        color: scheme.onSurfaceVariant,
                      ),
                ),
                const SizedBox(height: 12),
                Card(
                  color: scheme.surfaceContainerHigh,
                  shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(16)),
                  child: Padding(
                    padding: const EdgeInsets.all(14),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Row(
                          children: [
                            Icon(
                              Icons.shield_rounded,
                              size: 18,
                              color: controller.isLoggedIn ? scheme.primary : scheme.onSurfaceVariant,
                            ),
                            const SizedBox(width: 8),
                            Text(
                              'Proton VPN',
                              style: Theme.of(context).textTheme.titleSmall?.copyWith(
                                    fontWeight: FontWeight.w700,
                                  ),
                            ),
                          ],
                        ),
                        const SizedBox(height: 6),
                        Text(
                          controller.isLoggedIn
                              ? (controller.activeAccount ?? 'Đã đăng nhập')
                              : 'Chưa đăng nhập tài khoản Proton Free.',
                          style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                color: scheme.onSurfaceVariant,
                              ),
                        ),
                        const SizedBox(height: 10),
                        if (controller.isLoggedIn)
                          OutlinedButton.icon(
                            onPressed: () => _confirmLogout(context),
                            icon: const Icon(Icons.logout_rounded, size: 16),
                            label: const Text('Đăng xuất'),
                          )
                        else
                          FilledButton.tonalIcon(
                            onPressed: () {
                              controller.openLoginFromAccounts();
                              if (Navigator.canPop(context)) Navigator.pop(context);
                            },
                            icon: const Icon(Icons.login_rounded, size: 16),
                            label: const Text('Đăng nhập Proton VPN'),
                          ),
                      ],
                    ),
                  ),
                ),
                const SizedBox(height: 10),
                Card(
                  color: scheme.surfaceContainerHigh,
                  shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(16)),
                  child: Padding(
                    padding: const EdgeInsets.all(14),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Row(
                          children: [
                            Icon(
                              Icons.bolt_rounded,
                              size: 18,
                              color: warp != null ? extra.warpOrange : scheme.onSurfaceVariant,
                            ),
                            const SizedBox(width: 8),
                            Expanded(
                              child: Text(
                                warp?.displayBrand ?? 'Cloudflare WARP (WireGuard)',
                                style: Theme.of(context).textTheme.titleSmall?.copyWith(
                                      fontWeight: FontWeight.w700,
                                    ),
                              ),
                            ),
                            if (warp?.isWarpPlus == true)
                              Container(
                                padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 2),
                                decoration: BoxDecoration(
                                  color: extra.warpOrange.withValues(alpha: 0.16),
                                  borderRadius: BorderRadius.circular(6),
                                ),
                                child: Text(
                                  'PLUS',
                                  style: Theme.of(context).textTheme.labelSmall?.copyWith(
                                        color: extra.warpOrange,
                                        fontWeight: FontWeight.w700,
                                        fontSize: 10,
                                      ),
                                ),
                              ),
                          ],
                        ),
                        const SizedBox(height: 6),
                        Text(
                          warp == null
                              ? 'Chưa kích hoạt — tạo nhanh khóa WARP hoặc nạp file wgcf .conf.'
                              : 'PoP: ${warp.colo ?? "Anycast"}${warp.city != null ? " (${warp.city})" : ""} • Ping: ${warp.pingMs?.round() ?? "--"} ms',
                          style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                color: scheme.onSurfaceVariant,
                              ),
                        ),
                        const SizedBox(height: 10),
                        if (controller.warpBusy)
                          const LinearProgressIndicator(minHeight: 3)
                        else if (warp == null)
                          Row(
                            children: [
                              Expanded(
                                child: FilledButton.icon(
                                  onPressed: controller.registerWarp,
                                  icon: const Icon(Icons.flash_on_rounded, size: 16),
                                  label: const Text('Kích hoạt tự động'),
                                ),
                              ),
                              const SizedBox(width: 8),
                              OutlinedButton.icon(
                                onPressed: controller.importWarpConf,
                                icon: const Icon(Icons.file_open_rounded, size: 16),
                                label: const Text('Nhập .conf'),
                              ),
                            ],
                          )
                        else
                          Row(
                            children: [
                              FilledButton.tonal(
                                onPressed: controller.registerWarp,
                                child: const Text('Tạo mới'),
                              ),
                              const SizedBox(width: 8),
                              OutlinedButton(
                                onPressed: controller.importWarpConf,
                                child: const Text('Nhập .conf'),
                              ),
                              const SizedBox(width: 8),
                              OutlinedButton(
                                onPressed: controller.deleteWarp,
                                style: OutlinedButton.styleFrom(
                                  foregroundColor: scheme.error,
                                ),
                                child: const Text('Xóa'),
                              ),
                            ],
                          ),
                        if (controller.warpNotice != null) ...[
                          const SizedBox(height: 8),
                          Text(
                            controller.warpNotice!,
                            style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                  color: scheme.primary,
                                ),
                          ),
                        ],
                      ],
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
