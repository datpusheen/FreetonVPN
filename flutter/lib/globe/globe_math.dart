import 'dart:math' as math;
import 'dart:ui';

import 'package:freeton_flutter/bridge/models.dart';
import 'package:freeton_flutter/globe/globe_data.dart';
import 'package:freeton_flutter/state/app_controller.dart';

const double maxPitchRad = 1.134464; // 65 deg
const double defaultRestLatDeg = 16.0;
const double defaultRestLonDeg = 102.0;

class GlobeCountryMarker {
  const GlobeCountryMarker({
    required this.countryCode,
    required this.displayName,
    required this.lat,
    required this.lon,
    required this.serverCount,
    required this.bestServer,
    this.bestPingMs,
    this.isWarp = false,
  });

  final String countryCode;
  final String displayName;
  final double lat;
  final double lon;
  final int serverCount;
  final ServerNode bestServer;
  final double? bestPingMs;
  final bool isWarp;
}

class ProjectedPoint3 {
  const ProjectedPoint3(this.x, this.y, this.z);
  final double x;
  final double y;
  final double z;
}

double normalizeAngle(double angle) {
  while (angle > math.pi) {
    angle -= 2.0 * math.pi;
  }
  while (angle < -math.pi) {
    angle += 2.0 * math.pi;
  }
  return angle;
}

double shortestAngleDelta(double from, double to) => normalizeAngle(to - from);

/// Applies pointer drag delta to globe camera angles and angular velocities.
({double yaw, double pitch, double velYaw, double velPitch}) applyGlobeDrag({
  required double yaw,
  required double pitch,
  required Offset delta,
}) {
  return (
    yaw: normalizeAngle(yaw + delta.dx * 0.0085),
    pitch: (pitch + delta.dy * 0.0085).clamp(-maxPitchRad, maxPitchRad),
    velYaw: delta.dx * 0.25,
    velPitch: delta.dy * 0.25,
  );
}

(double, double) cameraAnglesForLatLon(double latDeg, double lonDeg) {
  final yaw = normalizeAngle(-lonDeg * math.pi / 180.0);
  final pitch = (latDeg * math.pi / 180.0).clamp(-maxPitchRad, maxPitchRad);
  return (yaw, pitch);
}

ProjectedPoint3 latLonToUnit(double latDeg, double lonDeg) {
  final lat = latDeg * math.pi / 180.0;
  final lon = lonDeg * math.pi / 180.0;
  final cosLat = math.cos(lat);
  return ProjectedPoint3(
    cosLat * math.sin(lon),
    math.sin(lat),
    cosLat * math.cos(lon),
  );
}

ProjectedPoint3 rotatePoint(ProjectedPoint3 p, double yawRad, double pitchRad) {
  final sy = math.sin(yawRad);
  final cy = math.cos(yawRad);
  final sp = math.sin(pitchRad);
  final cp = math.cos(pitchRad);

  final x1 = p.x * cy + p.z * sy;
  final z1 = -p.x * sy + p.z * cy;
  final y2 = p.y * cp - z1 * sp;
  final z2 = p.y * sp + z1 * cp;
  return ProjectedPoint3(x1, y2, z2);
}

ProjectedPoint3 projectOrthographic(
  double latDeg,
  double lonDeg, {
  required double yawRad,
  required double pitchRad,
}) {
  return rotatePoint(latLonToUnit(latDeg, lonDeg), yawRad, pitchRad);
}

(Offset center, double radius) globeGeometry(Size size, double zoom) {
  final minDim = math.min(size.width, size.height);
  final baseRadius = math.max(24.0, minDim * 0.44);
  return (Offset(size.width * 0.5, size.height * 0.5), baseRadius * zoom);
}

Offset? projectMarkerToScreen(
  GlobeCountryMarker marker, {
  required Size size,
  required double yawRad,
  required double pitchRad,
  required double zoom,
}) {
  final p = projectOrthographic(
    marker.lat,
    marker.lon,
    yawRad: yawRad,
    pitchRad: pitchRad,
  );
  if (p.z <= 0.04) return null;
  final (center, radius) = globeGeometry(size, zoom);
  return Offset(center.dx + p.x * radius, center.dy - p.y * radius);
}

GlobeCountryMarker? hitTestMarker(
  List<GlobeCountryMarker> markers,
  Offset tapPos, {
  required Size size,
  required double yawRad,
  required double pitchRad,
  required double zoom,
  double hitRadius = 15.0,
}) {
  GlobeCountryMarker? closest;
  var bestDist = hitRadius * hitRadius;
  for (final marker in markers) {
    final pos = projectMarkerToScreen(
      marker,
      size: size,
      yawRad: yawRad,
      pitchRad: pitchRad,
      zoom: zoom,
    );
    if (pos == null) continue;
    final dx = pos.dx - tapPos.dx;
    final dy = pos.dy - tapPos.dy;
    final distSq = dx * dx + dy * dy;
    if (distSq <= bestDist) {
      bestDist = distSq;
      closest = marker;
    }
  }
  return closest;
}

