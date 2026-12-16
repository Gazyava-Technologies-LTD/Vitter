import 'dart:async';
import 'dart:convert';
import 'dart:io';

/// Persistent JSON-RPC client speaking newline-delimited JSON to `vitter_bridge`
/// inside the headless Viber Qt6 engine on `127.0.0.1:<port>`.
class ViberBridgeClient {
  ViberBridgeClient({this.port = 45719});

  final int port;
  Socket? _socket;
  StreamSubscription<String>? _sub;
  int _nextId = 1;
  final Map<int, Completer<Map<String, dynamic>>> _pending = {};

  bool get isConnected => _socket != null;

  Future<bool> connect({Duration timeout = const Duration(seconds: 3)}) async {
    if (_socket != null) return true;
    try {
      final sock = await Socket.connect(
        InternetAddress.loopbackIPv4,
        port,
        timeout: timeout,
      );
      _socket = sock;
      _sub = utf8.decoder
          .bind(sock)
          .transform(const LineSplitter())
          .listen(
            _onLine,
            onError: (_) => _handleDisconnect(),
            onDone: _handleDisconnect,
          );
      return true;
    } catch (_) {
      return false;
    }
  }

  void _onLine(String line) {
    if (line.trim().isEmpty) return;
    try {
      final decoded = jsonDecode(line);
      if (decoded is! Map<String, dynamic>) return;
      final id = decoded['id'];
      if (id is int) {
        final c = _pending.remove(id);
        c?.complete(decoded);
      }
    } catch (_) {}
  }

  void _handleDisconnect() {
    _sub?.cancel();
    _sub = null;
    try {
      _socket?.destroy();
    } catch (_) {}
    _socket = null;
    for (final c in _pending.values) {
      if (!c.isCompleted) {
        c.completeError(const SocketException('vitter_bridge disconnected'));
      }
    }
    _pending.clear();
  }

  Future<Map<String, dynamic>> call(
    String method, [
    Map<String, dynamic>? params,
    Duration timeout = const Duration(seconds: 6),
  ]) async {
    if (_socket == null) {
      final ok = await connect();
      if (!ok) {
        throw const SocketException('Unable to connect to vitter_bridge');
      }
    }

    final id = _nextId++;
    final completer = Completer<Map<String, dynamic>>();
    _pending[id] = completer;

    final payload = jsonEncode({
      'id': id,
      'method': method,
      'params': ?params,
    });
    _socket!.writeln(payload);
    await _socket!.flush();

    return completer.future.timeout(
      timeout,
      onTimeout: () {
        _pending.remove(id);
        throw TimeoutException('vitter_bridge RPC "$method" timed out');
      },
    );
  }

  Future<bool> ping() async {
    try {
      final resp = await call('ping');
      final res = resp['result'];
      return res is Map<String, dynamic> && res['pong'] == true;
    } catch (_) {
      return false;
    }
  }

  Future<int> hideWindows() async {
    try {
      final resp = await call('hide_windows');
      final res = resp['result'];
      if (res is Map<String, dynamic>) {
        return (res['hidden'] as num?)?.toInt() ?? 0;
      }
    } catch (_) {}
    return 0;
  }

  /// Discovers C++ QAbstractItemModel instances (`ConversationModel`, `ChatModel`, etc.)
  /// in Viber's QObject tree and attaches them to `globalThis` with `CppOwnership`.
  Future<List<String>> exposeModels() async {
    try {
      final resp = await call('expose_models');
      final res = resp['result'];
      if (res is Map<String, dynamic> && res['models'] is List) {
        return (res['models'] as List).map((e) => e.toString()).toList();
      }
    } catch (_) {}
    return const [];
  }

  /// Evaluates a JavaScript expression inside Viber's live root QML context.
  Future<String?> evalQml(String code) async {
    final resp = await call('eval_qml', {'code': code});
    final res = resp['result'];
    if (res is Map<String, dynamic> && res['ok'] == true) {
      return res['result']?.toString();
    }
    return null;
  }

  Future<Map<String, dynamic>?> evalQmlJson(String jsExprReturningObject) async {
    final raw = await evalQml('JSON.stringify($jsExprReturningObject)');
    if (raw == null || raw.isEmpty || raw == 'undefined' || raw == 'null') {
      return null;
    }
    try {
      final decoded = jsonDecode(raw);
      return decoded is Map<String, dynamic> ? decoded : null;
    } catch (_) {
      return null;
    }
  }

  Future<void> close() async {
    _handleDisconnect();
  }
}
