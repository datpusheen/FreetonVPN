import 'package:flutter/material.dart';
import 'package:freeton_flutter/state/app_controller.dart';
import 'package:freeton_flutter/theme/freeton_theme.dart';

class AccountsSheet extends StatelessWidget {
  const AccountsSheet({super.key, required this.controller});

  final AppController controller;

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
                              : 'Chưa đăng nhập tài khoản Proton.',
                          style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                color: scheme.onSurfaceVariant,
                              ),
                        ),
                        const SizedBox(height: 10),
                        if (controller.isLoggedIn)
                          OutlinedButton.icon(
                            onPressed: () {
                              controller.logout();
                              if (Navigator.canPop(context)) Navigator.pop(context);
                            },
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
                            label: const Text('Đăng nhập'),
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
                            Text(
                              warp?.displayBrand ?? 'Cloudflare WARP (WireGuard)',
                              style: Theme.of(context).textTheme.titleSmall?.copyWith(
                                    fontWeight: FontWeight.w700,
                                  ),
                            ),
                          ],
                        ),
                        const SizedBox(height: 6),
                        Text(
                          warp == null
                              ? 'Chưa kích hoạt. Có thể dùng độc lập không cần tài khoản Proton.'
                              : 'PoP: ${warp.colo ?? "Anycast"} • Ping: ${warp.pingMs?.round() ?? "--"} ms',
                          style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                color: scheme.onSurfaceVariant,
                              ),
                        ),
                        const SizedBox(height: 10),
                        if (controller.warpBusy)
                          const LinearProgressIndicator(minHeight: 3)
                        else if (warp == null)
                          FilledButton.icon(
                            onPressed: controller.registerWarp,
                            icon: const Icon(Icons.flash_on_rounded, size: 16),
                            label: const Text('Kích hoạt tự động'),
                          )
                        else
                          Row(
                            children: [
                              FilledButton.tonal(
                                onPressed: controller.registerWarp,
                                child: const Text('Tạo khóa mới'),
                              ),
                              const SizedBox(width: 8),
                              OutlinedButton(
                                onPressed: controller.deleteWarp,
                                child: const Text('Xóa'),
                              ),
                            ],
                          ),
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
