import 'dart:math' as math;

import 'package:flutter/material.dart';
import 'package:freeton_flutter/bridge/models.dart';
import 'package:freeton_flutter/state/app_controller.dart';
import 'package:freeton_flutter/theme/freeton_theme.dart';
import 'package:freeton_flutter/ui/dialogs.dart';
import 'package:freeton_flutter/ui/motion.dart';

typedef SettingsSheet = SettingsScreen;

const double _kCardRadius = 18.0;
const double _kSwitchRadius = 12.0;
const double _kHighlightBoxRadius = 14.0;
const double _kButtonHeight = 40.0;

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
  bool _wgExpanded = false;
  late bool _serviceExpanded;
  late bool _lastServiceHealthy;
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
    _lastServiceHealthy = ctrl.serviceHealth.healthy;
    _serviceExpanded = !_lastServiceHealthy;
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
    final currentHealthy = ctrl.serviceHealth.healthy;
    if (_lastServiceHealthy && !currentHealthy) {
      _serviceExpanded = true;
    }
    _lastServiceHealthy = currentHealthy;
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

  (String, Color) _keyHeaderSummary(BuildContext context) {
    final extra = Theme.of(context).extension<FreetonExtraColors>()!;
    if (_draft.expiration > 0) {
      return ('● Key tự làm mới • Khóa, DNS, cổng, LAN', extra.success);
    }
    if (_privKeyCtrl.text.trim().isNotEmpty) {
      return ('● Key tĩnh • Khóa, DNS, cổng, LAN', extra.success);
    }
    return ('● Tự cấp Key • Khóa, DNS, cổng, LAN', extra.warning);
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

  ButtonStyle get _actionFilledStyle => FilledButton.styleFrom(
        minimumSize: const Size(0, _kButtonHeight),
        maximumSize: const Size(double.infinity, _kButtonHeight),
        padding: const EdgeInsets.symmetric(horizontal: 12),
        tapTargetSize: MaterialTapTargetSize.shrinkWrap,
      );

  ButtonStyle get _actionOutlinedStyle => OutlinedButton.styleFrom(
        minimumSize: const Size(0, _kButtonHeight),
        maximumSize: const Size(double.infinity, _kButtonHeight),
        padding: const EdgeInsets.symmetric(horizontal: 12),
        tapTargetSize: MaterialTapTargetSize.shrinkWrap,
      );

  ButtonStyle get _footerFilledStyle => FilledButton.styleFrom(
        minimumSize: const Size(0, _kButtonHeight),
        maximumSize: const Size(double.infinity, _kButtonHeight),
        padding: const EdgeInsets.symmetric(horizontal: 12),
        tapTargetSize: MaterialTapTargetSize.shrinkWrap,
      );

  ButtonStyle get _footerOutlinedStyle => OutlinedButton.styleFrom(
        minimumSize: const Size(0, _kButtonHeight),
        maximumSize: const Size(double.infinity, _kButtonHeight),
        padding: const EdgeInsets.symmetric(horizontal: 12),
        tapTargetSize: MaterialTapTargetSize.shrinkWrap,
      );

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final extra = Theme.of(context).extension<FreetonExtraColors>()!;

    return ListenableBuilder(
      listenable: widget.controller,
      builder: (context, _) {
        final ctrl = widget.controller;
        final (keyText, keyColor) = _keyStatus(context);
        final (wgSummary, wgSummaryColor) = _keyHeaderSummary(context);
        final sysSwatch = ctrl.windowsAccent ?? const Color(0xFF60A5FA);
        final swatches = <_ColorSwatchDescriptor>[
          const _ColorSwatchDescriptor(
            mode: FreetonThemeMode.teal,
            swatchColor: Color(0xFF80D5C6),
            tooltipLabel: 'Xanh ngọc',
            needsDarkOutline: false,
            widgetKey: Key('settings_theme_swatch_teal'),
          ),
          const _ColorSwatchDescriptor(
            mode: FreetonThemeMode.purple,
            swatchColor: Color(0xFFCFBCFF),
            tooltipLabel: 'Tím',
            needsDarkOutline: false,
            widgetKey: Key('settings_theme_swatch_purple'),
          ),
          const _ColorSwatchDescriptor(
            mode: FreetonThemeMode.oled,
            swatchColor: Colors.black,
            tooltipLabel: 'OLED',
            needsDarkOutline: true,
            widgetKey: Key('settings_theme_swatch_oled'),
          ),
          _ColorSwatchDescriptor(
            mode: FreetonThemeMode.system,
            swatchColor: sysSwatch,
            tooltipLabel: ctrl.capabilities.windowControls ? 'Windows' : 'Hệ thống',
            needsDarkOutline: ThemeData.estimateBrightnessForColor(sysSwatch) == Brightness.dark,
            widgetKey: const Key('settings_theme_swatch_system'),
          ),
        ];

        final exportLabel = ctrl.exportingConf
            ? 'Đang xuất...'
            : ctrl.selectedServer != null
                ? 'Xuất .conf (${ctrl.selectedServer!.name})'
                : 'Xuất .conf';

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
                          child: _singleLineLabel('DEV MODE'),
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
                      borderRadius: BorderRadius.circular(_kHighlightBoxRadius),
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
                            _railPadding(
                              child: Column(
                                crossAxisAlignment: CrossAxisAlignment.stretch,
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
                                  _pairedButtonRow(
                                    left: OutlinedButton(
                                      style: _actionOutlinedStyle,
                                      onPressed: () => setState(() => _customUrlCtrl.clear()),
                                      child: _singleLineLabel('Mặc định'),
                                    ),
                                    right: FilledButton.tonalIcon(
                                      style: _actionFilledStyle,
                                      onPressed: ctrl.updateChecking
                                          ? null
                                          : () => ctrl.checkForUpdates(
                                                manual: true,
                                                customUrl: _customUrlCtrl.text,
                                              ),
                                      icon: const Icon(Icons.refresh_rounded, size: 16),
                                      label: _singleLineLabel(
                                        ctrl.updateChecking ? 'Đang kiểm tra...' : 'Kiểm tra URL',
                                      ),
                                    ),
                                  ),
                                  if (ctrl.capabilities.windowControls) ...[
                                    const SizedBox(height: 8),
                                    _pairedButtonRow(
                                      left: FilledButton.tonalIcon(
                                        style: _actionFilledStyle,
                                        onPressed: ctrl.openRealtimeLogCli,
                                        icon: const Icon(Icons.terminal_rounded, size: 16),
                                        label: _singleLineLabel('Log Realtime'),
                                      ),
                                      right: OutlinedButton.icon(
                                        style: _actionOutlinedStyle,
                                        onPressed: ctrl.openLogFolder,
                                        icon: const Icon(Icons.folder_open_rounded, size: 16),
                                        label: _singleLineLabel('Thư mục Log'),
                                      ),
                                    ),
                                  ],
                                  if (ctrl.selectedServer != null) ...[
                                    const SizedBox(height: 8),
                                    _fullWidthButton(
                                      OutlinedButton.icon(
                                        style: _actionOutlinedStyle,
                                        onPressed: ctrl.exportingConf
                                            ? null
                                            : () => ctrl.exportWgConf(ctrl.selectedServer!),
                                        icon: const Icon(Icons.download_rounded, size: 16),
                                        label: _singleLineLabel(exportLabel),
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
                            ),
                          ],
                        ),
                        const SizedBox(height: 8),
                      ],
                      _sectionCard(
                        context,
                        icon: Icons.settings_rounded,
                        title: 'CÀI ĐẶT ỨNG DỤNG',
                        children: [
                          if (ctrl.capabilities.windowsStartup) ...[
                            _SettingsSwitchRow(
                              switchKey: const Key('settings_startup_switch'),
                              title: 'Khởi động cùng Windows',
                              value: _startupDraft,
                              onChanged: (v) {
                                setState(() {
                                  _startupDraft = v;
                                  _startupDirty = true;
                                });
                              },
                            ),
                            _SettingsSwitchRow(
                              switchKey: const Key('settings_start_minimized_switch'),
                              title: 'Khởi động thu nhỏ',
                              subtitle: 'Ẩn xuống khay khi tự khởi động cùng Windows.',
                              value: _draft.startMinimized,
                              onChanged: (v) {
                                setState(() => _draft = _draft.copyWith(startMinimized: v));
                              },
                            ),
                          ],
                          _SettingsSwitchRow(
                            switchKey: const Key('settings_animations_switch'),
                            title: 'Hiệu ứng chuyển động',
                            value: _draft.animationsEnabled,
                            onChanged: (v) {
                              setState(() => _draft = _draft.copyWith(animationsEnabled: v));
                              ctrl.setAnimationsEnabled(v);
                            },
                          ),
                          const SizedBox(height: 6),
                          _railPadding(
                            child: _ThemePaletteBox(
                              swatches: swatches,
                              selectedMode: _draft.uiTheme,
                              animationsEnabled: _draft.animationsEnabled,
                              onSelected: (mode) {
                                setState(() => _draft = _draft.copyWith(uiTheme: mode));
                                ctrl.setThemeMode(mode);
                              },
                            ),
                          ),
                          const SizedBox(height: 6),
                          _SettingsSwitchRow(
                            switchKey: const Key('settings_auto_update_switch'),
                            title: 'Tự động kiểm tra cập nhật',
                            value: _draft.autoCheckUpdate,
                            onChanged: (v) {
                              setState(() => _draft = _draft.copyWith(autoCheckUpdate: v));
                            },
                          ),
                          const SizedBox(height: 6),
                          _railPadding(
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.stretch,
                              children: [
                                _fullWidthButton(
                                  OutlinedButton.icon(
                                    key: const Key('settings_check_update_button'),
                                    style: _actionOutlinedStyle,
                                    onPressed: ctrl.updateChecking
                                        ? null
                                        : () => ctrl.checkForUpdates(manual: true),
                                    icon: const Icon(Icons.refresh_rounded, size: 16),
                                    label: _singleLineLabel(
                                      ctrl.updateChecking ? 'Đang kiểm tra...' : 'Kiểm tra bản mới',
                                    ),
                                  ),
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
                          ),
                        ],
                      ),
                      if (ctrl.capabilities.serviceRepair) ...[
                        const SizedBox(height: 8),
                        _CollapsibleSectionCard(
                          headerKey: const Key('settings_section_service_header'),
                          bodyKey: const Key('settings_section_service_body'),
                          icon: Icons.build_rounded,
                          title: 'DỊCH VỤ NỀN WIREGUARD',
                          summaryText: ctrl.serviceHealth.healthy
                              ? '● Đang hoạt động'
                              : '⚠ Chưa sẵn sàng — bấm để sửa',
                          summaryColor:
                              ctrl.serviceHealth.healthy ? extra.success : extra.warning,
                          expanded: _serviceExpanded,
                          animationsEnabled: _draft.animationsEnabled,
                          onToggle: () => setState(() => _serviceExpanded = !_serviceExpanded),
                          children: [
                            _railPadding(
                              child: Column(
                                crossAxisAlignment: CrossAxisAlignment.stretch,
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
                                  _pairedButtonRow(
                                    left: FilledButton.tonalIcon(
                                      style: _actionFilledStyle,
                                      onPressed: ctrl.repairPhase == ServiceRepairPhase.launching
                                          ? null
                                          : () => showServiceRepairDialog(context, ctrl),
                                      icon: const Icon(Icons.build_rounded, size: 16),
                                      label: _singleLineLabel('Sửa dịch vụ'),
                                    ),
                                    right: OutlinedButton.icon(
                                      style: _actionOutlinedStyle,
                                      onPressed: ctrl.refreshStatus,
                                      icon: const Icon(Icons.refresh_rounded, size: 16),
                                      label: _singleLineLabel('Kiểm tra'),
                                    ),
                                  ),
                                ],
                              ),
                            ),
                          ],
                        ),
                      ],
                      const SizedBox(height: 8),
                      _CollapsibleSectionCard(
                        headerKey: const Key('settings_section_wireguard_header'),
                        bodyKey: const Key('settings_section_wireguard_body'),
                        icon: Icons.shield_rounded,
                        title: 'CÀI ĐẶT WIREGUARD & MẠNG',
                        summaryText: wgSummary,
                        summaryColor: wgSummaryColor,
                        expanded: _wgExpanded,
                        animationsEnabled: _draft.animationsEnabled,
                        onToggle: () => setState(() => _wgExpanded = !_wgExpanded),
                        children: [
                          _railPadding(
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.stretch,
                              children: [
                                Text(
                                  keyText,
                                  style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                        color: keyColor,
                                        fontWeight: FontWeight.w700,
                                      ),
                                ),
                                if (_draft.address.trim().isNotEmpty &&
                                    _draft.address.trim() != '10.2.0.2/32') ...[
                                  const SizedBox(height: 2),
                                  Text(
                                    'Interface IP: ${_draft.address}',
                                    style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                          color: scheme.onSurfaceVariant,
                                        ),
                                  ),
                                ],
                                const SizedBox(height: 8),
                                _pairedButtonRow(
                                  left: FilledButton.tonalIcon(
                                    style: _actionFilledStyle,
                                    onPressed: ctrl.fetchingWgKey ? null : ctrl.fetchWgKey,
                                    icon: const Icon(Icons.key_rounded, size: 16),
                                    label: _singleLineLabel(
                                      ctrl.fetchingWgKey ? 'Đang cấp...' : 'Cấp Key mới',
                                    ),
                                  ),
                                  right: OutlinedButton.icon(
                                    style: _actionOutlinedStyle,
                                    onPressed: ctrl.importingWgConf ? null : ctrl.importWgConf,
                                    icon: const Icon(Icons.file_open_rounded, size: 16),
                                    label: _singleLineLabel(
                                      ctrl.importingWgConf ? 'Đang mở...' : 'Nhập .conf',
                                    ),
                                  ),
                                ),
                                const SizedBox(height: 8),
                                _fullWidthButton(
                                  OutlinedButton.icon(
                                    style: _actionOutlinedStyle,
                                    onPressed: (ctrl.selectedServer == null || ctrl.exportingConf)
                                        ? null
                                        : () => ctrl.exportWgConf(ctrl.selectedServer!),
                                    icon: const Icon(Icons.download_rounded, size: 16),
                                    label: _singleLineLabel(exportLabel),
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
                              ],
                            ),
                          ),
                          const SizedBox(height: 6),
                          _SettingsSwitchRow(
                            switchKey: const Key('settings_lan_access_switch'),
                            title: 'Cho phép truy cập mạng LAN nội bộ',
                            subtitle: 'Bỏ qua VPN cho dải IP nội bộ (vẫn giữ DNS VPN).',
                            value: _draft.allowLanAccess,
                            onChanged: (v) {
                              setState(() => _draft = _draft.copyWith(allowLanAccess: v));
                            },
                          ),
                          const SizedBox(height: 6),
                          _railPadding(
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.stretch,
                              children: [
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
                          style: _footerOutlinedStyle,
                          onPressed: () {
                            if (Navigator.canPop(context)) Navigator.pop(context);
                          },
                          child: _singleLineLabel('Đóng'),
                        ),
                      ),
                      const SizedBox(width: 8),
                    ],
                    Expanded(
                      flex: 3,
                      child: FilledButton.icon(
                        style: _footerFilledStyle,
                        onPressed: ctrl.settingsSaving ? null : _saveAll,
                        icon: const Icon(Icons.save_rounded, size: 16),
                        label: _singleLineLabel(
                          ctrl.settingsSaving ? 'Đang lưu...' : 'Lưu & Áp dụng',
                        ),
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

  Widget _railPadding({required Widget child}) => Padding(
        padding: const EdgeInsets.symmetric(horizontal: 8),
        child: child,
      );

  Widget _singleLineLabel(String text) => Text(
        text,
        maxLines: 1,
        softWrap: false,
        overflow: TextOverflow.ellipsis,
      );

  Widget _pairedButtonRow({required Widget left, required Widget right}) => Row(
        children: [
          Expanded(child: left),
          const SizedBox(width: 8),
          Expanded(child: right),
        ],
      );

  Widget _fullWidthButton(Widget child) => SizedBox(
        width: double.infinity,
        child: child,
      );

  Widget _sectionCard(
    BuildContext context, {
    required IconData icon,
    required String title,
    required List<Widget> children,
  }) {
    final scheme = Theme.of(context).colorScheme;
    return Card(
      color: scheme.surfaceContainer,
      clipBehavior: Clip.antiAlias,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(_kCardRadius),
      ),
      child: Padding(
        padding: const EdgeInsets.fromLTRB(6, 12, 6, 12),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            _railPadding(
              child: Row(
                children: [
                  Icon(icon, size: 15, color: scheme.primary),
                  const SizedBox(width: 6),
                  Expanded(
                    child: Text(
                      title,
                      maxLines: 1,
                      softWrap: false,
                      overflow: TextOverflow.ellipsis,
                      style: Theme.of(context).textTheme.labelMedium?.copyWith(
                            color: scheme.primary,
                            fontWeight: FontWeight.w700,
                          ),
                    ),
                  ),
                ],
              ),
            ),
            const SizedBox(height: 6),
            ...children,
          ],
        ),
      ),
    );
  }
}

class _SettingsSwitchRow extends StatelessWidget {
  const _SettingsSwitchRow({
    required this.switchKey,
    required this.title,
    this.subtitle,
    required this.value,
    required this.onChanged,
  });

  final Key switchKey;
  final String title;
  final String? subtitle;
  final bool value;
  final ValueChanged<bool> onChanged;

  @override
  Widget build(BuildContext context) {
    return SwitchListTile(
      key: switchKey,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(_kSwitchRadius),
      ),
      contentPadding: const EdgeInsets.symmetric(horizontal: 8),
      visualDensity: VisualDensity.compact,
      title: Text(title),
      subtitle: subtitle != null
          ? Text(
              subtitle!,
              style: const TextStyle(fontSize: 11),
            )
          : null,
      value: value,
      onChanged: onChanged,
    );
  }
}

@immutable
class _ColorSwatchDescriptor {
  const _ColorSwatchDescriptor({
    required this.mode,
    required this.swatchColor,
    required this.tooltipLabel,
    required this.needsDarkOutline,
    required this.widgetKey,
  });

  final FreetonThemeMode mode;
  final Color swatchColor;
  final String tooltipLabel;
  final bool needsDarkOutline;
  final Key widgetKey;
}

class _ThemePaletteBox extends StatelessWidget {
  const _ThemePaletteBox({
    required this.swatches,
    required this.selectedMode,
    required this.animationsEnabled,
    required this.onSelected,
  });

  final List<_ColorSwatchDescriptor> swatches;
  final FreetonThemeMode selectedMode;
  final bool animationsEnabled;
  final ValueChanged<FreetonThemeMode> onSelected;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Container(
      key: const Key('settings_theme_highlight_box'),
      padding: const EdgeInsets.fromLTRB(12, 10, 12, 10),
      decoration: BoxDecoration(
        color: scheme.surfaceContainerHigh,
        borderRadius: BorderRadius.circular(_kHighlightBoxRadius),
        border: Border.all(
          color: scheme.outlineVariant.withValues(alpha: 0.45),
          width: 1,
        ),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Icon(Icons.palette_outlined, size: 15, color: scheme.primary),
              const SizedBox(width: 6),
              Text(
                'Bảng màu',
                style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                      fontWeight: FontWeight.w600,
                    ),
              ),
            ],
          ),
          const SizedBox(height: 10),
          Row(
            children: [
              for (var i = 0; i < swatches.length; i++) ...[
                if (i > 0) const SizedBox(width: 10),
                _ColorSwatchCircle(
                  descriptor: swatches[i],
                  selected: swatches[i].mode == selectedMode,
                  animationsEnabled: animationsEnabled,
                  onTap: () => onSelected(swatches[i].mode),
                ),
              ],
            ],
          ),
        ],
      ),
    );
  }
}