(double, double)? _validCoords(ServerNode srv) {
  final lat = srv.latitude;
  final lon = srv.longitude;
  if (lat != null &&
      lon != null &&
      lat.isFinite &&
      lon.isFinite &&
      lat >= -90.0 &&
      lat <= 90.0 &&
      lon >= -180.0 &&
      lon <= 180.0) {
    return (lat, lon);
  }
  return null;
}

List<GlobeCountryMarker> buildCountryMarkers(List<ServerNode> servers) {
  final grouped = <String, List<ServerNode>>{};
  final warpNodes = <ServerNode>[];

  for (final srv in servers) {
    if (srv.isWarp) {
      warpNodes.add(srv);
      continue;
    }
    final code = srv.country.trim().toUpperCase();
    if (code.isNotEmpty) {
      grouped.putIfAbsent(code, () => []).add(srv);
    }
  }

  final markers = <GlobeCountryMarker>[];
  for (final entry in grouped.entries) {
    final code = entry.key;
    final list = entry.value;
    var latSum = 0.0;
    var lonSum = 0.0;
    var coordCount = 0;
    for (final s in list) {
      final coords = _validCoords(s);
      if (coords != null) {
        latSum += coords.$1;
        lonSum += coords.$2;
        coordCount++;
      }
    }
    final coords = coordCount > 0
        ? (latSum / coordCount, lonSum / coordCount)
        : fallbackCountryCoords(code);
    if (coords == null) continue;

    final best = AppController.bestServer(list) ?? list.first;
    final validPings = list
        .map((s) => s.pingMs)
        .whereType<double>()
        .where((p) => p.isFinite && p >= 0)
        .toList()
      ..sort();
    markers.add(
      GlobeCountryMarker(
        countryCode: code,
        displayName: countryDisplayName(code),
        lat: coords.$1,
        lon: coords.$2,
        serverCount: list.length,
        bestServer: best,
        bestPingMs: validPings.isNotEmpty ? validPings.first : best.pingMs,
      ),
    );
  }

  for (final srv in warpNodes) {
    final code = srv.country.trim().toUpperCase();
    final base = _validCoords(srv) ?? fallbackCountryCoords(code) ?? (37.77, -122.41);
    final lat = base.$1;
    var lon = base.$2;
    final overlaps = markers.any(
      (m) => (m.lat - lat).abs() < 2.2 && (m.lon - lon).abs() < 2.2,
    );
    if (overlaps) {
      lon = (lon + 2.2 <= 180.0) ? lon + 2.2 : lon - 2.2;
    }
    markers.add(
      GlobeCountryMarker(
        countryCode: 'WARP',
        displayName: srv.name,
        lat: lat,
        lon: lon,
        serverCount: 1,
        bestServer: srv,
        bestPingMs: srv.pingMs,
        isWarp: true,
      ),
    );
  }
  return markers;
}

ProjectedPoint3 _normalizeVec(ProjectedPoint3 v) {
  final lenSq = v.x * v.x + v.y * v.y + v.z * v.z;
  if (!lenSq.isFinite || lenSq <= 1e-12) return const ProjectedPoint3(0, 0, 1);
  final inv = 1.0 / math.sqrt(lenSq);
  return ProjectedPoint3(v.x * inv, v.y * inv, v.z * inv);
}

List<ProjectedPoint3> slerpArcPoints(
  (double, double) origin,
  (double, double) target, {
  int segments = 32,
  double maxLift = 0.22,
}) {
  final a = _normalizeVec(latLonToUnit(origin.$1, origin.$2));
  final b = _normalizeVec(latLonToUnit(target.$1, target.$2));
  final dot = (a.x * b.x + a.y * b.y + a.z * b.z).clamp(-1.0, 1.0);
  final omega = math.acos(dot);
  final lift = omega < 1e-4 ? 0.0 : maxLift * (omega / math.pi).clamp(0.22, 1.0);

  final out = <ProjectedPoint3>[];
  for (var i = 0; i <= segments; i++) {
    final u = i / segments;
    ProjectedPoint3 base;
    if (dot > 0.9995) {
      base = _normalizeVec(ProjectedPoint3(
        a.x + (b.x - a.x) * u,
        a.y + (b.y - a.y) * u,
        a.z + (b.z - a.z) * u,
      ));
    } else {
      final sinOmega = math.max(math.sin(omega), 1e-6);
      final wa = math.sin((1.0 - u) * omega) / sinOmega;
      final wb = math.sin(u * omega) / sinOmega;
      base = _normalizeVec(ProjectedPoint3(
        a.x * wa + b.x * wb,
        a.y * wa + b.y * wb,
        a.z * wa + b.z * wb,
      ));
    }
    final radial = 1.0 + math.sin(math.pi * u) * lift;
    out.add(ProjectedPoint3(base.x * radial, base.y * radial, base.z * radial));
  }
  return out;
}
