import 'dart:async';
import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:freeton_flutter/bridge/bridge_client.dart';
import 'package:freeton_flutter/bridge/models.dart';

/// Android `BridgeTransport` backed by `MethodChannel` + `EventChannel` to `libfreeton_android.so`.
class MethodChannelBridgeClient implements BridgeTransport {
  MethodChannelBridgeClient({
    MethodChannel? methodChannel,
    EventChannel? eventChannel,
  })  : _methodChannel = methodChannel ?? const MethodChannel(methodChannelName),
        _eventChannel = eventChannel ?? const EventChannel(eventChannelName);

  static const String methodChannelName = 'dev.freeton.vpn/bridge';
  static const String eventChannelName = 'dev.freeton.vpn/events';

  final MethodChannel _methodChannel;
  final EventChannel _eventChannel;
  final _eventsController = StreamController<BridgeEvent>.broadcast();
  StreamSubscription<dynamic>? _eventSub;
  bool _started = false;

  @override
  Stream<BridgeEvent> get events => _eventsController.stream;

  @override
  Future<void> start() async {
    if (_started) return;
    _started = true;
    _eventSub = _eventChannel.receiveBroadcastStream().listen(
      (dynamic raw) {
        if (raw is! String) return;
        final trimmed = raw.trim();
        if (trimmed.isEmpty) return;
        try {
          final decoded = jsonDecode(trimmed);
          if (decoded is Map<String, dynamic>) {
            final ev = BridgeEvent.fromJson(decoded);
            if (ev != null && !_eventsController.isClosed) {
              _eventsController.add(ev);
            }
          }
        } on FormatException {
          // Ignore malformed event payloads safely.
        }
      },
      onError: (Object err) {
        if (!_eventsController.isClosed) {
          _eventsController.add(
            BridgeErrorEvent(
              command: 'process',
              message: 'Lỗi kênh cầu nối Android: $err',
            ),
          );
        }
      },
    );

    try {
      await _methodChannel.invokeMethod<void>('start');
    } catch (err) {
      if (!_eventsController.isClosed) {
        _eventsController.add(
          BridgeErrorEvent(
            command: 'start',
            message: 'Không thể khởi động lõi VPN Android: $err',
          ),
        );
      }
    }
  }

  @override
  Future<void> restart() async {
    try {
      await _methodChannel.invokeMethod<void>('restart');
    } catch (err) {
      if (!_eventsController.isClosed) {
        _eventsController.add(
          BridgeErrorEvent(
            command: 'process',
            message: 'Không thể khởi động lại lõi VPN Android: $err',
          ),
        );
      }
    }
  }

  @override
  Future<void> send(Map<String, dynamic> command) async {
    final cmdName = command['type']?.toString();
    try {
      await _methodChannel.invokeMethod<void>('sendCommand', jsonEncode(command));
    } catch (err) {
      if (!_eventsController.isClosed) {
        _eventsController.add(
          BridgeErrorEvent(
            command: cmdName ?? 'process',
            message: 'Không thể gửi lệnh tới lõi Android: $err',
          ),
        );
      }
    }
  }

  @override
  Future<void> dispose() async {
    await _eventSub?.cancel();
    _eventSub = null;
    if (_started) {
      try {
        await _methodChannel.invokeMethod<void>('dispose');
      } catch (_) {}
      _started = false;
    }
    await _eventsController.close();
  }
}
