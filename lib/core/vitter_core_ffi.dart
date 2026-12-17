import 'dart:convert';
import 'dart:ffi';
import 'dart:io';

import 'package:ffi/ffi.dart';
import 'package:path/path.dart' as p;

typedef _VitterInitNative = Int32 Function(Pointer<Utf8> dataDir);
typedef _VitterInitDart = int Function(Pointer<Utf8> dataDir);

typedef _VitterNoArgIntNative = Int32 Function();
typedef _VitterNoArgIntDart = int Function();

typedef _VitterNoArgStrNative = Pointer<Utf8> Function();
typedef _VitterNoArgStrDart = Pointer<Utf8> Function();

typedef _VitterGetMessagesNative = Pointer<Utf8> Function(
  Pointer<Utf8> chatId,
  Int64 limit,
  Int64 beforeTimestamp,
);
typedef _VitterGetMessagesDart = Pointer<Utf8> Function(
  Pointer<Utf8> chatId,
  int limit,
  int beforeTimestamp,
);

typedef _VitterOneStrRetStrNative = Pointer<Utf8> Function(Pointer<Utf8> arg);
typedef _VitterOneStrRetStrDart = Pointer<Utf8> Function(Pointer<Utf8> arg);

typedef _VitterTwoStrRetIntNative = Int32 Function(
  Pointer<Utf8> a,
  Pointer<Utf8> b,
);
typedef _VitterTwoStrRetIntDart = int Function(
  Pointer<Utf8> a,
  Pointer<Utf8> b,
);

typedef _VitterStrIntRetIntNative = Int32 Function(
  Pointer<Utf8> a,
  Int32 b,
);
typedef _VitterStrIntRetIntDart = int Function(
  Pointer<Utf8> a,
  int b,
);

typedef _VitterU64RetIntNative = Int32 Function(Uint64 groupId);
typedef _VitterU64RetIntDart = int Function(int groupId);

typedef _VitterStrU8RetIntNative = Int32 Function(
  Pointer<Utf8> jsonIds,
  Uint8 inputType,
);
typedef _VitterStrU8RetIntDart = int Function(
  Pointer<Utf8> jsonIds,
  int inputType,
);

typedef _VitterOneStrRetIntNative = Int32 Function(Pointer<Utf8> arg);
typedef _VitterOneStrRetIntDart = int Function(Pointer<Utf8> arg);

typedef _VitterDownloadMediaNative = Int32 Function(
  Pointer<Utf8> downloadId,
  Pointer<Utf8> bucket,
  Int32 isPhoto,
);
typedef _VitterDownloadMediaDart = int Function(
  Pointer<Utf8> downloadId,
  Pointer<Utf8> bucket,
  int isPhoto,
);

typedef _VitterTwoStrIntRetStrNative = Pointer<Utf8> Function(
  Pointer<Utf8> a,
  Pointer<Utf8> b,
  Int64 limit,
);
typedef _VitterTwoStrIntRetStrDart = Pointer<Utf8> Function(
  Pointer<Utf8> a,
  Pointer<Utf8> b,
  int limit,
);

typedef _VitterTwoStrRetStrNative = Pointer<Utf8> Function(
  Pointer<Utf8> a,
  Pointer<Utf8> b,
);
typedef _VitterTwoStrRetStrDart = Pointer<Utf8> Function(
  Pointer<Utf8> a,
  Pointer<Utf8> b,
);

typedef _VitterFreeStringNative = Void Function(Pointer<Utf8> ptr);
typedef _VitterFreeStringDart = void Function(Pointer<Utf8> ptr);

