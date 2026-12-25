import 'package:flutter/material.dart';
import 'package:freeton_flutter/bridge/models.dart';
import 'package:freeton_flutter/state/app_controller.dart';
import 'package:freeton_flutter/theme/freeton_theme.dart';
import 'package:freeton_flutter/ui/dialogs.dart';
import 'package:freeton_flutter/ui/motion.dart';

typedef SettingsSheet = SettingsScreen;

class SettingsScreen extends StatefulWidget {
  const SettingsScreen({
    super.key,
    required this.controller,
    this.embeddedInTab = false,
  });

  final AppController controller;
  final bool embeddedInTab;

  @override
  State<SettingsScreen> createState() => _SettingsScreenState();
}

class _SettingsScreenState extends State<SettingsScreen> {
  late ClientConfigModel _draft;
  late bool _startupDraft;
  bool _startupDirty = false;
  bool _closeAfterSave = false;
  late final TextEditingController _customUrlCtrl;
  late final TextEditingController _privKeyCtrl;
  late final TextEditingController _dnsCtrl;
  late final TextEditingController _portCtrl;
  late final TextEditingController _excludedCtrl;
  late final SmoothScrollController _scrollCtrl;
  WgConfImportedEvent? _handledImport;
  WgKeyFetchedEvent? _handledFetch;

  @override
  void initState() {
    super.initState();
    final ctrl = widget.controller;
    _draft = ctrl.clientConfig;
    _startupDraft = ctrl.startupEnabled;
    _customUrlCtrl = TextEditingController(text: _draft.customUpdateUrl);
    _privKeyCtrl = TextEditingController(text: _draft.privateKey);
    _dnsCtrl = TextEditingController(text: _draft.dns);
    _portCtrl = TextEditingController(text: _draft.port);
    _excludedCtrl = TextEditingController(text: _draft.excludedIps);
    _scrollCtrl = SmoothScrollController(
      smoothEnabled: () => widget.controller.animationsEnabled,
    );
    _handledImport = ctrl.lastImportedWgConf;
    _handledFetch = ctrl.lastFetchedWgKey;
    ctrl.addListener(_syncFromController);
  }

  void _syncFromController() {
    final ctrl = widget.controller;
    if (ctrl.lastImportedWgConf != null && ctrl.lastImportedWgConf != _handledImport) {
      _handledImport = ctrl.lastImportedWgConf;
      final imp = _handledImport!;
      _privKeyCtrl.text = imp.privateKey;
      if (imp.dns != null && imp.dns!.isNotEmpty) {
        _dnsCtrl.text = imp.dns!;
      }
      _draft = _draft.copyWith(
        privateKey: imp.privateKey,
        publicKey: '',
        expiration: 0,
        address: imp.address ?? _draft.address,
        dns: imp.dns ?? _draft.dns,
      );
    }
    if (ctrl.lastFetchedWgKey != null && ctrl.lastFetchedWgKey != _handledFetch) {
      _handledFetch = ctrl.lastFetchedWgKey;
      final fetched = _handledFetch!;
      _privKeyCtrl.text = fetched.privateKey;
      _draft = _draft.copyWith(
        privateKey: fetched.privateKey,
        publicKey: fetched.publicKey,
        expiration: fetched.expiration,
        address: fetched.address.isNotEmpty ? fetched.address : _draft.address,
      );
    }
    if (_draft.debugMode != ctrl.clientConfig.debugMode) {
      _draft = _draft.copyWith(debugMode: ctrl.clientConfig.debugMode);
    }
    if (!_startupDirty) {
      _startupDraft = ctrl.startupEnabled;
    }
    if (_closeAfterSave && !ctrl.settingsSaving) {
      _closeAfterSave = false;
      if (!ctrl.settingsNoticeIsError && mounted) {
        final message = ctrl.settingsNotice ?? 'Đã lưu & áp dụng cài đặt!';
        final messenger = ScaffoldMessenger.maybeOf(context);
        ctrl.clearSettingsNotice();
        if (!widget.embeddedInTab && Navigator.canPop(context)) {
          Navigator.pop(context);
        }
        messenger
          ?..hideCurrentSnackBar()
          ..showSnackBar(
            SnackBar(
              content: Text(message),
              behavior: SnackBarBehavior.floating,
              duration: const Duration(seconds: 2),
            ),
          );
      }
    }
  }

