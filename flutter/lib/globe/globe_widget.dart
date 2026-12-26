import 'dart:math' as math;

import 'package:flutter/material.dart';
import 'package:flutter/scheduler.dart';
import 'package:freeton_flutter/bridge/models.dart';
import 'package:freeton_flutter/globe/globe_data.dart';
import 'package:freeton_flutter/globe/globe_math.dart';
import 'package:freeton_flutter/theme/freeton_theme.dart';

const Color kGlobeNodeGreyed = Color(0xFF64748B);

class GlobeMarkerVisual {
  const GlobeMarkerVisual({
    required this.color,
    required this.haloRadius,
    required this.coreRadius,
    required this.haloAlpha,
    required this.coreAlpha,
    required this.isGreyedInactive,
  });

  final Color color;
  final double haloRadius;
  final double coreRadius;
  final double haloAlpha;
  final double coreAlpha;
  final bool isGreyedInactive;
}

GlobeMarkerVisual resolveGlobeMarkerVisual({
  required GlobeCountryMarker marker,
  required ColorScheme scheme,
  required FreetonExtraColors extra,
  required Color accentTone,
  required bool isActiveOrConnecting,
  required bool isTarget,
  required bool isHovered,
}) {
  final isGreyedInactive = isActiveOrConnecting && !isTarget;
  final Color baseColor;
  if (marker.isWarp) {
    if (isGreyedInactive) {
      baseColor = isHovered
          ? Color.lerp(kGlobeNodeGreyed, extra.warpOrange, 0.55)!
          : kGlobeNodeGreyed;
    } else {
      baseColor = extra.warpOrange;
    }
  } else if (isTarget && isActiveOrConnecting) {
    baseColor = accentTone;
  } else if (isGreyedInactive) {
    baseColor = isHovered
        ? Color.lerp(kGlobeNodeGreyed, scheme.onSurface, 0.55)!
        : kGlobeNodeGreyed;
  } else {
    baseColor = extra.pingColor(marker.bestPingMs);
  }

  final (double haloR, double coreR, double haloBaseA, double coreBaseA) =
      (isGreyedInactive && !isHovered)
          ? (4.6, 2.4, 22.0, 145.0)
          : isHovered
              ? (9.5, 4.4, 72.0, 245.0)
              : isTarget
                  ? (8.0, 3.8, 72.0, 245.0)
                  : (6.0, 2.8, 42.0, 245.0);

  return GlobeMarkerVisual(
    color: baseColor,
    haloRadius: haloR,
    coreRadius: coreR,
    haloAlpha: haloBaseA / 255.0,
    coreAlpha: coreBaseA / 255.0,
    isGreyedInactive: isGreyedInactive,
  );
}

double resolveArcPacketT({
  required double flightProgress,
  required double animTimeSecs,
  required bool animationsEnabled,
}) {
  if (flightProgress < 1.0) {
    return flightProgress.clamp(0.0, 1.0);
  }
  if (!animationsEnabled) {
    return 1.0;
  }
  final raw = animTimeSecs * 0.65;
  return (raw - raw.floorToDouble()).clamp(0.0, 1.0);
}

(double, double)? resolveMarkerTargetCoords(
  ServerNode? srv,
  List<GlobeCountryMarker> markers,
) {
  if (srv == null) return null;
  if (srv.isWarp) {
    final warpMarker = markers.where((m) => m.isWarp).firstOrNull;
    if (warpMarker != null) return (warpMarker.lat, warpMarker.lon);
  } else {
    final cc = srv.country.trim().toUpperCase();
    final countryMarker =
        markers.where((m) => !m.isWarp && m.countryCode == cc).firstOrNull;
    if (countryMarker != null) return (countryMarker.lat, countryMarker.lon);
  }
  if (srv.latitude != null &&
      srv.longitude != null &&
      srv.latitude!.isFinite &&
      srv.longitude!.isFinite) {
    return (srv.latitude!, srv.longitude!);
  }
  return fallbackCountryCoords(srv.country);
}