/// Cross-platform FFI bridge to the autonomous Rust `vitter_core` shared library.
/// Zero external `Viber.exe` dependency — runs native protocol directly in-process.
class VitterCoreFfi {
  VitterCoreFfi._(DynamicLibrary lib, this.libraryPath)
      : _init = lib.lookupFunction<_VitterInitNative, _VitterInitDart>(
          'vitter_init',
        ),
        _startQrLogin = lib.lookupFunction<_VitterNoArgIntNative, _VitterNoArgIntDart>(
          'vitter_start_qr_login',
        ),
        _pollEvent = lib.lookupFunction<_VitterNoArgStrNative, _VitterNoArgStrDart>(
          'vitter_poll_event',
        ),
        _getStatus = lib.lookupFunction<_VitterNoArgStrNative, _VitterNoArgStrDart>(
          'vitter_get_status',
        ),
        _getChats = lib.lookupFunction<_VitterNoArgStrNative, _VitterNoArgStrDart>(
          'vitter_get_chats',
        ),
        _getMessages = lib.lookupFunction<_VitterGetMessagesNative, _VitterGetMessagesDart>(
          'vitter_get_messages',
        ),
        _getParticipants = lib.lookupFunction<_VitterOneStrRetStrNative, _VitterOneStrRetStrDart>(
          'vitter_get_participants',
        ),
        _getContacts = lib.lookupFunction<_VitterNoArgStrNative, _VitterNoArgStrDart>(
          'vitter_get_contacts',
        ),
        _sendMessage = lib.lookupFunction<_VitterTwoStrRetIntNative, _VitterTwoStrRetIntDart>(
          'vitter_send_message',
        ),
        _sendTyping = lib.lookupFunction<_VitterStrIntRetIntNative, _VitterStrIntRetIntDart>(
          'vitter_send_typing',
        ),
        _requestGroupInfo = lib.lookupFunction<_VitterU64RetIntNative, _VitterU64RetIntDart>(
          'vitter_request_group_info',
        ),
        _requestUsersDetails =
            lib.lookupFunction<_VitterStrU8RetIntNative, _VitterStrU8RetIntDart>(
          'vitter_request_users_details',
        ),
        _markChatRead = lib.lookupFunction<_VitterOneStrRetIntNative, _VitterOneStrRetIntDart>(
          'vitter_mark_chat_read',
        ),
        _downloadMedia =
            lib.lookupFunction<_VitterDownloadMediaNative, _VitterDownloadMediaDart>(
          'vitter_download_media',
        ),
        _syncAll = lib.lookupFunction<_VitterNoArgIntNative, _VitterNoArgIntDart>(
          'vitter_sync_all',
        ),
        _logout = lib.lookupFunction<_VitterNoArgIntNative, _VitterNoArgIntDart>(
          'vitter_logout',
        ),
        _shutdown = lib.lookupFunction<_VitterNoArgIntNative, _VitterNoArgIntDart>(
          'vitter_shutdown',
        ),
        _getChatMedia = lib.lookupFunction<_VitterTwoStrIntRetStrNative,
            _VitterTwoStrIntRetStrDart>(
          'vitter_get_chat_media',
        ),
        _searchMessages = lib.lookupFunction<_VitterTwoStrIntRetStrNative,
            _VitterTwoStrIntRetStrDart>(
          'vitter_search_messages',
        ),
        _setChatMuted = lib.lookupFunction<_VitterStrIntRetIntNative,
            _VitterStrIntRetIntDart>(
          'vitter_set_chat_muted',
        ),
        _setChatPinned = lib.lookupFunction<_VitterStrIntRetIntNative,
            _VitterStrIntRetIntDart>(
          'vitter_set_chat_pinned',
        ),
        _command = lib.lookupFunction<_VitterTwoStrRetIntNative,
            _VitterTwoStrRetIntDart>(
          'vitter_command',
        ),
        _query = lib.lookupFunction<_VitterTwoStrRetStrNative,
            _VitterTwoStrRetStrDart>(
          'vitter_query',
        ),
        _freeString = lib.lookupFunction<_VitterFreeStringNative, _VitterFreeStringDart>(
          'vitter_free_string',
        );

  final String libraryPath;

  final _VitterInitDart _init;
  final _VitterNoArgIntDart _startQrLogin;
  final _VitterNoArgStrDart _pollEvent;
  final _VitterNoArgStrDart _getStatus;
  final _VitterNoArgStrDart _getChats;
  final _VitterGetMessagesDart _getMessages;
  final _VitterOneStrRetStrDart _getParticipants;
  final _VitterNoArgStrDart _getContacts;
  final _VitterTwoStrRetIntDart _sendMessage;
  final _VitterStrIntRetIntDart _sendTyping;
  final _VitterU64RetIntDart _requestGroupInfo;
  final _VitterStrU8RetIntDart _requestUsersDetails;
  final _VitterOneStrRetIntDart _markChatRead;
  final _VitterDownloadMediaDart _downloadMedia;
  final _VitterNoArgIntDart _syncAll;
  final _VitterNoArgIntDart _logout;
  final _VitterNoArgIntDart _shutdown;
  final _VitterTwoStrIntRetStrDart _getChatMedia;
  final _VitterTwoStrIntRetStrDart _searchMessages;
  final _VitterStrIntRetIntDart _setChatMuted;
  final _VitterStrIntRetIntDart _setChatPinned;
  final _VitterTwoStrRetIntDart _command;
  final _VitterTwoStrRetStrDart _query;
  final _VitterFreeStringDart _freeString;

