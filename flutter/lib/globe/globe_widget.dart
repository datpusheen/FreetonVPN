import 'dart:math' as math;

import 'package:flutter/material.dart';
import 'package:flutter/scheduler.dart';
import 'package:freeton_flutter/bridge/models.dart';
import 'package:freeton_flutter/globe/globe_data.dart';
import 'package:freeton_flutter/globe/globe_math.dart';
import 'package:freeton_flutter/theme/freeton_theme.dart';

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
  (double, double)? _flightTarget;
  String? _lastTargetKey;
  Ticker? _ticker;
  Duration _lastTick = Duration.zero;
  GlobeCountryMarker? _hovered;
  Offset? _hoverPos;

  @override
  void initState() {
    super.initState();
    final initial = cameraAnglesForLatLon(defaultRestLatDeg, defaultRestLonDeg);
    _yaw = initial.$1;
    _pitch = initial.$2;
    _syncTargetFlight();
    _updateTicker();
  }

  @override
  void didUpdateWidget(covariant GlobeWidget oldWidget) {
    super.didUpdateWidget(oldWidget);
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

  (double, double)? _resolveTargetCoords(ServerNode? srv) {
    if (srv == null) return null;
    if (srv.latitude != null && srv.longitude != null) {
      return (srv.latitude!, srv.longitude!);
    }
    return fallbackCountryCoords(srv.country);
  }

  void _syncTargetFlight() {
    final active = widget.tunnelRunning || widget.isConnecting;
    final targetSrv = active ? (widget.connectedServer ?? widget.selectedServer) : widget.selectedServer;
    final coords = _resolveTargetCoords(targetSrv);
    final key = targetSrv == null ? null : '${targetSrv.country}:${targetSrv.name}:$active';
    if (coords != null && key != _lastTargetKey) {
      _lastTargetKey = key;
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

    var changed = false;

    if (!_isDragging) {
      if (_flightTarget != null && _flightProgress < 1.0) {
        _flightProgress = math.min(1.0, _flightProgress + dt / 0.85);
        final ease = 1.0 - math.pow(1.0 - _flightProgress, 3).toDouble();
        final (ty, tp) = cameraAnglesForLatLon(_flightTarget!.$1, _flightTarget!.$2);
        _yaw = normalizeAngle(_yaw + shortestAngleDelta(_yaw, ty) * math.min(1.0, dt * 6.0));
        _pitch = _pitch + (tp - _pitch) * math.min(1.0, dt * 6.0);
        final tz = (widget.tunnelRunning || widget.isConnecting) ? 1.14 : 1.0;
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
        if (!widget.tunnelRunning && !widget.isConnecting && _idleSinceInteraction > 2.4) {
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
    final markers = buildCountryMarkers(widget.servers);
    final active = widget.tunnelRunning || widget.isConnecting;
    final targetCoords = active ? _resolveTargetCoords(widget.connectedServer ?? widget.selectedServer) : null;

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
                CustomPaint(
                  painter: _GlobePainter(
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
                    landingPulse: _landingPulse,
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

class _GlobePainter extends CustomPainter {
  _GlobePainter({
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
    required this.landingPulse,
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
  final double landingPulse;

  @override
  void paint(Canvas canvas, Size size) {
    final (center, radius) = globeGeometry(size, zoom);

    // 1. Atmosphere glow + ocean sphere
    canvas.drawCircle(
      center,
      radius + 3.0,
      Paint()
        ..color = extra.globeHorizon.withValues(alpha: 0.45)
        ..maskFilter = const MaskFilter.blur(BlurStyle.normal, 8),
    );
    canvas.drawCircle(center, radius, Paint()..color = extra.globeOcean);
    canvas.drawCircle(
      center,
      radius,
      Paint()
        ..color = extra.globeRim.withValues(alpha: 0.7)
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

    // 3. Flight / connection arc
    if (arcTarget != null && (tunnelRunning || isConnecting)) {
      final pts = slerpArcPoints(userOrigin, arcTarget!);
      final maxIdx = ((pts.length - 1) * arcProgress.clamp(0.0, 1.0)).round();
      final path = Path();
      var started = false;
      for (var i = 0; i <= maxIdx; i++) {
        final rp = rotatePoint(pts[i], yawRad, pitchRad);
        if (rp.z <= -0.05) {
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
          ..color = (tunnelVerified ? scheme.primary : extra.warning).withValues(alpha: 0.9)
          ..style = PaintingStyle.stroke
          ..strokeWidth = 2.0
          ..strokeCap = StrokeCap.round,
      );
    }

    // 4. User origin marker
    final originProj = projectOrthographic(
      userOrigin.$1,
      userOrigin.$2,
      yawRad: yawRad,
      pitchRad: pitchRad,
    );
    if (originProj.z > 0.04) {
      final op = Offset(center.dx + originProj.x * radius, center.dy - originProj.y * radius);
      canvas.drawCircle(op, 6.5, Paint()..color = extra.originBlue.withValues(alpha: 0.28));
      canvas.drawCircle(op, 3.6, Paint()..color = extra.originBlue);
    }

    // 5. Country & WARP markers
    for (final marker in markers) {
      final pos = projectMarkerToScreen(
        marker,
        size: size,
        yawRad: yawRad,
        pitchRad: pitchRad,
        zoom: zoom,
      );
      if (pos == null) continue;
      final isSelected = marker.isWarp
          ? (selectedIsWarp || connectedIsWarp)
          : (marker.countryCode == selectedCountry && !selectedIsWarp) ||
              (marker.countryCode == connectedCountry && !connectedIsWarp);
      final color = marker.isWarp ? extra.warpOrange : extra.pingColor(marker.bestPingMs);

      if (isSelected) {
        final pulseRadius = 7.0 + landingPulse * 10.0;
        canvas.drawCircle(
          pos,
          pulseRadius,
          Paint()
            ..color = color.withValues(alpha: 0.30 * (1.0 - landingPulse * 0.5))
            ..style = PaintingStyle.stroke
            ..strokeWidth = 1.6,
        );
      }
      canvas.drawCircle(pos, isSelected ? 5.2 : 4.0, Paint()..color = color);
      canvas.drawCircle(
        pos,
        isSelected ? 5.2 : 4.0,
        Paint()
          ..color = scheme.surface
          ..style = PaintingStyle.stroke
          ..strokeWidth = 1.2,
      );
    }
  }

  @override
  bool shouldRepaint(covariant _GlobePainter oldDelegate) => true;
}