  @override
  void dispose() {
    widget.controller.removeListener(_syncFromController);
    _customUrlCtrl.dispose();
    _privKeyCtrl.dispose();
    _dnsCtrl.dispose();
    _portCtrl.dispose();
    _excludedCtrl.dispose();
    _scrollCtrl.dispose();
    super.dispose();
  }

  String _formatExpirationLocal(int unixSecs) {
    final dt = DateTime.fromMillisecondsSinceEpoch(unixSecs * 1000).toLocal();
    final d = dt.day.toString().padLeft(2, '0');
    final m = dt.month.toString().padLeft(2, '0');
    final y = dt.year.toString();
    final hh = dt.hour.toString().padLeft(2, '0');
    final mm = dt.minute.toString().padLeft(2, '0');
    return '$d/$m/$y $hh:$mm';
  }

  (String, Color) _keyStatus(BuildContext context) {
    final extra = Theme.of(context).extension<FreetonExtraColors>()!;
    if (_draft.expiration > 0) {
      return (
        '● Trạng thái Key: ${_formatExpirationLocal(_draft.expiration)} (Tự làm mới)',
        extra.success,
      );
    }
    if (_privKeyCtrl.text.trim().isNotEmpty) {
      return ('● Trạng thái Key: Vĩnh viễn / Tĩnh (Key tĩnh)', extra.success);
    }
    return ('● Trạng thái Key: Chưa có Key (tự cấp khi kết nối)', extra.warning);
  }

