import 'package:country_flags/country_flags.dart';
import 'package:flutter/material.dart';
import 'package:freeton_flutter/theme/freeton_theme.dart';

/// Displays an offline SVG country flag for an ISO country code, with an
/// optional Cloudflare WARP corner indicator and styled ISO fallback.
class CountryFlagBadge extends StatelessWidget {
  const CountryFlagBadge({
    super.key,
    required this.countryCode,
    this.isWarp = false,
    this.width = 40,
    this.height = 28,
    this.borderRadius = 8,
    this.badgeBorderColor,
  });

  final String? countryCode;
  final bool isWarp;
  final double width;
  final double height;
  final double borderRadius;
  final Color? badgeBorderColor;

  static String? normalizeCountryCode(String? raw) {
    if (raw == null) return null;
    final trimmed = raw.trim().toUpperCase();
    if (trimmed.isEmpty) return null;
    return trimmed == 'UK' ? 'GB' : trimmed;
  }

  static bool isSupportedFlagCode(String? normalized) {
    if (normalized == null || !RegExp(r'^[A-Z]{2}$').hasMatch(normalized)) {
      return false;
    }
    return FlagCode.fromCountryCode(normalized) != null;
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final extra = Theme.of(context).extension<FreetonExtraColors>()!;
    final normalized = normalizeCountryCode(countryCode);
    final hasFlag = isSupportedFlagCode(normalized);

    if (!hasFlag) {
      final fallbackLabel = normalized ?? (isWarp ? 'CF' : '--');
      return Container(
        width: width,
        height: height,
        decoration: BoxDecoration(
          color: isWarp
              ? extra.warpOrange.withValues(alpha: 0.16)
              : scheme.primaryContainer,
          borderRadius: BorderRadius.circular(borderRadius),
        ),
        alignment: Alignment.center,
        child: Text(
          fallbackLabel,
          style: Theme.of(context).textTheme.labelMedium?.copyWith(
                color: isWarp ? extra.warpOrange : scheme.onPrimaryContainer,
                fontWeight: FontWeight.w700,
              ),
        ),
      );
    }

    final borderColor = isWarp
        ? extra.warpOrange.withValues(alpha: 0.85)
        : scheme.outlineVariant.withValues(alpha: 0.45);
    final borderWidth = isWarp ? 1.5 : 1.0;

    return SizedBox(
      width: width,
      height: height,
      child: Stack(
        clipBehavior: Clip.none,
        children: [
          Container(
            width: width,
            height: height,
            foregroundDecoration: BoxDecoration(
              borderRadius: BorderRadius.circular(borderRadius),
              border: Border.all(color: borderColor, width: borderWidth),
            ),
            child: ClipRRect(
              borderRadius: BorderRadius.circular(borderRadius),
              child: CountryFlag.fromCountryCode(
                normalized!,
                theme: ImageTheme(
                  width: width,
                  height: height,
                  shape: const Rectangle(),
                ),
              ),
            ),
          ),
          if (isWarp)
            Positioned(
              right: -4,
              bottom: -4,
              child: Container(
                key: const Key('warp_corner_badge'),
                width: 16,
                height: 16,
                decoration: BoxDecoration(
                  color: extra.warpOrange,
                  shape: BoxShape.circle,
                  border: Border.all(
                    color: badgeBorderColor ?? scheme.surfaceContainer,
                    width: 1.5,
                  ),
                ),
                alignment: Alignment.center,
                child: const Icon(
                  Icons.cloud_rounded,
                  size: 10,
                  color: Colors.white,
                ),
              ),
            ),
        ],
      ),
    );
  }
}