class GlobeWidget extends StatefulWidget {
  const GlobeWidget({
    super.key,
    required this.servers,
    required this.userOrigin,
    required this.isConnecting,
    required this.tunnelRunning,
    required this.tunnelVerified,
    required this.animationsEnabled,
    this.selectedServer,
    this.connectedServer,
    required this.onSelectCountry,
  });

  final List<ServerNode> servers;
  final (double, double) userOrigin;
  final bool isConnecting;
  final bool tunnelRunning;
  final bool tunnelVerified;
  final bool animationsEnabled;
  final ServerNode? selectedServer;
  final ServerNode? connectedServer;
  final ValueChanged<ServerNode> onSelectCountry;

  @override
  State<GlobeWidget> createState() => _GlobeWidgetState();
}

class _GlobeWidgetState extends State<GlobeWidget> with SingleTickerProviderStateMixin {
  late double _yaw;
  late double _pitch;
  double _zoom = 1.0;
  double _velYaw = 0.0;
  double _velPitch = 0.0;
  double _idleSinceInteraction = 0.0;
  bool _isDragging = false;
  double _flightProgress = 1.0;
  double _landingPulse = 0.0;
  double _animTimeSecs = 0.0;
  double _arcAlpha = 0.0;
  (double, double)? _flightTarget;
  (double, double)? _activeArcTarget;
  String? _lastTargetKey;
  bool _lastActive = false;
  Ticker? _ticker;
  Duration _lastTick = Duration.zero;
  GlobeCountryMarker? _hovered;
  Offset? _hoverPos;
  late List<GlobeCountryMarker> _markers;
  bool _tickerModeEnabled = true;

  @override
  void initState() {
    super.initState();
    _markers = buildCountryMarkers(widget.servers);
    final initial = cameraAnglesForLatLon(defaultRestLatDeg, defaultRestLonDeg);
    _yaw = initial.$1;
    _pitch = initial.$2;
    _syncTargetFlight();
    _updateTicker();
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final enabled = TickerMode.valuesOf(context).enabled;
    if (enabled != _tickerModeEnabled) {
      _tickerModeEnabled = enabled;
      _lastTick = Duration.zero;
    }
  }

  @override
  void didUpdateWidget(covariant GlobeWidget oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (!identical(oldWidget.servers, widget.servers)) {
      _markers = buildCountryMarkers(widget.servers);
    }
    _syncTargetFlight();
    if (oldWidget.animationsEnabled != widget.animationsEnabled) {
      _updateTicker();
    }
  }

  void _updateTicker() {
    if (widget.animationsEnabled) {
      _ticker ??= createTicker(_onTick)..start();
    } else {
      _ticker?.stop();
      _ticker?.dispose();
      _ticker = null;
    }
  }

  void _syncTargetFlight() {
    final markers = _markers;
    final active = widget.tunnelRunning || widget.isConnecting;
    final targetSrv =
        active ? (widget.connectedServer ?? widget.selectedServer) : widget.selectedServer;
    final coords = resolveMarkerTargetCoords(targetSrv, markers);
    final key = targetSrv == null ? null : '${targetSrv.country}:${targetSrv.name}:$active';

    if (active && coords != null) {
      _activeArcTarget = coords;
    }

    if (coords != null && (key != _lastTargetKey || active != _lastActive)) {
      _lastTargetKey = key;
      _lastActive = active;
      _flightTarget = coords;
      if (widget.animationsEnabled) {
        _flightProgress = 0.0;
        _landingPulse = 0.0;
      } else {
        final (ty, tp) = cameraAnglesForLatLon(coords.$1, coords.$2);
        _yaw = ty;
        _pitch = tp;
        _zoom = active ? 1.14 : 1.0;
        _flightProgress = 1.0;
        _arcAlpha = active ? 1.0 : 0.0;
        if (!active) _activeArcTarget = null;
      }
    } else if (!active && !widget.animationsEnabled) {
      _lastActive = false;
      _arcAlpha = 0.0;
      _activeArcTarget = null;
      _zoom = 1.0;
    } else {
      _lastActive = active;
      if (!widget.animationsEnabled && active) {
        _arcAlpha = 1.0;
      }
    }
  }

