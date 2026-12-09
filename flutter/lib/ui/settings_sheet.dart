import 'package:flutter/material.dart';
import 'package:freeton_flutter/state/app_controller.dart';
import 'package:freeton_flutter/theme/freeton_theme.dart';

class SettingsSheet extends StatelessWidget {
  const SettingsSheet({super.key, required this.controller});

  final AppController controller;

  static const _swatches = <(FreetonThemeMode, Color)>[
    (FreetonThemeMode.teal, Color(0xFF80D5C6)),
    (FreetonThemeMode.purple, Color(0xFFCFBCFF)),
    (FreetonThemeMode.oled, Colors.black),
    (FreetonThemeMode.system, Color(0xFF60A5FA)),
  ];

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return ListenableBuilder(
      listenable: controller,
      builder: (context, _) {
        return SafeArea(
          child: Padding(
            padding: const EdgeInsets.fromLTRB(16, 12, 16, 20),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  'Cài đặt giao diện',
                  style: Theme.of(context).textTheme.titleMedium?.copyWith(
                        fontWeight: FontWeight.w700,
                      ),
                ),
                const SizedBox(height: 4),
                Text(
                  'Chọn bảng màu Material 3 (xem trước trực tiếp).',
                  style: Theme.of(context).textTheme.bodySmall?.copyWith(
                        color: scheme.onSurfaceVariant,
                      ),
                ),
                const SizedBox(height: 12),
                Wrap(
                  spacing: 8,
                  runSpacing: 8,
                  children: _swatches.map((entry) {
                    final (mode, swatch) = entry;
                    final selected = controller.themeMode == mode;
                    return ChoiceChip(
                      selected: selected,
                      label: Text(mode.label),
                      avatar: CircleAvatar(
                        backgroundColor: swatch,
                        radius: 8,
                      ),
                      onSelected: (_) => controller.setThemeMode(mode),
                    );
                  }).toList(),
                ),
                const SizedBox(height: 12),
                Card(
                  color: scheme.surfaceContainerHigh,
                  shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(16)),
                  child: SwitchListTile(
                    title: const Text('Hiệu ứng chuyển động (Animations)'),
                    value: controller.animationsEnabled,
                    onChanged: controller.setAnimationsEnabled,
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