class _ColorSwatchCircle extends StatelessWidget {
  const _ColorSwatchCircle({
    required this.descriptor,
    required this.selected,
    required this.animationsEnabled,
    required this.onTap,
  });

  final _ColorSwatchDescriptor descriptor;
  final bool selected;
  final bool animationsEnabled;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final isDark = ThemeData.estimateBrightnessForColor(descriptor.swatchColor) == Brightness.dark;
    final checkColor = isDark ? Colors.white : Colors.black87;
    final ringBorder = selected
        ? Border.all(color: scheme.primary, width: 2)
        : Border.all(color: Colors.transparent, width: 2);
    final circleBorder = descriptor.needsDarkOutline
        ? Border.all(color: scheme.outline.withValues(alpha: 0.85), width: 1.2)
        : Border.all(color: scheme.outlineVariant.withValues(alpha: 0.35), width: 1.0);

    final innerDot = Container(
      width: 28,
      height: 28,
      decoration: BoxDecoration(
        shape: BoxShape.circle,
        color: descriptor.swatchColor,
        border: circleBorder,
      ),
      child: selected ? Icon(Icons.check_rounded, size: 16, color: checkColor) : null,
    );

    final ring = animationsEnabled
        ? AnimatedContainer(
            duration: FreetonMotion.short,
            curve: FreetonMotion.decelerate,
            width: 36,
            height: 36,
            alignment: Alignment.center,
            decoration: BoxDecoration(
              shape: BoxShape.circle,
              border: ringBorder,
            ),
            child: innerDot,
          )
        : Container(
            width: 36,
            height: 36,
            alignment: Alignment.center,
            decoration: BoxDecoration(
              shape: BoxShape.circle,
              border: ringBorder,
            ),
            child: innerDot,
          );