  void _onTick(Duration elapsed) {
    if (_lastTick == Duration.zero) {
      _lastTick = elapsed;
      return;
    }
    final dt = ((elapsed - _lastTick).inMicroseconds / 1e6).clamp(0.001, 0.05);
    _lastTick = elapsed;
    _animTimeSecs += dt;

    var changed = false;
    final active = widget.tunnelRunning || widget.isConnecting;
    final prevAlpha = _arcAlpha;
    if (active) {
      _arcAlpha = math.min(1.0, _arcAlpha + dt / 0.22);
    } else {
      _arcAlpha = math.max(0.0, _arcAlpha - dt / 0.30);
      if (_arcAlpha <= 0.0) {
        _activeArcTarget = null;
      }
    }
    if ((_arcAlpha - prevAlpha).abs() > 1e-4) {
      changed = true;
    }

    if (active && widget.animationsEnabled) {
      changed = true;
    }

    if (!_isDragging) {
      if (_flightTarget != null && _flightProgress < 1.0) {
        _flightProgress = math.min(1.0, _flightProgress + dt / 0.85);
        final ease = 1.0 - math.pow(1.0 - _flightProgress, 3).toDouble();
        final (ty, tp) = cameraAnglesForLatLon(_flightTarget!.$1, _flightTarget!.$2);
        _yaw = normalizeAngle(_yaw + shortestAngleDelta(_yaw, ty) * math.min(1.0, dt * 6.0));
        _pitch = _pitch + (tp - _pitch) * math.min(1.0, dt * 6.0);
        final tz = active ? 1.14 : 1.0;
        _zoom = _zoom + (tz - _zoom) * ease * math.min(1.0, dt * 6.0);
        if (_flightProgress >= 1.0) {
          _landingPulse = 1.0;
        }
        changed = true;
      } else if (_velYaw.abs() > 0.002 || _velPitch.abs() > 0.002) {
        _yaw = normalizeAngle(_yaw + _velYaw * dt);
        _pitch = (_pitch + _velPitch * dt).clamp(-maxPitchRad, maxPitchRad);
        final decay = math.exp(-4.8 * dt);
        _velYaw *= decay;
        _velPitch *= decay;
        changed = true;
      } else {
        _idleSinceInteraction += dt;
        if (!active && _idleSinceInteraction > 2.4) {
          _yaw = normalizeAngle(_yaw + 0.10472 * dt); // ~6 deg/s
          changed = true;
        }
      }
      if (_landingPulse > 0.0) {
        _landingPulse = math.max(0.0, _landingPulse - dt / 0.8);
        changed = true;
      }
    }

    if (changed && mounted) {
      setState(() {});
    }
  }