  static String get _libFileName {
    if (Platform.isWindows) return 'vitter_core.dll';
    if (Platform.isMacOS) return 'libvitter_core.dylib';
    return 'libvitter_core.so';
  }

  /// Opens `vitter_core` searching beside the running executable first,
  /// then standard Linux/macOS bundle `lib/` paths, then local dev build output.
  static VitterCoreFfi open() {
    final exeDir = p.dirname(Platform.resolvedExecutable);
    final name = _libFileName;
    final candidates = <String>[
      p.join(exeDir, name),
      if (Platform.isLinux) p.join(exeDir, 'lib', name),
      if (Platform.isMacOS) p.join(exeDir, '..', 'Frameworks', name),
      p.join(Directory.current.path, 'native', 'target', 'release', name),
      p.join(Directory.current.path, 'native', 'target', 'debug', name),
      name,
    ];

    Object? lastErr;
    for (final candidate in candidates) {
      if (candidate != name && !File(candidate).existsSync()) {
        continue;
      }
      try {
        final lib = DynamicLibrary.open(candidate);
        return VitterCoreFfi._(lib, candidate);
      } catch (e) {
        lastErr = e;
      }
    }
    throw StateError(
      'Unable to load $name (checked ${candidates.join(', ')}): $lastErr',
    );
  }

  String? _consumeCString(Pointer<Utf8> ptr) {
    if (ptr == nullptr) return null;
    try {
      return ptr.toDartString();
    } finally {
      _freeString(ptr);
    }
  }

  int init(String dataDir) {
    final pDir = dataDir.toNativeUtf8();
    try {
      return _init(pDir);
    } finally {
      malloc.free(pDir);
    }
  }

  int startQrLogin() => _startQrLogin();

  Map<String, dynamic>? pollEvent() {
    final raw = _consumeCString(_pollEvent());
    if (raw == null || raw.isEmpty) return null;
    final decoded = jsonDecode(raw);
    return decoded is Map<String, dynamic> ? decoded : null;
  }

  Map<String, dynamic>? getStatus() {
    final raw = _consumeCString(_getStatus());
    if (raw == null || raw.isEmpty) return null;
    final decoded = jsonDecode(raw);
    return decoded is Map<String, dynamic> ? decoded : null;
  }

  List<Map<String, dynamic>> getChats() {
    final raw = _consumeCString(_getChats());
    if (raw == null || raw.isEmpty) return const [];
    final decoded = jsonDecode(raw);
    if (decoded is! List) return const [];
    return decoded.whereType<Map<String, dynamic>>().toList();
  }

  List<Map<String, dynamic>> getMessages(
    String chatId, {
    int limit = 80,
    int beforeTimestamp = 0,
  }) {
    final pCid = chatId.toNativeUtf8();
    try {
      final raw = _consumeCString(_getMessages(pCid, limit, beforeTimestamp));
      if (raw == null || raw.isEmpty) return const [];
      final decoded = jsonDecode(raw);
      if (decoded is! List) return const [];
      return decoded.whereType<Map<String, dynamic>>().toList();
    } finally {
      malloc.free(pCid);
    }
  }

  List<Map<String, dynamic>> getParticipants(String chatId) {
    final pCid = chatId.toNativeUtf8();
    try {
      final raw = _consumeCString(_getParticipants(pCid));
      if (raw == null || raw.isEmpty) return const [];
      final decoded = jsonDecode(raw);
      if (decoded is! List) return const [];
      return decoded.whereType<Map<String, dynamic>>().toList();
    } finally {
      malloc.free(pCid);
    }
  }

  List<Map<String, dynamic>> getContacts() {
    final raw = _consumeCString(_getContacts());
    if (raw == null || raw.isEmpty) return const [];
    final decoded = jsonDecode(raw);
    if (decoded is! List) return const [];
    return decoded.whereType<Map<String, dynamic>>().toList();
  }

