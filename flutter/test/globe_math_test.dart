import 'dart:ui';

import 'package:flutter_test/flutter_test.dart';
import 'package:freeton_flutter/bridge/models.dart';
import 'package:freeton_flutter/globe/globe_data.dart';
import 'package:freeton_flutter/globe/globe_math.dart';

void main() {
  const protonSgNode = ServerNode(
    name: 'SG-FREE#1',
    country: 'SG',
    city: 'Singapore',
    load: 35.0,
    domain: 'sg-01.protonvpn.net',
    pingMs: 28.0,
    latitude: 1.3521,
    longitude: 103.8198,
  );

  const warpSgNode = ServerNode(
    name: 'Cloudflare WARP (SIN)',
    country: 'SG',
    city: 'Singapore',
    load: 0.0,
    domain: 'engage.cloudflareclient.com',
    pingMs: 14.0,
    latitude: 1.3521,
    longitude: 103.8198,
  );

  const protonUsNode = ServerNode(
    name: 'US-FREE#1',
    country: 'US',
    city: 'New York',
    load: 45.0,
    domain: 'us-01.protonvpn.net',
    pingMs: 180.0,
    latitude: 39.8283,
    longitude: -98.5795,
  );

  test('projectOrthographic places front-hemisphere point with z > 0 and antipode with z < 0', () {
    final (yawRad, pitchRad) = cameraAnglesForLatLon(16.0, 102.0);
    final front = projectOrthographic(16.0, 102.0, yawRad: yawRad, pitchRad: pitchRad);
    final back = projectOrthographic(-16.0, -78.0, yawRad: yawRad, pitchRad: pitchRad);
    expect(front.z, greaterThan(0.9));
    expect(back.z, lessThan(-0.9));
  });

  test('buildCountryMarkers emits WARP marker offset +2.2 deg lon when overlapping Proton country', () {
    final markers = buildCountryMarkers(const [protonSgNode, warpSgNode]);
    final proton = markers.firstWhere((m) => !m.isWarp);
    final warp = markers.firstWhere((m) => m.isWarp);
    expect(warp.lon - proton.lon, closeTo(2.2, 0.01));
    expect(warp.countryCode, 'WARP');
  });

  test('hitTestMarker picks closest front-facing marker within radius and ignores back markers', () {
    final markers = buildCountryMarkers(const [protonSgNode, protonUsNode]);
    final (yawFront, pitchFront) = cameraAnglesForLatLon(1.3521, 103.8198);
    final sg = markers.firstWhere((m) => m.countryCode == 'SG');
    final sgPos = projectMarkerToScreen(
      sg,
      size: const Size(300, 300),
      yawRad: yawFront,
      pitchRad: pitchFront,
      zoom: 1.0,
    );
    expect(sgPos, isNotNull);
    expect(
      hitTestMarker(
        markers,
        sgPos!,
        size: const Size(300, 300),
        yawRad: yawFront,
        pitchRad: pitchFront,
        zoom: 1.0,
      )?.countryCode,
      'SG',
    );

    final (yawBack, pitchBack) = cameraAnglesForLatLon(-1.3521, -76.1802);
    expect(
      hitTestMarker(
        markers,
        const Offset(150, 150),
        size: const Size(300, 300),
        yawRad: yawBack,
        pitchRad: pitchBack,
        zoom: 1.0,
      ),
      isNull,
    );
  });

  test('isLand and countryDisplayName match ported reference datasets', () {
    expect(isLand(21.03, 105.85), isTrue);
    expect(isLand(35.68, 139.65), isTrue);
    expect(isLand(0.0, -140.0), isFalse);
    expect(landDots().length, inInclusiveRange(1350, 1950));
    expect(countryDisplayName('JP'), 'Nhật Bản (JP)');
    expect(fallbackCountryCoords('vn'), isNotNull);
  });

  test('applyGlobeDrag moves front center point in exact pointer drag direction', () {
    final origin = projectOrthographic(0.0, 0.0, yawRad: 0.0, pitchRad: 0.0);
    final (center, radius) = globeGeometry(const Size(300, 300), 1.0);
    final beforePos = Offset(center.dx + origin.x * radius, center.dy - origin.y * radius);

    final upDrag = applyGlobeDrag(yaw: 0.0, pitch: 0.0, delta: const Offset(0, -20));
    expect(upDrag.velPitch, lessThan(0));
    final upProj = projectOrthographic(0.0, 0.0, yawRad: upDrag.yaw, pitchRad: upDrag.pitch);
    final afterUpPos = Offset(center.dx + upProj.x * radius, center.dy - upProj.y * radius);
    expect(afterUpPos.dy, lessThan(beforePos.dy));

    final rightDrag = applyGlobeDrag(yaw: 0.0, pitch: 0.0, delta: const Offset(20, 0));
    expect(rightDrag.velYaw, greaterThan(0));
    final rightProj = projectOrthographic(0.0, 0.0, yawRad: rightDrag.yaw, pitchRad: rightDrag.pitch);
    final afterRightPos = Offset(center.dx + rightProj.x * radius, center.dy - rightProj.y * radius);
    expect(afterRightPos.dx, greaterThan(beforePos.dx));
  });
}