  @override
  void dispose() {
    _ticker?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final markers = _markers;
    final active = widget.tunnelRunning || widget.isConnecting;
    final targetCoords = active
        ? (resolveMarkerTargetCoords(widget.connectedServer ?? widget.selectedServer, markers) ??
            _activeArcTarget)
        : _activeArcTarget;

    return LayoutBuilder(
      builder: (context, constraints) {
        final size = constraints.biggest;
        return MouseRegion(
          cursor: _hovered != null ? SystemMouseCursors.click : SystemMouseCursors.grab,
          onHover: (ev) {
            final hit = hitTestMarker(
              markers,
              ev.localPosition,
              size: size,
              yawRad: _yaw,
              pitchRad: _pitch,
              zoom: _zoom,
            );
            if (hit?.countryCode != _hovered?.countryCode || hit != null) {
              setState(() {
                _hovered = hit;
                _hoverPos = ev.localPosition;
              });
            }
          },
          onExit: (_) {
            if (_hovered != null) {
              setState(() {
                _hovered = null;
                _hoverPos = null;
              });
            }
          },
          child: GestureDetector(
            onPanStart: (_) {
              _isDragging = true;
              _idleSinceInteraction = 0.0;
            },
            onPanUpdate: (details) {
              setState(() {
                final drag = applyGlobeDrag(
                  yaw: _yaw,
                  pitch: _pitch,
                  delta: details.delta,
                );
                _yaw = drag.yaw;
                _pitch = drag.pitch;
                _velYaw = drag.velYaw;
                _velPitch = drag.velPitch;
              });
            },
            onPanEnd: (_) {
              _isDragging = false;
              _idleSinceInteraction = 0.0;
            },
            onTapUp: (details) {
              final hit = hitTestMarker(
                markers,
                details.localPosition,
                size: size,
                yawRad: _yaw,
                pitchRad: _pitch,
                zoom: _zoom,
              );
              if (hit != null) {
                widget.onSelectCountry(hit.bestServer);
              }
            },
            child: Stack(
              fit: StackFit.expand,
              children: [
                RepaintBoundary(
                  child: CustomPaint(
                    painter: GlobePainter(
                      scheme: Theme.of(context).colorScheme,
                      extra: Theme.of(context).extension<FreetonExtraColors>()!,
                      yawRad: _yaw,
                      pitchRad: _pitch,
                      zoom: _zoom,
                      markers: markers,
                      userOrigin: widget.userOrigin,
                      selectedCountry: widget.selectedServer?.country,
                      selectedIsWarp: widget.selectedServer?.isWarp ?? false,
                      connectedCountry: widget.connectedServer?.country,
                      connectedIsWarp: widget.connectedServer?.isWarp ?? false,
                      tunnelVerified: widget.tunnelVerified,
                      tunnelRunning: widget.tunnelRunning,
                      isConnecting: widget.isConnecting,
                      arcTarget: targetCoords,
                      arcProgress: _flightProgress,
                      arcAlpha: _arcAlpha,
                      landingPulse: _landingPulse,
                      animTimeSecs: _animTimeSecs,
                      animationsEnabled: widget.animationsEnabled,
                      hoveredCountryCode: _hovered?.countryCode,
                    ),
                  ),
                ),
                if (_hovered != null && _hoverPos != null)
                  Positioned(
                    left: (_hoverPos!.dx - 70).clamp(8.0, math.max(8.0, size.width - 156)),
                    top: (_hoverPos!.dy - 44).clamp(6.0, math.max(6.0, size.height - 46)),
                    child: IgnorePointer(
                      child: Material(
                        color: Theme.of(context).colorScheme.surfaceContainerHighest.withValues(alpha: 0.94),
                        elevation: 2,
                        borderRadius: BorderRadius.circular(10),
                        child: Padding(
                          padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 5),
                          child: Text(
                            _hovered!.isWarp
                                ? '${_hovered!.displayName} • ${_hovered!.bestPingMs?.round() ?? "--"}ms'
                                : '${_hovered!.displayName} • ${_hovered!.bestPingMs?.round() ?? "--"}ms',
                            style: Theme.of(context).textTheme.labelSmall?.copyWith(
                                  color: Theme.of(context).colorScheme.onSurface,
                                  fontWeight: FontWeight.w600,
                                ),
                          ),
                        ),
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

bool _sameMarkers(List<GlobeCountryMarker> a, List<GlobeCountryMarker> b) {
  if (identical(a, b)) return true;
  if (a.length != b.length) return false;
  for (var i = 0; i < a.length; i++) {
    final ma = a[i];
    final mb = b[i];
    if (ma.countryCode != mb.countryCode ||
        ma.lat != mb.lat ||
        ma.lon != mb.lon ||
        ma.bestPingMs != mb.bestPingMs ||
        ma.isWarp != mb.isWarp) {
      return false;
    }
  }
  return true;
}

@visibleForTesting
class GlobePainter extends CustomPainter {
  GlobePainter({
    required this.scheme,
    required this.extra,
    required this.yawRad,
    required this.pitchRad,
    required this.zoom,
    required this.markers,
    required this.userOrigin,
    required this.selectedCountry,
    required this.selectedIsWarp,
    required this.connectedCountry,
    required this.connectedIsWarp,
    required this.tunnelVerified,
    required this.tunnelRunning,
    required this.isConnecting,
    required this.arcTarget,
    required this.arcProgress,
    required this.arcAlpha,
    required this.landingPulse,
    required this.animTimeSecs,
    required this.animationsEnabled,
    required this.hoveredCountryCode,
  });

  final ColorScheme scheme;
  final FreetonExtraColors extra;
  final double yawRad;
  final double pitchRad;
  final double zoom;
  final List<GlobeCountryMarker> markers;
  final (double, double) userOrigin;
  final String? selectedCountry;
  final bool selectedIsWarp;
  final String? connectedCountry;
  final bool connectedIsWarp;
  final bool tunnelVerified;
  final bool tunnelRunning;
  final bool isConnecting;
  final (double, double)? arcTarget;
  final double arcProgress;
  final double arcAlpha;
  final double landingPulse;
  final double animTimeSecs;
  final bool animationsEnabled;
  final String? hoveredCountryCode;

  ProjectedPoint3 _sampleArcPoint(List<ProjectedPoint3> pts, double t) {
    final exact = t.clamp(0.0, 1.0) * (pts.length - 1);
    final i0 = exact.floor();
    final i1 = math.min(i0 + 1, pts.length - 1);
    final frac = exact - i0;
    final a = pts[i0];
    final b = pts[i1];
    return ProjectedPoint3(
      a.x + (b.x - a.x) * frac,
      a.y + (b.y - a.y) * frac,
      a.z + (b.z - a.z) * frac,
    );
  }

  @override
  void paint(Canvas canvas, Size size) {
    final (center, radius) = globeGeometry(size, zoom);
    final isActiveOrConnecting = tunnelRunning || isConnecting;
    final accentTone = (isConnecting || (tunnelRunning && !tunnelVerified))
        ? extra.warning
        : tunnelVerified
            ? extra.success
            : scheme.primary;

    // 1. Atmosphere glow + ocean sphere
    canvas.drawCircle(
      center,
      radius + 3.0,
      Paint()
        ..color = accentTone.withValues(alpha: tunnelVerified ? 0.22 : 0.14)
        ..maskFilter = const MaskFilter.blur(BlurStyle.normal, 8),
    );
    canvas.drawCircle(center, radius, Paint()..color = extra.globeOcean);
    canvas.drawCircle(
      center,
      radius,
      Paint()
        ..color = Color.lerp(
          extra.globeRim,
          accentTone,
          tunnelVerified ? 0.55 : 0.25,
        )!
            .withValues(alpha: 0.7)
        ..style = PaintingStyle.stroke
        ..strokeWidth = 1.2,
    );

    // 2. Land dot matrix
    final landColor = tunnelVerified ? extra.globeLandConnected : extra.globeLandIdle;
    final dotPaint = Paint()..style = PaintingStyle.fill;
    for (final (dx, dy, dz) in landDots()) {
      final p = rotatePoint(ProjectedPoint3(dx, dy, dz), yawRad, pitchRad);
      if (p.z <= 0.02) continue;
      final fade = (0.35 + 0.65 * p.z).clamp(0.0, 1.0);
      dotPaint.color = landColor.withValues(alpha: fade);
      canvas.drawCircle(
        Offset(center.dx + p.x * radius, center.dy - p.y * radius),
        1.25 * zoom,
        dotPaint,
      );
    }

    // 3. Elevated great-circle flight arc + traveling packet pulse
    if (arcTarget != null && arcAlpha > 0.01) {
      final pts = slerpArcPoints(userOrigin, arcTarget!, segments: 36, maxLift: 0.28);
      final visibleCount = ((arcProgress.clamp(0.0, 1.0) * (pts.length - 1)).ceil() + 1)
          .clamp(2, pts.length);
      final path = Path();
      var started = false;
      for (var i = 0; i < visibleCount; i++) {
        final rp = rotatePoint(pts[i], yawRad, pitchRad);
        if (rp.z <= -0.14) {
          started = false;
          continue;
        }
        final pt = Offset(center.dx + rp.x * radius, center.dy - rp.y * radius);
        if (!started) {
          path.moveTo(pt.dx, pt.dy);
          started = true;
        } else {
          path.lineTo(pt.dx, pt.dy);
        }
      }
      canvas.drawPath(
        path,
        Paint()
          ..color = accentTone.withValues(alpha: arcAlpha * (72.0 / 255.0))
          ..style = PaintingStyle.stroke
          ..strokeWidth = 4.5
          ..strokeCap = StrokeCap.round,
      );
      canvas.drawPath(
        path,
        Paint()
          ..color = accentTone.withValues(alpha: arcAlpha * (235.0 / 255.0))
          ..style = PaintingStyle.stroke
          ..strokeWidth = 1.8
          ..strokeCap = StrokeCap.round,
      );

      final packetT = resolveArcPacketT(
        flightProgress: arcProgress,
        animTimeSecs: animTimeSecs,
        animationsEnabled: animationsEnabled,
      );
      if (arcProgress >= 1.0 && animationsEnabled && packetT > 0.05) {
        final tailRot = rotatePoint(_sampleArcPoint(pts, packetT - 0.04), yawRad, pitchRad);
        if (tailRot.z > -0.10) {
          final tailPos = Offset(center.dx + tailRot.x * radius, center.dy - tailRot.y * radius);
          canvas.drawCircle(
            tailPos,
            4.2,
            Paint()..color = accentTone.withValues(alpha: arcAlpha * (65.0 / 255.0)),
          );
        }
      }
      final tipRot = rotatePoint(_sampleArcPoint(pts, packetT), yawRad, pitchRad);
      if (tipRot.z > -0.10) {
        final tipPos = Offset(center.dx + tipRot.x * radius, center.dy - tipRot.y * radius);
        canvas.drawCircle(
          tipPos,
          6.5,
          Paint()..color = accentTone.withValues(alpha: arcAlpha * (90.0 / 255.0)),
        );
        canvas.drawCircle(
          tipPos,
          2.8,
          Paint()..color = Colors.white.withValues(alpha: arcAlpha * (240.0 / 255.0)),
        );
      }
    }

    // 4. User origin marker
    final originProj = projectOrthographic(
      userOrigin.$1,
      userOrigin.$2,
      yawRad: yawRad,
      pitchRad: pitchRad,
    );
    if (originProj.z > -0.06) {
      final depthFade = originProj.z > 0.08 ? 1.0 : 0.5;
      final op = Offset(center.dx + originProj.x * radius, center.dy - originProj.y * radius);
      canvas.drawCircle(
        op,
        8.0,
        Paint()..color = extra.originBlue.withValues(alpha: (52.0 / 255.0) * depthFade),
      );
      canvas.drawCircle(
        op,
        3.5,
        Paint()..color = extra.originBlue.withValues(alpha: (245.0 / 255.0) * depthFade),
      );
      canvas.drawCircle(
        op,
        1.5,
        Paint()..color = Colors.white.withValues(alpha: (235.0 / 255.0) * depthFade),
      );
      canvas.drawCircle(
        op,
        5.8,
        Paint()
          ..color = extra.originBlue.withValues(alpha: (210.0 / 255.0) * depthFade)
          ..style = PaintingStyle.stroke
          ..strokeWidth = 1.2,
      );
    }

    // 5. Country & WARP markers (depth-sorted back-to-front; inactive nodes greyed out)
    final String? targetCode;
    if (isActiveOrConnecting) {
      if (connectedIsWarp || (connectedCountry == null && selectedIsWarp)) {
        targetCode = 'WARP';
      } else {
        targetCode = (connectedCountry ?? selectedCountry)?.trim().toUpperCase();
      }
    } else {
      targetCode = selectedIsWarp ? 'WARP' : selectedCountry?.trim().toUpperCase();
    }

    final projected = <(GlobeCountryMarker marker, Offset pos, double z)>[];
    for (final marker in markers) {
      final rot = projectOrthographic(
        marker.lat,
        marker.lon,
        yawRad: yawRad,
        pitchRad: pitchRad,
      );
      if (rot.z <= -0.06) continue;
      final pos = Offset(center.dx + rot.x * radius, center.dy - rot.y * radius);
      projected.add((marker, pos, rot.z));
    }
    projected.sort((a, b) => a.$3.compareTo(b.$3));

    for (final (marker, pos, z) in projected) {
      final isHovered = hoveredCountryCode == marker.countryCode;
      final isTarget = targetCode != null && marker.countryCode == targetCode;
      final depthFade = z > 0.08 ? 1.0 : 0.45;
      final visual = resolveGlobeMarkerVisual(
        marker: marker,
        scheme: scheme,
        extra: extra,
        accentTone: accentTone,
        isActiveOrConnecting: isActiveOrConnecting,
        isTarget: isTarget,
        isHovered: isHovered,
      );

      canvas.drawCircle(
        pos,
        visual.haloRadius,
        Paint()..color = visual.color.withValues(alpha: visual.haloAlpha * depthFade),
      );
      canvas.drawCircle(
        pos,
        visual.coreRadius,
        Paint()..color = visual.color.withValues(alpha: visual.coreAlpha * depthFade),
      );

      if (isHovered) {
        canvas.drawCircle(
          pos,
          7.5,
          Paint()
            ..color = scheme.onSurface
            ..style = PaintingStyle.stroke
            ..strokeWidth = 1.3,
        );
      } else if (isTarget) {
        canvas.drawCircle(
          pos,
          6.4,
          Paint()
            ..color = accentTone
            ..style = PaintingStyle.stroke
            ..strokeWidth = 1.2,
        );
      }

      if (isTarget && isActiveOrConnecting && animationsEnabled) {
        if (landingPulse > 0.0) {
          final expand = 1.0 - landingPulse;
          final r = 6.0 + expand * 18.0;
          canvas.drawCircle(
            pos,
            r,
            Paint()
              ..color = accentTone.withValues(alpha: (landingPulse * 190.0 / 255.0).clamp(0.0, 1.0))
              ..style = PaintingStyle.stroke
              ..strokeWidth = 1.8,
          );
        } else {
          final rawPhase = animTimeSecs * 1.35;
          final phase = rawPhase - rawPhase.floorToDouble();
          final r = 6.0 + phase * 11.0;
          canvas.drawCircle(
            pos,
            r,
            Paint()
              ..color = accentTone.withValues(alpha: ((1.0 - phase) * 125.0 / 255.0).clamp(0.0, 1.0))
              ..style = PaintingStyle.stroke
              ..strokeWidth = 1.4,
          );
        }
      }
    }
  }

  @override
  bool shouldRepaint(covariant GlobePainter oldDelegate) {
    return oldDelegate.scheme != scheme ||
        oldDelegate.extra != extra ||
        oldDelegate.yawRad != yawRad ||
        oldDelegate.pitchRad != pitchRad ||
        oldDelegate.zoom != zoom ||
        !_sameMarkers(oldDelegate.markers, markers) ||
        oldDelegate.userOrigin != userOrigin ||
        oldDelegate.selectedCountry != selectedCountry ||
        oldDelegate.selectedIsWarp != selectedIsWarp ||
        oldDelegate.connectedCountry != connectedCountry ||
        oldDelegate.connectedIsWarp != connectedIsWarp ||
        oldDelegate.tunnelVerified != tunnelVerified ||
        oldDelegate.tunnelRunning != tunnelRunning ||
        oldDelegate.isConnecting != isConnecting ||
        oldDelegate.arcTarget != arcTarget ||
        oldDelegate.arcProgress != arcProgress ||
        oldDelegate.arcAlpha != arcAlpha ||
        oldDelegate.landingPulse != landingPulse ||
        oldDelegate.animTimeSecs != animTimeSecs ||
        oldDelegate.animationsEnabled != animationsEnabled ||
        oldDelegate.hoveredCountryCode != hoveredCountryCode;
  }
}