    return Semantics(
      button: true,
      selected: selected,
      label: descriptor.tooltipLabel,
      excludeSemantics: true,
      child: Tooltip(
        message: descriptor.tooltipLabel,
        child: SizedBox(
          width: 40,
          height: 40,
          child: Material(
            type: MaterialType.transparency,
            child: InkWell(
              key: descriptor.widgetKey,
              customBorder: const CircleBorder(),
              onTap: onTap,
              child: Center(child: ring),
            ),
          ),
        ),
      ),
    );
  }
}

class _CollapsibleSectionCard extends StatelessWidget {
  const _CollapsibleSectionCard({
    required this.headerKey,
    required this.bodyKey,
    required this.icon,
    required this.title,
    required this.summaryText,
    required this.summaryColor,
    required this.expanded,
    required this.animationsEnabled,
    required this.onToggle,
    required this.children,
  });

  final Key headerKey;
  final Key bodyKey;
  final IconData icon;
  final String title;
  final String summaryText;
  final Color summaryColor;
  final bool expanded;
  final bool animationsEnabled;
  final VoidCallback onToggle;
  final List<Widget> children;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final headerRadius = expanded
        ? const BorderRadius.vertical(top: Radius.circular(_kCardRadius))
        : BorderRadius.circular(_kCardRadius);
    final chevronIcon = Icon(
      Icons.expand_more_rounded,
      size: 20,
      color: scheme.onSurfaceVariant,
    );
    final chevron = animationsEnabled
        ? AnimatedRotation(
            turns: expanded ? 0.5 : 0.0,
            duration: FreetonMotion.short,
            curve: FreetonMotion.emphasized,
            child: chevronIcon,
          )
        : Transform.rotate(
            angle: expanded ? math.pi : 0.0,
            child: chevronIcon,
          );

