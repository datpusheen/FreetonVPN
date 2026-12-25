import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:freeton_flutter/bridge/method_channel_bridge_client.dart';
import 'package:freeton_flutter/bridge/models.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  test('MethodChannelBridgeClient dispatches lifecycle and commands cleanly', () async {
    final calls = <MethodCall>[];
    final messenger = TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;

    messenger.setMockMethodCallHandler(
      const MethodChannel(MethodChannelBridgeClient.methodChannelName),
      (call) async {
        calls.add(call);
        return null;
      },
    );
    messenger.setMockStreamHandler(
      const EventChannel(MethodChannelBridgeClient.eventChannelName),
      MockStreamHandler.inline(
        onListen: (_, sink) {
          sink.success('{not-json}');
          sink.success(jsonEncode({
            'type': 'service_health',
            'healthy': true,
            'error': null,
          }));
        },
      ),
    );

    final client = MethodChannelBridgeClient();
    final events = <BridgeEvent>[];
    final sub = client.events.listen(events.add);

    await client.start();
    await client.send({'type': 'refresh_game_catalog', 'force': true});
    await client.restart();
    await Future<void>.delayed(Duration.zero);

    expect(calls.map((c) => c.method).toList(), ['start', 'sendCommand', 'restart']);
    expect(events.length, 1);
    expect(events.first, isA<ServiceHealthEvent>());

    await client.dispose();
    await sub.cancel();
    expect(calls.last.method, 'dispose');

    messenger.setMockMethodCallHandler(
      const MethodChannel(MethodChannelBridgeClient.methodChannelName),
      null,
    );
    messenger.setMockStreamHandler(
      const EventChannel(MethodChannelBridgeClient.eventChannelName),
      null,
    );
  });

  test('MethodChannelBridgeClient emits BridgeErrorEvent when send fails', () async {
    final messenger = TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
    messenger.setMockMethodCallHandler(
      const MethodChannel(MethodChannelBridgeClient.methodChannelName),
      (call) async {
        if (call.method == 'sendCommand') {
          throw PlatformException(code: 'ERR', message: 'channel closed');
        }
        return null;
      },
    );
    messenger.setMockStreamHandler(
      const EventChannel(MethodChannelBridgeClient.eventChannelName),
      MockStreamHandler.inline(onListen: (_, _) {}),
    );

    final client = MethodChannelBridgeClient();
    final events = <BridgeEvent>[];
    final sub = client.events.listen(events.add);

    await client.start();
    await client.send({'type': 'init'});
    await Future<void>.delayed(Duration.zero);

    expect(events.single, isA<BridgeErrorEvent>());
    final err = events.single as BridgeErrorEvent;
    expect(err.command, 'init');

    await client.dispose();
    await sub.cancel();
    messenger.setMockMethodCallHandler(
      const MethodChannel(MethodChannelBridgeClient.methodChannelName),
      null,
    );
    messenger.setMockStreamHandler(
      const EventChannel(MethodChannelBridgeClient.eventChannelName),
      null,
    );
  });
}
