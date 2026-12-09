import 'dart:async';
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:freeton_flutter/bridge/bridge_client.dart';
import 'package:freeton_flutter/bridge/models.dart';

void main() {
  test('decodes chunked UTF-8 NDJSON frames split across byte chunks', () async {
    final byteCtrl = StreamController<List<int>>();
    final events = <BridgeEvent>[];
    final done = parseNdjsonStream(byteCtrl.stream, onExit: null).listen(events.add);

    final lineBytes = utf8.encode(
      '{"type":"scan_progress","text":"Đang đo ping: Hà Lan (NL)..."}\n',
    );
    // Split right in the middle of a multi-byte Vietnamese UTF-8 character.
    final split = 39;
    byteCtrl.add(lineBytes.sublist(0, split));
    await Future<void>.delayed(Duration.zero);
    expect(events, isEmpty);

    final doneFuture = done.asFuture<void>();
    byteCtrl.add(lineBytes.sublist(split));
    await byteCtrl.close();
    await doneFuture;

    expect(events, hasLength(1));
    expect(events.first, isA<ScanProgressEvent>());
    expect(
      (events.first as ScanProgressEvent).text,
      'Đang đo ping: Hà Lan (NL)...',
    );
  });

  test('skips stray non-JSON stdout lines without crashing and surfaces exit event', () async {
    final byteCtrl = StreamController<List<int>>();
    final events = <BridgeEvent>[];
    final sub = parseNdjsonStream(
      byteCtrl.stream,
      onExit: () => const BridgeErrorEvent(
        command: 'process',
        message: 'freeton-bridge exited unexpectedly (code 1)',
      ),
    ).listen(events.add);

    final subFuture = sub.asFuture<void>();
    byteCtrl.add(utf8.encode('not-json-debug-noise\n'));
    byteCtrl.add(utf8.encode('{"type":"service_health","healthy":true,"error":null}\n'));
    await byteCtrl.close();
    await subFuture;

    expect(events, hasLength(2));
    expect(events[0], isA<ServiceHealthEvent>());
    expect(events[1], isA<BridgeErrorEvent>());
  });

  test('ServerNode.fromJson / toJson preserves camelCase keys expected by freeton-core', () {
    final jsonMap = <String, dynamic>{
      'name': 'JP-FREE#1',
      'country': 'JP',
      'entryCountry': 'JP',
      'city': 'Tokyo',
      'load': 42.0,
      'status': 1,
      'domain': 'jp-01.protonvpn.net',
      'entryIP': '1.2.3.4',
      'exitIP': '1.2.3.5',
      'x25519PublicKey': 'PUBKEY==',
      'activePhysicalServers': 2,
      'pingTarget': '1.2.3.4',
      'pingMs': 35.5,
      'latitude': 35.67,
      'longitude': 139.65,
    };
    final node = ServerNode.fromJson(jsonMap);
    expect(node.entryCountry, 'JP');
    expect(node.entryIp, '1.2.3.4');
    expect(node.exitIp, '1.2.3.5');
    expect(node.x25519PublicKey, 'PUBKEY==');
    expect(node.activePhysicalServers, 2);
    expect(node.pingTarget, '1.2.3.4');
    expect(node.pingMs, 35.5);

    final encoded = node.toJson();
    expect(encoded['entryCountry'], 'JP');
    expect(encoded['entryIP'], '1.2.3.4');
    expect(encoded['exitIP'], '1.2.3.5');
    expect(encoded['x25519PublicKey'], 'PUBKEY==');
    expect(encoded['activePhysicalServers'], 2);
    expect(encoded['pingTarget'], '1.2.3.4');
    expect(encoded['pingMs'], 35.5);
  });

  test('send on stopped ProcessBridgeClient emits BridgeErrorEvent without throwing', () async {
    final client = ProcessBridgeClient();
    final events = <BridgeEvent>[];
    final sub = client.events.listen(events.add);

    await client.send(const {'type': 'scan_servers', 'fetch_location': true});
    await Future<void>.delayed(Duration.zero);

    expect(events, hasLength(1));
    expect(events.first, isA<BridgeErrorEvent>());
    await sub.cancel();
    await client.dispose();
  });
}