    return Card(
      color: scheme.surfaceContainer,
      clipBehavior: Clip.antiAlias,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(_kCardRadius),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Semantics(
            button: true,
            expanded: expanded,
            label: '$title, $summaryText',
            child: Material(
              type: MaterialType.transparency,
              child: InkWell(
                key: headerKey,
                borderRadius: headerRadius,
                onTap: onToggle,
                child: Padding(
                  padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 12),
                  child: Row(
                    children: [
                      Icon(icon, size: 15, color: scheme.primary),
                      const SizedBox(width: 8),
                      Expanded(
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Text(
                              title,
                              maxLines: 1,
                              softWrap: false,
                              overflow: TextOverflow.ellipsis,
                              style: Theme.of(context).textTheme.labelMedium?.copyWith(
                                    color: scheme.primary,
                                    fontWeight: FontWeight.w700,
                                  ),
                            ),
                            const SizedBox(height: 2),
                            Text(
                              summaryText,
                              maxLines: 1,
                              softWrap: false,
                              overflow: TextOverflow.ellipsis,
                              style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                    color: summaryColor,
                                    fontWeight: FontWeight.w600,
                                    fontSize: 11,
                                  ),
                            ),
                          ],
                        ),
                      ),
                      const SizedBox(width: 8),
                      chevron,
                    ],
                  ),
                ),
              ),
            ),
          ),
          MotionReveal(
            enabled: animationsEnabled,
            visible: expanded,
            child: KeyedSubtree(
              key: bodyKey,
              child: Padding(
                padding: const EdgeInsets.fromLTRB(6, 0, 6, 12),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    Padding(
                      padding: const EdgeInsets.symmetric(horizontal: 8),
                      child: Divider(
                        height: 1,
                        color: scheme.outlineVariant.withValues(alpha: 0.45),
                      ),
                    ),
                    const SizedBox(height: 10),
                    ...children,
                  ],
                ),
              ),
            ),
          ),
        ],
      ),
    );
  }
}