  Future<void> _saveAll() async {
    final nextCfg = _draft.copyWith(
      privateKey: _privKeyCtrl.text.trim(),
      dns: _dnsCtrl.text.trim(),
      port: _portCtrl.text.trim(),
      excludedIps: _excludedCtrl.text.trim(),
      customUpdateUrl: _customUrlCtrl.text.trim(),
    );
    _draft = nextCfg;
    _closeAfterSave = true;
    await widget.controller.saveSettings(
      nextCfg,
      newStartupEnabled: _startupDirty ? _startupDraft : null,
    );
    _startupDirty = false;
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final extra = Theme.of(context).extension<FreetonExtraColors>()!;

    return ListenableBuilder(
      listenable: widget.controller,
      builder: (context, _) {
        final ctrl = widget.controller;
        final (keyText, keyColor) = _keyStatus(context);
        final sysSwatch = ctrl.windowsAccent ?? const Color(0xFF60A5FA);
        final swatches = <(FreetonThemeMode, Color)>[
          (FreetonThemeMode.teal, const Color(0xFF80D5C6)),
          (FreetonThemeMode.purple, const Color(0xFFCFBCFF)),
          (FreetonThemeMode.oled, Colors.black),
          (FreetonThemeMode.system, sysSwatch),
        ];

        return Material(
          color: scheme.surface,
          child: Padding(
            padding: const EdgeInsets.fromLTRB(14, 4, 14, 12),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Row(
                  children: [
                    if (!widget.embeddedInTab && Navigator.canPop(context))
                      IconButton(
                        onPressed: () => Navigator.pop(context),
                        icon: const Icon(Icons.arrow_back_rounded),
                        tooltip: 'Quay lại',
                        visualDensity: VisualDensity.compact,
                      ),
                    Icon(Icons.settings_rounded, color: scheme.primary, size: 20),
                    const SizedBox(width: 8),
                    Expanded(
                      child: GestureDetector(
                        key: const Key('settings_title_dev_tap'),
                        onTap: () => ctrl.registerDevModeTap(),
                        child: Text(
                          'Cài Đặt Hệ Thống',
                          style: Theme.of(context).textTheme.titleMedium?.copyWith(
                                fontWeight: FontWeight.w700,
                              ),
                        ),
                      ),
                    ),
                    if (ctrl.debugMode)
                      Padding(
                        padding: const EdgeInsets.only(right: 4),
                        child: FilledButton.tonal(
                          onPressed: () {
                            final toggled = _draft.copyWith(debugMode: false);
                            setState(() => _draft = toggled);
                            ctrl.saveSettings(toggled);
                          },
                          style: FilledButton.styleFrom(
                            shape: const StadiumBorder(),
                            padding: const EdgeInsets.symmetric(horizontal: 10),
                            minimumSize: const Size(0, 28),
                          ),
                          child: const Text('DEV MODE'),
                        ),
                      ),
                    IconButton(
                      tooltip: 'Giới thiệu Freeton VPN',
                      onPressed: () => showAboutFreetonDialog(context, ctrl),
                      icon: Icon(Icons.info_outline_rounded, color: scheme.onSurfaceVariant),
                      visualDensity: VisualDensity.compact,
                    ),
                  ],
                ),
                if (ctrl.settingsNotice != null) ...[
                  const SizedBox(height: 6),
                  Container(
                    padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
                    decoration: BoxDecoration(
                      color: ctrl.settingsNoticeIsError
                          ? scheme.errorContainer
                          : extra.successContainer,
                      borderRadius: BorderRadius.circular(14),
                    ),
                    child: Text(
                      ctrl.settingsNotice!,
                      style: Theme.of(context).textTheme.bodySmall?.copyWith(
                            color: ctrl.settingsNoticeIsError
                                ? scheme.onErrorContainer
                                : extra.onSuccessContainer,
                          ),
                    ),
                  ),
                ],
                const SizedBox(height: 8),
                Expanded(
                  child: ListView(
                    controller: _scrollCtrl,
                    children: [
                      if (ctrl.debugMode) ...[
                        _sectionCard(
                          context,
                          icon: Icons.terminal_rounded,
                          title: 'CÀI ĐẶT DEV (DEV MODE)',
                          children: [
                            Text(
                              'UPDATE MANIFEST URL (ĐỂ TRỐNG = PRODUCTION)',
                              style: Theme.of(context).textTheme.labelSmall?.copyWith(
                                    color: scheme.onSurfaceVariant,
                                    fontWeight: FontWeight.w700,
                                  ),
                            ),
                            const SizedBox(height: 4),
                            TextField(
                              controller: _customUrlCtrl,
                              style: const TextStyle(fontFamily: 'monospace', fontSize: 12),
                              decoration: const InputDecoration(
                                hintText: 'https://.../version-rust.json',
                              ),
                            ),
                            const SizedBox(height: 8),
                            Row(
                              children: [
                                Expanded(
                                  child: OutlinedButton(
                                    onPressed: () => setState(() => _customUrlCtrl.clear()),
                                    child: const Text('Mặc định'),
                                  ),
                                ),
                                const SizedBox(width: 8),
                                Expanded(
                                  child: FilledButton.tonalIcon(
                                    onPressed: ctrl.updateChecking
                                        ? null
                                        : () => ctrl.checkForUpdates(
                                              manual: true,
                                              customUrl: _customUrlCtrl.text,
                                            ),
                                    icon: const Icon(Icons.refresh_rounded, size: 16),
                                    label: Text(
                                      ctrl.updateChecking ? 'Đang kiểm tra...' : 'Kiểm tra URL',
                                    ),
                                  ),
                                ),
                              ],
                            ),
                            if (ctrl.capabilities.windowControls) ...[
                              const SizedBox(height: 8),
                              Row(
                                children: [
                                  Expanded(
                                    child: FilledButton.tonalIcon(
                                      onPressed: ctrl.openRealtimeLogCli,
                                      icon: const Icon(Icons.terminal_rounded, size: 16),
                                      label: const Text('Log Realtime (CLI)'),
                                    ),
                                  ),
                                  const SizedBox(width: 8),
                                  Expanded(
                                    child: OutlinedButton.icon(
                                      onPressed: ctrl.openLogFolder,
                                      icon: const Icon(Icons.folder_open_rounded, size: 16),
                                      label: const Text('Mở thư mục Log'),
                                    ),
                                  ),
                                ],
                              ),
                            ],
                            if (ctrl.selectedServer != null) ...[
                              const SizedBox(height: 8),
                              OutlinedButton.icon(
                                onPressed: ctrl.exportingConf
                                    ? null
                                    : () => ctrl.exportWgConf(ctrl.selectedServer!),
                                icon: const Icon(Icons.download_rounded, size: 16),
                                label: Text(
                                  ctrl.exportingConf
                                      ? 'Đang xuất...'
                                      : 'Xuất .conf (${ctrl.selectedServer!.name})',
                                ),
                              ),
                              if (ctrl.exportNotice != null) ...[
                                const SizedBox(height: 4),
                                Text(
                                  ctrl.exportNotice!,
                                  style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                        color: scheme.onSurfaceVariant,
                                      ),
                                ),
                              ],
                            ],
                          ],
                        ),
                        const SizedBox(height: 8),
                      ],
                      _sectionCard(
                        context,
                        icon: Icons.settings_rounded,
                        title: 'CÀI ĐẶT ỨNG DỤNG',
                        children: [
                          if (ctrl.capabilities.windowsStartup)
                            SwitchListTile(
                              contentPadding: EdgeInsets.zero,
                              title: const Text('Khởi động cùng Windows (Startup)'),
                              value: _startupDraft,
                              onChanged: (v) {
                                setState(() {
                                  _startupDraft = v;
                                  _startupDirty = true;
                                });
                              },
                            ),
                          SwitchListTile(
                            contentPadding: EdgeInsets.zero,
                            title: const Text('Hiệu ứng chuyển động (Animations)'),
                            value: _draft.animationsEnabled,
                            onChanged: (v) {
                              setState(() => _draft = _draft.copyWith(animationsEnabled: v));
                              ctrl.setAnimationsEnabled(v);
                            },
                          ),
                          const SizedBox(height: 4),
                          Text(
                            'Bảng màu (Material 3)',
                            style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                  color: scheme.onSurfaceVariant,
                                ),
                          ),
                          const SizedBox(height: 6),
                          Wrap(
                            spacing: 6,
                            runSpacing: 6,
                            children: swatches.map((entry) {
                              final (mode, swatch) = entry;
                              final selected = _draft.uiTheme == mode;
                              return ChoiceChip(
                                selected: selected,
                                label: Text(
                                  mode == FreetonThemeMode.system && !ctrl.capabilities.windowControls
                                      ? 'Hệ thống'
                                      : mode.label,
                                ),
                                avatar: CircleAvatar(backgroundColor: swatch, radius: 7),
                                visualDensity: VisualDensity.compact,
                                onSelected: (_) {
                                  setState(() => _draft = _draft.copyWith(uiTheme: mode));
                                  ctrl.setThemeMode(mode);
                                },
                              );
                            }).toList(),
                          ),
                          const SizedBox(height: 4),
                          SwitchListTile(
                            contentPadding: EdgeInsets.zero,
                            title: const Text('Tự động kiểm tra bản cập nhật'),
                            value: _draft.autoCheckUpdate,
                            onChanged: (v) {
                              setState(() => _draft = _draft.copyWith(autoCheckUpdate: v));
                            },
                          ),
                          const SizedBox(height: 6),
                          Row(
                            children: [
                              Expanded(
                                child: OutlinedButton.icon(
                                  onPressed: ctrl.updateChecking
                                      ? null
                                      : () => ctrl.checkForUpdates(manual: true),
                                  icon: const Icon(Icons.refresh_rounded, size: 16),
                                  label: Text(
                                    ctrl.updateChecking ? 'Đang kiểm tra...' : 'Kiểm tra bản mới',
                                  ),
                                ),
                              ),
                              if (ctrl.capabilities.serviceRepair) ...[
                                const SizedBox(width: 8),
                                Expanded(
                                  child: FilledButton.tonalIcon(
                                    onPressed: () => showServiceRepairDialog(context, ctrl),
                                    icon: const Icon(Icons.build_rounded, size: 16),
                                    label: const Text('Sửa dịch vụ VPN'),
                                  ),
                                ),
                              ],
                            ],
                          ),
                          if (ctrl.updateCheckMessage != null) ...[
                            const SizedBox(height: 6),
                            Text(
                              ctrl.updateCheckMessage!,
                              style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                    color: scheme.onSurfaceVariant,
                                  ),
                            ),
                          ],
                        ],
                      ),
                      if (ctrl.capabilities.serviceRepair) ...[
                        const SizedBox(height: 8),
                        _sectionCard(
                          context,
                          icon: Icons.build_rounded,
                          title: 'DỊCH VỤ NỀN WIREGUARD',
                          children: [
                            Text(
                              ctrl.serviceHealth.healthy
                                  ? '● FreetonVPNService: Đang hoạt động'
                                  : '⚠ FreetonVPNService: Chưa sẵn sàng',
                              style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                    color: ctrl.serviceHealth.healthy
                                        ? extra.success
                                        : extra.warning,
                                    fontWeight: FontWeight.w700,
                                  ),
                            ),
                            const SizedBox(height: 8),
                            Row(
                              children: [
                                Expanded(
                                  child: FilledButton.tonalIcon(
                                    onPressed: ctrl.repairPhase == ServiceRepairPhase.launching
                                        ? null
                                        : () => showServiceRepairDialog(context, ctrl),
                                    icon: const Icon(Icons.build_rounded, size: 16),
                                    label: const Text('Sửa dịch vụ (UAC)'),
                                  ),
                                ),
                                const SizedBox(width: 8),
                                OutlinedButton.icon(
                                  onPressed: ctrl.refreshStatus,
                                  icon: const Icon(Icons.refresh_rounded, size: 16),
                                  label: const Text('Kiểm tra'),
                                ),
                              ],
                            ),
                          ],
                        ),
                      ],
                      const SizedBox(height: 8),
                      _sectionCard(
                        context,
                        icon: Icons.shield_rounded,
                        title: 'CÀI ĐẶT WIREGUARD & MẠNG',
                        children: [
                          Text(
                            keyText,
                            style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                  color: keyColor,
                                  fontWeight: FontWeight.w700,
                                ),
                          ),
                          if (_draft.address.trim().isNotEmpty &&
                              _draft.address.trim() != '10.2.0.2/32')
                            Text(
                              'Interface IP: ${_draft.address}',
                              style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                    color: scheme.onSurfaceVariant,
                                  ),
                            ),
                          const SizedBox(height: 8),
                          Row(
                            children: [
                              Expanded(
                                child: FilledButton.tonalIcon(
                                  onPressed: ctrl.fetchingWgKey ? null : ctrl.fetchWgKey,
                                  icon: const Icon(Icons.key_rounded, size: 16),
                                  label: Text(
                                    ctrl.fetchingWgKey ? 'Đang cấp Key...' : 'Cấp Key mới (API)',
                                  ),
                                ),
                              ),
                              const SizedBox(width: 8),
                              Expanded(
                                child: OutlinedButton.icon(
                                  onPressed: ctrl.importingWgConf ? null : ctrl.importWgConf,
                                  icon: const Icon(Icons.file_open_rounded, size: 16),
                                  label: Text(
                                    ctrl.importingWgConf ? 'Đang mở...' : 'Nhập file .conf',
                                  ),
                                ),
                              ),
                            ],
                          ),
                          const SizedBox(height: 8),
                          OutlinedButton.icon(
                            onPressed: (ctrl.selectedServer == null || ctrl.exportingConf)
                                ? null
                                : () => ctrl.exportWgConf(ctrl.selectedServer!),
                            icon: const Icon(Icons.download_rounded, size: 16),
                            label: Text(
                              ctrl.exportingConf
                                  ? 'Đang xuất...'
                                  : ctrl.selectedServer != null
                                      ? 'Xuất file .conf (${ctrl.selectedServer!.name})'
                                      : 'Xuất file .conf',
                            ),
                          ),
                          if (ctrl.exportNotice != null) ...[
                            const SizedBox(height: 4),
                            Text(
                              ctrl.exportNotice!,
                              style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                    color: scheme.onSurfaceVariant,
                                  ),
                            ),
                          ],
                          const SizedBox(height: 10),
                          Text(
                            'WIREGUARD PRIVATE KEY',
                            style: Theme.of(context).textTheme.labelSmall?.copyWith(
                                  color: scheme.onSurfaceVariant,
                                  fontWeight: FontWeight.w700,
                                ),
                          ),
                          const SizedBox(height: 4),
                          TextField(
                            controller: _privKeyCtrl,
                            style: const TextStyle(fontFamily: 'monospace', fontSize: 12),
                            decoration: const InputDecoration(hintText: 'Base64 PrivateKey'),
                          ),
                          const SizedBox(height: 8),
                          Row(
                            children: [
                              Expanded(
                                child: Column(
                                  crossAxisAlignment: CrossAxisAlignment.start,
                                  children: [
                                    Text(
                                      'DNS SERVER',
                                      style: Theme.of(context).textTheme.labelSmall?.copyWith(
                                            color: scheme.onSurfaceVariant,
                                            fontWeight: FontWeight.w700,
                                          ),
                                    ),
                                    const SizedBox(height: 4),
                                    TextField(controller: _dnsCtrl),
                                  ],
                                ),
                              ),
                              const SizedBox(width: 8),
                              Expanded(
                                child: Column(
                                  crossAxisAlignment: CrossAxisAlignment.start,
                                  children: [
                                    Text(
                                      'PORT WIREGUARD',
                                      style: Theme.of(context).textTheme.labelSmall?.copyWith(
                                            color: scheme.onSurfaceVariant,
                                            fontWeight: FontWeight.w700,
                                          ),
                                    ),
                                    const SizedBox(height: 4),
                                    TextField(controller: _portCtrl),
                                  ],
                                ),
                              ),
                            ],
                          ),
                          const SizedBox(height: 6),
                          SwitchListTile(
                            contentPadding: EdgeInsets.zero,
                            title: const Text('Cho phép truy cập mạng LAN nội bộ'),
                            subtitle: const Text(
                              'Bỏ qua VPN cho 192.168.0.0/16, 172.16.0.0/12, 10.0.0.0/8, 169.254.0.0/16 (giữ DNS VPN).',
                              style: TextStyle(fontSize: 11),
                            ),
                            value: _draft.allowLanAccess,
                            onChanged: (v) {
                              setState(() => _draft = _draft.copyWith(allowLanAccess: v));
                            },
                          ),
                          const SizedBox(height: 4),
                          Text(
                            'IP / CIDR KHÔNG QUA VPN (BỔ SUNG)',
                            style: Theme.of(context).textTheme.labelSmall?.copyWith(
                                  color: scheme.onSurfaceVariant,
                                  fontWeight: FontWeight.w700,
                                ),
                          ),
                          const SizedBox(height: 4),
                          TextField(
                            controller: _excludedCtrl,
                            style: const TextStyle(fontFamily: 'monospace', fontSize: 12),
                            decoration: const InputDecoration(
                              hintText: 'Vd: 192.168.1.0/24, 100.64.0.0/10',
                            ),
                          ),
                        ],
                      ),
                    ],
                  ),
                ),
                const SizedBox(height: 10),
                Row(
                  children: [
                    if (!widget.embeddedInTab) ...[
                      Expanded(
                        flex: 2,
                        child: OutlinedButton(
                          onPressed: () {
                            if (Navigator.canPop(context)) Navigator.pop(context);
                          },
                          child: const Text('Đóng'),
                        ),
                      ),
                      const SizedBox(width: 8),
                    ],
                    Expanded(
                      flex: 3,
                      child: FilledButton.icon(
                        onPressed: ctrl.settingsSaving ? null : _saveAll,
                        icon: const Icon(Icons.save_rounded, size: 16),
                        label: Text(ctrl.settingsSaving ? 'Đang lưu...' : 'Lưu & Áp dụng'),
                      ),
                    ),
                  ],
                ),
              ],
            ),
          ),
        );
      },
    );
  }

  Widget _sectionCard(
    BuildContext context, {
    required IconData icon,
    required String title,
    required List<Widget> children,
  }) {
    final scheme = Theme.of(context).colorScheme;
    return Card(
      color: scheme.surfaceContainer,
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(18)),
      child: Padding(
        padding: const EdgeInsets.all(12),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Row(
              children: [
                Icon(icon, size: 15, color: scheme.primary),
                const SizedBox(width: 6),
                Text(
                  title,
                  style: Theme.of(context).textTheme.labelMedium?.copyWith(
                        color: scheme.primary,
                        fontWeight: FontWeight.w700,
                      ),
                ),
              ],
            ),
            const SizedBox(height: 8),
            ...children,
          ],
        ),
      ),
    );
  }
}
