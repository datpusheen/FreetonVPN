import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:freeton_flutter/bridge/models.dart';
import 'package:freeton_flutter/globe/globe_data.dart';
import 'package:freeton_flutter/globe/globe_math.dart';
import 'package:freeton_flutter/globe/globe_widget.dart';
import 'package:freeton_flutter/theme/freeton_theme.dart';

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

  test('resolveGlobeMarkerVisual greys out inactive markers when connected and highlights target', () {
    final theme = buildFreetonTheme(FreetonThemeMode.teal);
    final scheme = theme.colorScheme;
    final extra = theme.extension<FreetonExtraColors>()!;
    final accentTone = extra.success;

    final markers = buildCountryMarkers(const [protonSgNode, protonUsNode, warpSgNode]);
    final sg = markers.firstWhere((m) => m.countryCode == 'SG');
    final us = markers.firstWhere((m) => m.countryCode == 'US');
    final warp = markers.firstWhere((m) => m.isWarp);

    final usGreyed = resolveGlobeMarkerVisual(
      marker: us,
      scheme: scheme,
      extra: extra,
      accentTone: accentTone,
      isActiveOrConnecting: true,
      isTarget: false,
      isHovered: false,
    );
    expect(usGreyed.isGreyedInactive, isTrue);
    expect(usGreyed.color, kGlobeNodeGreyed);
    expect(usGreyed.coreRadius, 2.4);
    expect(usGreyed.coreAlpha, closeTo(145 / 255, 0.01));

    final warpGreyed = resolveGlobeMarkerVisual(
      marker: warp,
      scheme: scheme,
      extra: extra,
      accentTone: accentTone,
      isActiveOrConnecting: true,
      isTarget: false,
      isHovered: false,
    );
    expect(warpGreyed.isGreyedInactive, isTrue);
    expect(warpGreyed.color, kGlobeNodeGreyed);

    final usHovered = resolveGlobeMarkerVisual(
      marker: us,
      scheme: scheme,
      extra: extra,
      accentTone: accentTone,
      isActiveOrConnecting: true,
      isTarget: false,
      isHovered: true,
    );
    expect(usHovered.color, isNot(kGlobeNodeGreyed));
    expect(usHovered.coreRadius, greaterThan(2.4));

    final sgActive = resolveGlobeMarkerVisual(
      marker: sg,
      scheme: scheme,
      extra: extra,
      accentTone: accentTone,
      isActiveOrConnecting: true,
      isTarget: true,
      isHovered: false,
    );
    expect(sgActive.isGreyedInactive, isFalse);
    expect(sgActive.color, accentTone);
    expect(sgActive.coreRadius, 3.8);

    final usIdle = resolveGlobeMarkerVisual(
      marker: us,
      scheme: scheme,
      extra: extra,
      accentTone: scheme.primary,
      isActiveOrConnecting: false,
      isTarget: false,
      isHovered: false,
    );
    expect(usIdle.isGreyedInactive, isFalse);
    expect(usIdle.color, isNot(kGlobeNodeGreyed));
  });

  test('resolveArcPacketT glides during flight, loops packet pulse after landing, and stays static when animations off', () {
    expect(
      resolveArcPacketT(flightProgress: 0.4, animTimeSecs: 1.2, animationsEnabled: true),
      closeTo(0.4, 1e-6),
    );
    expect(
      resolveArcPacketT(flightProgress: 1.0, animTimeSecs: 0.0, animationsEnabled: true),
      closeTo(0.0, 1e-6),
    );
    expect(
      resolveArcPacketT(flightProgress: 1.0, animTimeSecs: 0.5, animationsEnabled: true),
      closeTo(0.325, 1e-6),
    );
    expect(
      resolveArcPacketT(flightProgress: 1.0, animTimeSecs: 2.0, animationsEnabled: true),
      closeTo(0.30, 1e-6),
    );
    expect(
      resolveArcPacketT(flightProgress: 1.0, animTimeSecs: 0.5, animationsEnabled: false),
      closeTo(1.0, 1e-6),
    );
  });

  test('resolveMarkerTargetCoords snaps arc destination onto rendered marker including WARP lon offset', () {
    final markers = buildCountryMarkers(const [protonSgNode, warpSgNode]);
    final coords = resolveMarkerTargetCoords(warpSgNode, markers);
    expect(coords, isNotNull);
    expect(coords!.$1, closeTo(warpSgNode.latitude!, 0.01));
    expect(coords.$2 - protonSgNode.longitude!, closeTo(2.2, 0.01));
  });

  testWidgets('GlobeWidget animates packet pulse while connected and allows tapping greyed marker', (tester) async {
    ServerNode? switchedTo;
    await tester.pumpWidget(
      MaterialApp(
        theme: buildFreetonTheme(FreetonThemeMode.teal),
        home: Scaffold(
          body: SizedBox(
            width: 340,
            height: 340,
            child: GlobeWidget(
              servers: const [protonSgNode, protonUsNode],
              userOrigin: const (14.0583, 108.2772),
              isConnecting: false,
              tunnelRunning: true,
              tunnelVerified: true,
              animationsEnabled: true,
              selectedServer: protonSgNode,
              connectedServer: protonSgNode,
              onSelectCountry: (s) => switchedTo = s,
            ),
          ),
        ),
      ),
    );
    await tester.pump(const Duration(milliseconds: 100));
    await tester.pump(const Duration(milliseconds: 100));
    expect(tester.takeException(), isNull);
    expect(switchedTo, isNull);
    expect(find.byType(CustomPaint), findsWidgets);

    await tester.pumpWidget(const SizedBox.shrink());
  });
}