  int sendMessage(String chatId, String text) {
    final pCid = chatId.toNativeUtf8();
    final pText = text.toNativeUtf8();
    try {
      return _sendMessage(pCid, pText);
    } finally {
      malloc.free(pCid);
      malloc.free(pText);
    }
  }

  int sendTyping(String chatId, bool active) {
    final pCid = chatId.toNativeUtf8();
    try {
      return _sendTyping(pCid, active ? 1 : 0);
    } finally {
      malloc.free(pCid);
    }
  }

  int requestGroupInfo(int groupId) => _requestGroupInfo(groupId);

  int requestUsersDetails(List<String> userIds, {int inputType = 0}) {
    if (userIds.isEmpty) return 0;
    final pJson = jsonEncode(userIds).toNativeUtf8();
    try {
      return _requestUsersDetails(pJson, inputType);
    } finally {
      malloc.free(pJson);
    }
  }

  int markChatRead(String chatId) {
    final pCid = chatId.toNativeUtf8();
    try {
      return _markChatRead(pCid);
    } finally {
      malloc.free(pCid);
    }
  }

  int downloadMedia(String downloadId, {String bucket = '', bool isPhoto = true}) {
    final pDl = downloadId.toNativeUtf8();
    final pBucket = bucket.toNativeUtf8();
    try {
      return _downloadMedia(pDl, pBucket, isPhoto ? 1 : 0);
    } finally {
      malloc.free(pDl);
      malloc.free(pBucket);
    }
  }

  int syncAll() => _syncAll();

  int logout() => _logout();

  List<Map<String, dynamic>> getChatMedia(
    String chatId, {
    String kind = 'media',
    int limit = 120,
  }) {
    final pCid = chatId.toNativeUtf8();
    final pKind = kind.toNativeUtf8();
    try {
      final raw = _consumeCString(_getChatMedia(pCid, pKind, limit));
      if (raw == null || raw.isEmpty) return const [];
      final decoded = jsonDecode(raw);
      if (decoded is! List) return const [];
      return decoded.whereType<Map<String, dynamic>>().toList();
    } finally {
      malloc.free(pCid);
      malloc.free(pKind);
    }
  }

  List<Map<String, dynamic>> searchMessages(
    String chatId,
    String query, {
    int limit = 80,
  }) {
    final pCid = chatId.toNativeUtf8();
    final pQ = query.toNativeUtf8();
    try {
      final raw = _consumeCString(_searchMessages(pCid, pQ, limit));
      if (raw == null || raw.isEmpty) return const [];
      final decoded = jsonDecode(raw);
      if (decoded is! List) return const [];
      return decoded.whereType<Map<String, dynamic>>().toList();
    } finally {
      malloc.free(pCid);
      malloc.free(pQ);
    }
  }

  int setChatMuted(String chatId, bool muted) {
    final pCid = chatId.toNativeUtf8();
    try {
      return _setChatMuted(pCid, muted ? 1 : 0);
    } finally {
      malloc.free(pCid);
    }
  }

  int setChatPinned(String chatId, bool pinned) {
    final pCid = chatId.toNativeUtf8();
    try {
      return _setChatPinned(pCid, pinned ? 1 : 0);
    } finally {
      malloc.free(pCid);
    }
  }

  int command(String action, Map<String, dynamic> payload) {
    final pAct = action.toNativeUtf8();
    final pJson = jsonEncode(payload).toNativeUtf8();
    try {
      return _command(pAct, pJson);
    } finally {
      malloc.free(pAct);
      malloc.free(pJson);
    }
  }

  List<Map<String, dynamic>> queryList(
    String action,
    Map<String, dynamic> payload,
  ) {
    final pAct = action.toNativeUtf8();
    final pJson = jsonEncode(payload).toNativeUtf8();
    try {
      final raw = _consumeCString(_query(pAct, pJson));
      if (raw == null || raw.isEmpty) return const [];
      final decoded = jsonDecode(raw);
      if (decoded is! List) return const [];
      return decoded.whereType<Map<String, dynamic>>().toList();
    } finally {
      malloc.free(pAct);
      malloc.free(pJson);
    }
  }

  int shutdown() => _shutdown();
}
