import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:freeton_flutter/bridge/models.dart';

abstract class BridgeTransport {
  Stream<BridgeEvent> get events;
  Future<void> start();
  Future<void> restart() async {}
  Future<void> send(Map<String, dynamic> command);
  Future<void> dispose();
}

Stream<BridgeEvent> parseNdjsonStream(
  Stream<List<int>> byteStream, {
  BridgeEvent? Function()? onExit,
}) async* {
  final lines = byteStream
      .transform(utf8.decoder)
      .transform(const LineSplitter());
  await for (final line in lines) {
    final trimmed = line.trim();
    if (trimmed.isEmpty) continue;
    try {
      final decoded = jsonDecode(trimmed);
      if (decoded is Map<String, dynamic>) {
        final ev = BridgeEvent.fromJson(decoded);
        if (ev != null) yield ev;
      }
    } on FormatException {
      // Ignore stray non-JSON stdout lines cleanly.
    }
  }
  final exitEv = onExit?.call();
  if (exitEv != null) {
    yield exitEv;
  }
}

class ProcessBridgeClient implements BridgeTransport {
  ProcessBridgeClient({String? executablePath}) : _overridePath = executablePath;

  final String? _overridePath;
  final _eventsController = StreamController<BridgeEvent>.broadcast();
  Process? _process;
  StreamSubscription<BridgeEvent>? _stdoutSub;
  StreamSubscription<String>? _stderrSub;
  bool _disposing = false;

  @override
  Stream<BridgeEvent> get events => _eventsController.stream;

  static String? resolveBridgeExecutable({String? overridePath}) {
    if (overridePath != null && File(overridePath).existsSync()) {
      return overridePath;
    }
    final envPath = Platform.environment['FREETON_BRIDGE_PATH'];
    if (envPath != null && envPath.isNotEmpty && File(envPath).existsSync()) {
      return envPath;
    }

    final exeDir = File(Platform.resolvedExecutable).parent.path;
    final candidates = <String>[
      '$exeDir${Platform.pathSeparator}freeton-bridge.exe',
      '${Directory.current.path}${Platform.pathSeparator}rust${Platform.pathSeparator}target${Platform.pathSeparator}debug${Platform.pathSeparator}freeton-bridge.exe',
      '${Directory.current.path}${Platform.pathSeparator}rust${Platform.pathSeparator}target${Platform.pathSeparator}release${Platform.pathSeparator}freeton-bridge.exe',
      '${Directory.current.parent.path}${Platform.pathSeparator}rust${Platform.pathSeparator}target${Platform.pathSeparator}debug${Platform.pathSeparator}freeton-bridge.exe',
      '${Directory.current.parent.path}${Platform.pathSeparator}rust${Platform.pathSeparator}target${Platform.pathSeparator}release${Platform.pathSeparator}freeton-bridge.exe',
    ];
    for (final path in candidates) {
      if (File(path).existsSync()) {
        return path;
      }
    }
    return null;
  }

  @override
  Future<void> start() async {
    if (_process != null) return;
    final exe = resolveBridgeExecutable(overridePath: _overridePath);
    if (exe == null) {
      _eventsController.add(
        const BridgeErrorEvent(
          command: 'start',
          message:
              'Không tìm thấy freeton-bridge.exe. Hãy build `cargo build -p freeton-bridge`.',
        ),
      );
      return;
    }

    final proc = await Process.start(
      exe,
      const [],
      mode: ProcessStartMode.normal,
      runInShell: false,
    );
    _process = proc;

    _stderrSub = proc.stderr
        .transform(utf8.decoder)
        .transform(const LineSplitter())
        .listen((_) {});

    _stdoutSub = parseNdjsonStream(
      proc.stdout,
      onExit: () {
        _process = null;
        if (_disposing) return null;
        return const BridgeErrorEvent(
          command: 'process',
          message: 'Tiến trình cầu nối freeton-bridge đã dừng đột ngột.',
        );
      },
    ).listen(
      (ev) {
        if (!_eventsController.isClosed) {
          _eventsController.add(ev);
        }
      },
      onError: (Object err) {
        if (!_eventsController.isClosed) {
          _eventsController.add(
            BridgeErrorEvent(command: 'stdout', message: err.toString()),
          );
        }
      },
    );
  }

  @override
  Future<void> restart() async {
    await _stdoutSub?.cancel();
    await _stderrSub?.cancel();
    final proc = _process;
    _process = null;
    if (proc != null) {
      try {
        await proc.stdin.close();
      } catch (_) {}
      proc.kill();
    }
    _disposing = false;
    await start();
  }

  @override
  Future<void> send(Map<String, dynamic> command) async {
    final proc = _process;
    final cmdName = command['type']?.toString();
    if (proc == null) {
      if (!_eventsController.isClosed) {
        _eventsController.add(
          BridgeErrorEvent(
            command: cmdName ?? 'process',
            message: 'Tiến trình cầu nối freeton-bridge chưa sẵn sàng.',
          ),
        );
      }
      return;
    }
    try {
      proc.stdin.writeln(jsonEncode(command));
      await proc.stdin.flush();
    } catch (err) {
      _process = null;
      if (!_eventsController.isClosed) {
        _eventsController.add(
          BridgeErrorEvent(
            command: 'process',
            message: 'Không thể gửi lệnh tới freeton-bridge: $err',
          ),
        );
      }
    }
  }

  @override
  Future<void> dispose() async {
    _disposing = true;
    await _stdoutSub?.cancel();
    await _stderrSub?.cancel();
    final proc = _process;
    _process = null;
    if (proc != null) {
      try {
        await proc.stdin.close();
      } catch (_) {}
      proc.kill();
    }
    await _eventsController.close();
  }
}
