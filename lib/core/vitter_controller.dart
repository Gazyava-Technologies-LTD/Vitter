import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:material_ui/material_ui.dart';
import 'package:path/path.dart' as p;
import 'package:path_provider/path_provider.dart';

import 'viber_models.dart';
import 'vitter_core_ffi.dart';

/// Main state controller for Vitter.
/// Drives the autonomous Rust `vitter_core` shared library via `dart:ffi`
/// with zero background `Viber.exe` process.
class VitterController extends ChangeNotifier {
  VitterCoreFfi? _ffi;
  Timer? _eventTimer;
  Timer? _qrExpiryTimer;
  Timer? _typingStopTimer;
  Timer? _syncSafetyTimer;
  final Map<String, Timer> _typingClearTimers = {};

  bool _disposed = false;
  bool _typingActive = false;

  ViberSessionPhase _phase = ViberSessionPhase.idle;
  ViberQrState _qrState = const ViberQrState();
  ViberAccount _account = const ViberAccount();
  List<ViberChat> _chats = const [];
  List<ViberContact> _contacts = const [];
  String? _selectedChatId;
  List<ViberMessage> _messages = const [];
  List<ViberMember> _members = const [];
  final Map<String, ViberContact> _contactsByKey = {};
  final Map<String, String> _typingByChat = {};
  final Set<String> _requestedUserDetails = {};
  final Set<String> _requestedMediaDownloads = {};
  final Set<String> _failedMediaDownloads = {};
  bool _needsMetadataResync = false;

  ViberSyncState _syncState = const ViberSyncState();
  String _searchQuery = '';
  String? _statusError;
  bool _hasMoreMessages = true;
  bool _loadingMoreMessages = false;
  String? _coreLibraryPath;
  String? _dataDirPath;

  // Appearance & privacy preferences
  ThemeMode _themeMode = ThemeMode.system;
  bool _useDynamicColor = false;
  Locale? _localeOverride;
  bool _hideOwnPhone = false;
  bool _hideOthersPhones = false;

  ViberSessionPhase get phase => _phase;
  ViberQrState get qrState => _qrState;
  ViberAccount get account => _account;
  List<ViberChat> get chats => _chats;
  List<ViberContact> get contacts => _contacts;
  String? get selectedChatId => _selectedChatId;
  List<ViberMessage> get messages => _messages;
  List<ViberMember> get members => _members;
  ViberSyncState get syncState => _syncState;
  String get searchQuery => _searchQuery;
  String? get statusError => _statusError;
  bool get hasMoreMessages => _hasMoreMessages;
  bool get loadingMoreMessages => _loadingMoreMessages;
  bool get coreLoaded => _ffi != null;
  bool get needsMetadataResync => _needsMetadataResync;
  String? get coreLibraryPath => _coreLibraryPath;
  String? get dataDirPath => _dataDirPath;

  ThemeMode get themeMode => _themeMode;
  bool get useDynamicColor => _useDynamicColor;
  Locale? get localeOverride => _localeOverride;
  bool get hideOwnPhone => _hideOwnPhone;
  bool get hideOthersPhones => _hideOthersPhones;

  List<ViberChat> get filteredChats => _filterChatList(
        _chats.where((c) => !c.isBusiness).toList(),
      );

  List<ViberChat> get businessChats =>
      _chats.where((c) => c.isBusiness).toList();

  List<ViberChat> get filteredBusinessChats => _filterChatList(businessChats);

  ViberChat? get myNotesChat {
    for (final c in _chats) {
      if (c.isMyNotes) return c;
    }
    return null;
  }

  List<ViberChat> _filterChatList(List<ViberChat> source) {
    final q = _searchQuery.trim().toLowerCase();
    if (q.isEmpty) return source;
    return source.where((c) {
      return c.name.toLowerCase().contains(q) ||
          c.peerNumber.toLowerCase().contains(q) ||
          c.lastMessage.toLowerCase().contains(q);
    }).toList();
  }

  List<ViberContact> get filteredContacts {
    final q = _searchQuery.trim().toLowerCase();
    if (q.isEmpty) return _contacts;
    return _contacts.where((c) {
      return c.name.toLowerCase().contains(q) ||
          c.phoneNumber.toLowerCase().contains(q);
    }).toList();
  }

  ViberChat? get selectedChat {
    if (_selectedChatId == null) return null;
    for (final c in _chats) {
      if (c.id == _selectedChatId) return c;
    }
    if (_selectedChatId!.startsWith('peer:')) {
      final phone = _selectedChatId!.substring(5);
      final name = _resolveName(phone, '');
      return ViberChat(
        id: _selectedChatId!,
        name: name,
        peerNumber: phone,
        isGroup: false,
      );
    }
    return null;
  }

  String? typingSenderFor(String chatId) => _typingByChat[chatId];

  void setThemeMode(ThemeMode mode) {
    _themeMode = mode;
    notifyListeners();
  }

  void setUseDynamicColor(bool value) {
    _useDynamicColor = value;
    notifyListeners();
  }

  void setLocaleOverride(Locale? locale) {
    _localeOverride = locale;
    notifyListeners();
  }

  void setHideOwnPhone(bool value) {
    if (_hideOwnPhone == value) return;
    _hideOwnPhone = value;
    _saveUiPrefs();
    notifyListeners();
  }

  void setHideOthersPhones(bool value) {
    if (_hideOthersPhones == value) return;
    _hideOthersPhones = value;
    _saveUiPrefs();
    notifyListeners();
  }

  void _loadUiPrefs() {
    final dir = _dataDirPath;
    if (dir == null || dir.isEmpty) return;
    try {
      final file = File(p.join(dir, 'ui_prefs.json'));
      if (!file.existsSync()) return;
      final decoded = jsonDecode(file.readAsStringSync());
      if (decoded is Map<String, dynamic>) {
        _hideOwnPhone = decoded['hide_own_phone'] == true;
        _hideOthersPhones = decoded['hide_others_phones'] == true;
      }
    } catch (_) {}
  }

  void _saveUiPrefs() {
    final dir = _dataDirPath;
    if (dir == null || dir.isEmpty) return;
    try {
      final file = File(p.join(dir, 'ui_prefs.json'));
      file.writeAsStringSync(
        jsonEncode({
          'hide_own_phone': _hideOwnPhone,
          'hide_others_phones': _hideOthersPhones,
        }),
      );
    } catch (_) {}
  }

  Future<void> initialize() async {
    _statusError = null;
    _phase = ViberSessionPhase.startingEngine;
    notifyListeners();

    try {
      final ffi = _ffi ?? VitterCoreFfi.open();
      _ffi = ffi;
      _coreLibraryPath = ffi.libraryPath;

      final appSupport = await getApplicationSupportDirectory();
      final dataDir = p.join(appSupport.path, 'vitter');
      await Directory(dataDir).create(recursive: true);
      _dataDirPath = dataDir;
      _loadUiPrefs();

      final rc = ffi.init(dataDir);
      if (rc != 0) {
        _statusError = 'vitter_init failed (code $rc)';
        _phase = ViberSessionPhase.loginError;
        _qrState = ViberQrState(
          errorTitle: 'Core init error',
          errorMessage: _statusError!,
        );
        notifyListeners();
        return;
      }

      _syncStatusFromCore();
      _reloadContacts();
      _reloadChats();

      final status = ffi.getStatus();
      final state = status?['state'] as String? ?? 'logged_out';
      if (state == 'logged_out') {
        ffi.startQrLogin();
      }

      _startEventLoop();
      notifyListeners();
    } catch (e) {
      _statusError = '$e';
      _phase = ViberSessionPhase.loginError;
      _qrState = ViberQrState(
        errorTitle: 'vitter_core unavailable',
        errorMessage: '$e',
      );
      notifyListeners();
    }
  }

  void _startEventLoop() {
    _eventTimer?.cancel();
    _eventTimer = Timer.periodic(
      const Duration(milliseconds: 100),
      (_) => _drainEvents(),
    );
  }

  void _drainEvents() {
    final ffi = _ffi;
    if (ffi == null || _disposed) return;

    var changed = false;
    var needStatus = false;
    var needContacts = false;
    var needChats = false;
    var needParticipants = false;
    var needMessages = false;

    // Drain up to 128 queued events and coalesce all SQLite reloads to AT MOST ONCE per tick
    for (var i = 0; i < 128; i++) {
      final ev = ffi.pollEvent();
      if (ev == null) break;
      changed = true;
      final type = ev['type'] as String? ?? '';
      switch (type) {
        case 'state_changed':
          needStatus = true;
          needContacts = true;
          needChats = true;
          needParticipants = true;
          needMessages = true;
          break;

        case 'qr_ready':
          final uri = ev['qr_uri'] as String? ?? '';
          final ttl = (ev['ttl_seconds'] as num?)?.toInt() ?? 300;
          _phase = ViberSessionPhase.loginQr;
          _qrState = ViberQrState(
            qrCodeUrl: uri,
            expired: false,
            connectedToSn: true,
          );
          _qrExpiryTimer?.cancel();
          _qrExpiryTimer = Timer(Duration(seconds: ttl.clamp(30, 900)), () {
            if (_disposed || _phase != ViberSessionPhase.loginQr) return;
            _qrState = ViberQrState(
              qrCodeUrl: _qrState.qrCodeUrl,
              expired: true,
              connectedToSn: _qrState.connectedToSn,
            );
            notifyListeners();
          });
          break;

        case 'sync_progress':
          final pct = (ev['percent'] as num?)?.toInt() ?? 0;
          final stage = ev['stage'] as String? ?? '';
          _syncState = ViberSyncState(
            active: pct < 100,
            progress: (pct / 100.0).clamp(0.0, 1.0),
            stage: stage,
          );
          _syncSafetyTimer?.cancel();
          if (pct < 100) {
            final timeout = pct >= 30
                ? const Duration(minutes: 3)
                : const Duration(seconds: 12);
            _syncSafetyTimer = Timer(timeout, () {
              if (_disposed || !_syncState.active) return;
              _syncState = const ViberSyncState(active: false, progress: 1.0);
              _reloadContacts();
              _reloadChats();
              if (_selectedChatId != null) {
                _reloadMessages(_selectedChatId!);
              }
              notifyListeners();
            });
          } else {
            needStatus = true;
            needContacts = true;
            needChats = true;
            needMessages = true;
          }
          break;

        case 'chats_updated':
          needContacts = true;
          needChats = true;
          needParticipants = true;
          needMessages = true;
          break;

        case 'messages_updated':
          final cid = ev['chat_id'] as String? ?? '';
          needChats = true;
          if (cid.isNotEmpty && cid == _selectedChatId) {
            needMessages = true;
          }
          break;

        case 'participants_updated':
          final cid = ev['chat_id'] as String? ?? '';
          needContacts = true;
          if (cid.isNotEmpty && cid == _selectedChatId) {
            needParticipants = true;
            needMessages = true;
          }
          break;

        case 'typing':
          final cid = ev['chat_id'] as String? ?? '';
          final sender = ev['sender'] as String? ?? '';
          final active = ev['active'] == true;
          if (cid.isNotEmpty) {
            _typingClearTimers[cid]?.cancel();
            if (active && sender.isNotEmpty) {
              _typingByChat[cid] = sender;
              _typingClearTimers[cid] = Timer(const Duration(seconds: 6), () {
                if (_disposed) return;
                _typingByChat.remove(cid);
                notifyListeners();
              });
            } else {
              _typingByChat.remove(cid);
            }
          }
          break;

        case 'media_downloaded':
          final dlId = ev['download_id'] as String? ?? '';
          if (dlId.isNotEmpty) {
            _requestedMediaDownloads.remove(dlId);
            _failedMediaDownloads.remove(dlId);
          }
          needChats = true;
          needMessages = true;
          break;

        case 'media_download_failed':
          final dlId = ev['download_id'] as String? ?? '';
          if (dlId.isNotEmpty) {
            _requestedMediaDownloads.remove(dlId);
            _failedMediaDownloads.add(dlId);
          }
          break;

        case 'error':
          _statusError = ev['message'] as String? ?? '';
          break;
      }
    }

    if (!changed || _disposed) return;

    if (needStatus) _syncStatusFromCore();
    if (_phase == ViberSessionPhase.authenticated) {
      if (needContacts) _reloadContacts();
      if (needChats) _reloadChats();
      final cid = _selectedChatId;
      if (cid != null) {
        if (needParticipants) _reloadParticipants(cid);
        if (needMessages) _reloadMessages(cid);
      }
    }
    notifyListeners();
  }

  void _syncStatusFromCore() {
    final ffi = _ffi;
    if (ffi == null) return;
    final status = ffi.getStatus();
    if (status == null) return;

    final state = status['state'] as String? ?? 'logged_out';
    final connected = status['connected'] == true;
    final activated = status['activated'] == true;
    final phone = status['phone_number'] as String? ?? '';
    final memberId = status['member_id'] as String? ?? '';
    final displayName = status['display_name'] as String? ?? '';
    final qrUri = status['qr_uri'] as String? ?? '';
    final lastError = status['last_error'] as String? ?? '';
    _needsMetadataResync = status['needs_metadata_resync'] == true;

    _account = ViberAccount(
      contactId: memberId,
      phone: phone,
      displayName: displayName.isNotEmpty ? displayName : phone,
      connected: connected,
    );

    if (lastError.isNotEmpty) {
      _statusError = lastError;
    }

    switch (state) {
      case 'ready':
      case 'reconnecting':
        _phase = ViberSessionPhase.authenticated;
        break;
      case 'connecting':
        _phase = activated
            ? ViberSessionPhase.authenticated
            : ViberSessionPhase.startingEngine;
        break;
      case 'activating':
        _phase = ViberSessionPhase.loginActivating;
        break;
      case 'waiting_qr_scan':
        _phase = ViberSessionPhase.loginQr;
        _qrState = ViberQrState(
          qrCodeUrl: qrUri.isNotEmpty ? qrUri : _qrState.qrCodeUrl,
          expired: _qrState.expired,
          connectedToSn: connected,
        );
        break;
      case 'starting_qr':
      case 'logged_out':
        _phase = ViberSessionPhase.loginQr;
        _qrState = ViberQrState(
          qrCodeUrl: qrUri,
          expired: false,
          connectedToSn: connected,
        );
        break;
      case 'error':
        if (activated) {
          _phase = ViberSessionPhase.authenticated;
        } else {
          _phase = ViberSessionPhase.loginError;
          _qrState = ViberQrState(
            errorTitle: 'Connection error',
            errorMessage: lastError,
          );
        }
        break;
      case 'disconnected':
        _phase = activated
            ? ViberSessionPhase.authenticated
            : ViberSessionPhase.loginQr;
        break;
    }
  }

  void _reloadContacts() {
    final ffi = _ffi;
    if (ffi == null) return;
    final raw = ffi.getContacts();
    _contactsByKey.clear();
    final list = <ViberContact>[];
    var avQueued = 0;
    for (final c in raw) {
      final contact = ViberContact(
        id: c['id'] as String? ?? '',
        phoneNumber: c['phone_number'] as String? ?? '',
        memberId: c['member_id'] as String? ?? '',
        name: (c['name'] as String? ?? '').trim(),
        avatarDownloadId: c['avatar_download_id'] as String? ?? '',
        avatarPath: c['avatar_local_path'] as String? ?? '',
      );
      if (contact.id.isNotEmpty) _contactsByKey[contact.id] = contact;
      if (contact.phoneNumber.isNotEmpty) {
        _contactsByKey[contact.phoneNumber] = contact;
      }
      if (contact.memberId.isNotEmpty) {
        _contactsByKey[contact.memberId] = contact;
      }
      final hasReadableName =
          contact.name.isNotEmpty && !contact.name.endsWith('=');
      final hasReadablePhone = _looksLikePhone(contact.phoneNumber);
      if (hasReadableName || hasReadablePhone) {
        list.add(contact);
        if (contact.avatarDownloadId.isNotEmpty &&
            contact.avatarPath.isEmpty &&
            avQueued < 16 &&
            !_requestedMediaDownloads.contains(contact.avatarDownloadId) &&
            !_failedMediaDownloads.contains(contact.avatarDownloadId)) {
          _requestedMediaDownloads.add(contact.avatarDownloadId);
          avQueued++;
          ffi.downloadMedia(contact.avatarDownloadId, isPhoto: true);
        }
      }
    }
    list.sort((a, b) {
      final na = a.name.isNotEmpty ? a.name : a.phoneNumber;
      final nb = b.name.isNotEmpty ? b.name : b.phoneNumber;
      return na.toLowerCase().compareTo(nb.toLowerCase());
    });
    _contacts = list;
  }

  String _resolveName(String id, String fallbackName, {String? chatFallback}) {
    final cleanFallback = fallbackName.trim();
    if (cleanFallback.isNotEmpty &&
        cleanFallback.toLowerCase() != 'unknown') {
      return cleanFallback;
    }
    final byId = _contactsByKey[id];
    if (byId != null && byId.name.isNotEmpty) {
      return byId.name;
    }
    for (final m in _members) {
      if ((m.contactId == id || m.phone == id) &&
          m.name.isNotEmpty &&
          m.name != id) {
        return m.name;
      }
    }
    if (chatFallback != null && chatFallback.trim().isNotEmpty) {
      return chatFallback.trim();
    }
    return id.isNotEmpty ? id : 'Viber user';
  }

  void _reloadChats() {
    final ffi = _ffi;
    if (ffi == null) return;
    final raw = ffi.getChats();
    final unresolvedIds = <String>[];
    var avatarRequestsQueued = 0;

    _chats = raw.map((c) {
      final id = c['id'] as String? ?? '';
      final isGroup = c['is_group'] == true;
      final groupId = (c['group_id'] as num?)?.toInt() ?? 0;
      final peerNumber = c['peer_number'] as String? ?? '';
      final chatType = (c['chat_type'] as num?)?.toInt() ?? (isGroup ? 1 : 0);
      final rawName = (c['name'] as String? ?? '').trim();
      final resolvedName = chatType == 4
          ? 'My Notes'
          : isGroup
              ? (rawName.isNotEmpty ? rawName : 'Group #$groupId')
              : _resolveName(peerNumber, rawName);

      if (!isGroup &&
          chatType == 0 &&
          peerNumber.isNotEmpty &&
          (rawName.isEmpty || rawName == peerNumber) &&
          !_requestedUserDetails.contains(peerNumber)) {
        unresolvedIds.add(peerNumber);
      }

      final avatarDlId = c['avatar_download_id'] as String? ?? '';
      final avatarPath = c['avatar_local_path'] as String? ?? '';
      if (avatarDlId.isNotEmpty &&
          avatarPath.isEmpty &&
          avatarRequestsQueued < 24 &&
          !_requestedMediaDownloads.contains(avatarDlId) &&
          !_failedMediaDownloads.contains(avatarDlId)) {
        _requestedMediaDownloads.add(avatarDlId);
        avatarRequestsQueued++;
        ffi.downloadMedia(avatarDlId, isPhoto: true);
      }

      final lastText = (c['last_message_text'] as String? ?? '').trim();
      final lastSenderRaw = (c['last_message_sender'] as String? ?? '').trim();
      final lastSender = lastSenderRaw.isNotEmpty
          ? _resolveName(lastSenderRaw, lastSenderRaw)
          : '';
      final preview = (isGroup && lastSender.isNotEmpty && lastText.isNotEmpty)
          ? '$lastSender: $lastText'
          : lastText;
      final lastTime = (c['last_message_time'] as num?)?.toInt() ?? 0;

      return ViberChat(
        id: id,
        name: resolvedName,
        groupId: groupId,
        peerNumber: peerNumber,
        lastMessage: preview,
        lastMessageSender: lastSender,
        lastMessageTime: lastTime,
        timestamp: _formatTimestamp(lastTime),
        unreadCount: (c['unread_count'] as num?)?.toInt() ?? 0,
        avatarDownloadId: avatarDlId,
        avatarPath: avatarPath,
        isMuted: c['is_muted'] == true,
        isPinned: c['is_pinned'] == true,
        isGroup: isGroup,
        memberCount: (c['member_count'] as num?)?.toInt() ?? 0,
        chatType: chatType,
      );
    }).toList();

    _requestMissingDetails(unresolvedIds);
  }

  void _reloadParticipants(String chatId) {
    final ffi = _ffi;
    if (ffi == null) return;
    final raw = ffi.getParticipants(chatId);
    final unresolvedPhones = <String>[];

    _members = raw.map((m) {
      final mid = m['member_id'] as String? ?? '';
      final phone = m['phone_number'] as String? ?? '';
      final rawName = (m['name'] as String? ?? '').trim();
      final key = phone.isNotEmpty ? phone : mid;
      final resolvedName = _resolveName(key, rawName);
      if (phone.isNotEmpty &&
          (rawName.isEmpty || rawName == phone) &&
          !_requestedUserDetails.contains(phone)) {
        unresolvedPhones.add(phone);
      }
      final role = (m['role'] as num?)?.toInt() ?? 0;
      final avDlId = m['avatar_download_id'] as String? ?? '';
      final avPath = m['avatar_local_path'] as String? ?? '';
      if (avDlId.isNotEmpty &&
          avPath.isEmpty &&
          !_requestedMediaDownloads.contains(avDlId) &&
          !_failedMediaDownloads.contains(avDlId)) {
        _requestedMediaDownloads.add(avDlId);
        ffi.downloadMedia(avDlId, isPhoto: true);
      }
      return ViberMember(
        contactId: mid.isNotEmpty ? mid : phone,
        name: resolvedName,
        phone: phone,
        avatarDownloadId: avDlId,
        avatarPath: avPath,
        isAdmin: role >= 2,
      );
    }).toList();

    _requestMissingDetails(unresolvedPhones);
  }

  void _reloadMessages(String chatId) {
    final ffi = _ffi;
    if (ffi == null) return;
    final raw = ffi.getMessages(chatId, limit: 80, beforeTimestamp: 0);
    _messages = _parseMessages(raw);
    _hasMoreMessages = raw.length >= 80;
  }

  List<ViberMessage> _parseMessages(List<Map<String, dynamic>> raw) {
    final chat = selectedChat;
    final unresolvedPhones = <String>[];

    final parsed = raw.map((m) {
      final token = (m['token'] as num?)?.toInt() ?? 0;
      final seq = (m['seq'] as num?)?.toInt() ?? 0;
      final senderId = m['sender_id'] as String? ?? '';
      final rawSenderName = (m['sender_name'] as String? ?? '').trim();
      final isOutgoing = m['is_outgoing'] == true;
      final mediaType = (m['media_type'] as num?)?.toInt() ?? 0;
      final downloadId = m['download_id'] as String? ?? '';
      final bucket = m['bucket'] as String? ?? '';
      final localPath = m['local_path'] as String? ?? '';
      final thumbPath = m['thumb_path'] as String? ?? '';
      final msgInfo = m['msg_info'] as String? ?? '';
      final lat = (m['lat'] as num?)?.toInt() ?? 0;
      final lon = (m['lon'] as num?)?.toInt() ?? 0;
      final duration = (m['duration'] as num?)?.toInt() ?? 0;
      final ts = (m['timestamp'] as num?)?.toInt() ?? 0;

      String senderName = '';
      if (!isOutgoing) {
        senderName = _resolveName(
          senderId,
          rawSenderName,
          chatFallback: (chat != null && !chat.isGroup) ? chat.name : null,
        );
        if (senderId.isNotEmpty &&
            (rawSenderName.isEmpty ||
                rawSenderName == senderId ||
                rawSenderName.toLowerCase() == 'unknown') &&
            !_requestedUserDetails.contains(senderId)) {
          unresolvedPhones.add(senderId);
        }
      }

      // Auto-download photos when a chat is opened; skip already-failed/expired downloads so UI never blinks.
      if (mediaType == 1 &&
          downloadId.isNotEmpty &&
          localPath.isEmpty &&
          !_requestedMediaDownloads.contains(downloadId) &&
          !_failedMediaDownloads.contains(downloadId)) {
        _requestedMediaDownloads.add(downloadId);
        _ffi?.downloadMedia(
          downloadId,
          bucket: bucket,
          isPhoto: true,
        );
      }

      var body = (m['body'] as String? ?? '').trim();
      if (body.isEmpty && downloadId.isNotEmpty) {
        body = mediaType == 1 ? '[Photo]' : '[Media]';
      }

      return ViberMessage(
        id: token != 0 ? '$token' : 'seq_$seq',
        text: body,
        senderId: senderId,
        senderName: senderName,
        rawTimestamp: ts,
        timestamp: _formatMessageTime(ts),
        isOutgoing: isOutgoing,
        mediaType: mediaType,
        downloadId: downloadId,
        bucket: bucket,
        mediaPath: localPath,
        thumbPath: thumbPath,
        msgInfo: msgInfo,
        lat: lat,
        lon: lon,
        duration: duration,
        status: (m['status'] as num?)?.toInt() ?? 0,
      );
    }).toList();

    _requestMissingDetails(unresolvedPhones);
    return parsed;
  }

  bool isMediaDownloading(String downloadId) =>
      downloadId.isNotEmpty && _requestedMediaDownloads.contains(downloadId);

  bool isMediaFailed(String downloadId) =>
      downloadId.isNotEmpty && _failedMediaDownloads.contains(downloadId);

  void ensureMediaDownloaded(ViberMessage msg) {
    if (msg.downloadId.isEmpty) return;
    if (msg.mediaPath.isNotEmpty && File(msg.mediaPath).existsSync()) return;
    if (_requestedMediaDownloads.contains(msg.downloadId)) return;
    if (_failedMediaDownloads.contains(msg.downloadId)) return;
    _requestedMediaDownloads.add(msg.downloadId);
    _ffi?.downloadMedia(
      msg.downloadId,
      bucket: msg.bucket,
      isPhoto: msg.mediaType == 1,
    );
  }

  void requestMediaDownload(ViberMessage msg) {
    if (msg.downloadId.isEmpty) return;
    _failedMediaDownloads.remove(msg.downloadId);
    _requestedMediaDownloads.add(msg.downloadId);
    _ffi?.downloadMedia(
      msg.downloadId,
      bucket: msg.bucket,
      isPhoto: msg.mediaType == 1,
    );
    notifyListeners();
  }

  Future<void> openLocalFile(String localPath) async {
    if (localPath.isEmpty || !File(localPath).existsSync()) return;
    if (Platform.isWindows) {
      await Process.run('explorer.exe', [localPath]);
    } else if (Platform.isMacOS) {
      await Process.run('open', [localPath]);
    } else {
      await Process.run('xdg-open', [localPath]);
    }
  }

  Future<void> openExternalUrl(String url) async {
    final trimmed = url.trim();
    if (!trimmed.startsWith('http://') && !trimmed.startsWith('https://')) {
      return;
    }
    if (Platform.isWindows) {
      await Process.run('rundll32', ['url.dll,FileProtocolHandler', trimmed]);
    } else if (Platform.isMacOS) {
      await Process.run('open', [trimmed]);
    } else {
      await Process.run('xdg-open', [trimmed]);
    }
  }

  Future<void> openMapLocation(double lat, double lon) async {
    final url =
        'https://www.openstreetmap.org/?mlat=${lat.toStringAsFixed(6)}&mlon=${lon.toStringAsFixed(6)}#map=15/${lat.toStringAsFixed(6)}/${lon.toStringAsFixed(6)}';
    await openExternalUrl(url);
  }

  List<ViberMessage> loadChatMedia(String chatId, {String kind = 'media'}) {
    final ffi = _ffi;
    if (ffi == null) return const [];
    final raw = ffi.getChatMedia(chatId, kind: kind, limit: 120);
    return _parseMessages(raw);
  }

  List<ViberMessage> searchInChat(String chatId, String query) {
    final ffi = _ffi;
    if (ffi == null || query.trim().isEmpty) return const [];
    final raw = ffi.searchMessages(chatId, query.trim(), limit: 80);
    return _parseMessages(raw);
  }

  void toggleChatMuted(ViberChat chat) {
    final ffi = _ffi;
    if (ffi == null) return;
    ffi.setChatMuted(chat.id, !chat.isMuted);
    _reloadChats();
    notifyListeners();
  }

  void toggleChatPinned(ViberChat chat) {
    final ffi = _ffi;
    if (ffi == null) return;
    ffi.setChatPinned(chat.id, !chat.isPinned);
    _reloadChats();
    notifyListeners();
  }

  ViberContact? lookupContact(String idOrPhone) => _contactsByKey[idOrPhone];

  static bool _looksLikePhone(String id) {
    final bare = id.startsWith('+') ? id.substring(1) : id;
    return bare.length >= 6 &&
        bare.length <= 16 &&
        RegExp(r'^\d+$').hasMatch(bare);
  }

  void _requestMissingDetails(List<String> ids) {
    final ffi = _ffi;
    if (ffi == null || ids.isEmpty) return;
    final phones = <String>[];
    final mids = <String>[];
    for (final id in ids) {
      if (!_requestedUserDetails.add(id)) continue;
      if (_looksLikePhone(id)) {
        if (phones.length < 25) phones.add(id);
      } else if (id.endsWith('=') || id.contains('/') || id.contains('+')) {
        if (mids.length < 25) mids.add(id);
      }
    }
    if (phones.isNotEmpty) {
      ffi.requestUsersDetails(phones, inputType: 0);
    }
    if (mids.isNotEmpty) {
      ffi.requestUsersDetails(mids, inputType: 1);
    }
  }

  static String _formatTimestamp(int rawTs) {
    if (rawTs <= 0) return '';
    final ms = rawTs > 100000000000 ? rawTs : rawTs * 1000;
    final dt = DateTime.fromMillisecondsSinceEpoch(ms).toLocal();
    final now = DateTime.now();
    final hh = dt.hour.toString().padLeft(2, '0');
    final mm = dt.minute.toString().padLeft(2, '0');
    if (dt.year == now.year && dt.month == now.month && dt.day == now.day) {
      return '$hh:$mm';
    }
    final dd = dt.day.toString().padLeft(2, '0');
    final mo = dt.month.toString().padLeft(2, '0');
    return '$dd.$mo';
  }

  static String _formatMessageTime(int rawTs) {
    if (rawTs <= 0) return '';
    final ms = rawTs > 100000000000 ? rawTs : rawTs * 1000;
    final dt = DateTime.fromMillisecondsSinceEpoch(ms).toLocal();
    final hh = dt.hour.toString().padLeft(2, '0');
    final mm = dt.minute.toString().padLeft(2, '0');
    return '$hh:$mm';
  }

  // ---- Actions ----

  Future<void> refreshQr() async {
    _statusError = null;
    _qrState = const ViberQrState();
    _phase = ViberSessionPhase.loginQr;
    notifyListeners();
    _ffi?.startQrLogin();
  }

  Future<void> dismissLoginError() async {
    await refreshQr();
  }

  Future<void> openContactChat(ViberContact contact) async {
    final peer = contact.phoneNumber.isNotEmpty
        ? contact.phoneNumber
        : contact.id;
    if (peer.isEmpty) return;
    await openChat('peer:$peer');
  }

  Future<void> openChat(String chatId) async {
    _selectedChatId = chatId;
    _hasMoreMessages = true;
    _loadingMoreMessages = false;

    final ffi = _ffi;
    if (ffi != null) {
      ffi.markChatRead(chatId);
      _reloadParticipants(chatId);
      _reloadMessages(chatId);
      _reloadChats();

      final chat = selectedChat;
      if (chat != null && chat.isGroup && chat.groupId > 0) {
        ffi.requestGroupInfo(chat.groupId);
      }
    }
    notifyListeners();
  }

  Future<void> sendMessage(String text) async {
    final trimmed = text.trim();
    final chatId = _selectedChatId;
    final ffi = _ffi;
    if (trimmed.isEmpty || chatId == null || ffi == null) return;

    if (_typingActive) {
      _typingActive = false;
      _typingStopTimer?.cancel();
      ffi.sendTyping(chatId, false);
    }

    ffi.sendMessage(chatId, trimmed);
    _reloadMessages(chatId);
    _reloadChats();
    notifyListeners();
  }

  void notifyTyping() {
    final chatId = _selectedChatId;
    final ffi = _ffi;
    if (chatId == null || ffi == null) return;
    if (!_typingActive) {
      _typingActive = true;
      ffi.sendTyping(chatId, true);
    }
    _typingStopTimer?.cancel();
    _typingStopTimer = Timer(const Duration(seconds: 4), () {
      if (_disposed || !_typingActive) return;
      _typingActive = false;
      _ffi?.sendTyping(chatId, false);
    });
  }

  Future<void> loadMoreMessages() async {
    final chatId = _selectedChatId;
    final ffi = _ffi;
    if (chatId == null || ffi == null || _loadingMoreMessages) return;

    _loadingMoreMessages = true;
    notifyListeners();

    try {
      final oldestTs = _messages.isNotEmpty ? _messages.first.rawTimestamp : 0;
      if (oldestTs <= 0) {
        _hasMoreMessages = false;
        return;
      }
      final olderRaw = ffi.getMessages(
        chatId,
        limit: 80,
        beforeTimestamp: oldestTs,
      );
      if (olderRaw.isEmpty) {
        _hasMoreMessages = false;
        return;
      }
      final older = _parseMessages(olderRaw);
      final existingIds = _messages.map((m) => m.id).toSet();
      final uniqueOlder = older.where((m) => !existingIds.contains(m.id)).toList();
      if (uniqueOlder.isEmpty) {
        _hasMoreMessages = false;
      } else {
        _messages = [...uniqueOlder, ..._messages];
        _hasMoreMessages = olderRaw.length >= 80;
      }
    } finally {
      _loadingMoreMessages = false;
      notifyListeners();
    }
  }

  Future<void> markAllChatsRead() async {
    final ffi = _ffi;
    if (ffi == null) return;
    for (final c in _chats) {
      if (c.unreadCount > 0) {
        ffi.markChatRead(c.id);
      }
    }
    _reloadChats();
    notifyListeners();
  }

  void searchChats(String query) {
    _searchQuery = query;
    notifyListeners();
  }

  Future<void> startHistorySync() async {
    final ffi = _ffi;
    if (ffi == null) return;
    _syncState = const ViberSyncState(
      active: true,
      progress: 0.1,
      stage: 'Syncing…',
    );
    _syncSafetyTimer?.cancel();
    _syncSafetyTimer = Timer(const Duration(seconds: 8), () {
      if (_disposed || !_syncState.active) return;
      _syncState = const ViberSyncState(active: false, progress: 1.0);
      _reloadContacts();
      _reloadChats();
      notifyListeners();
    });
    notifyListeners();
    ffi.syncAll();
  }

  Future<void> deactivateViber() async {
    final ffi = _ffi;
    if (ffi == null) return;
    ffi.logout();
    _selectedChatId = null;
    _chats = const [];
    _messages = const [];
    _members = const [];
    _contactsByKey.clear();
    _requestedUserDetails.clear();
    _requestedMediaDownloads.clear();
    _phase = ViberSessionPhase.loginQr;
    _qrState = const ViberQrState();
    notifyListeners();
    ffi.startQrLogin();
  }

  @override
  void dispose() {
    _disposed = true;
    _eventTimer?.cancel();
    _qrExpiryTimer?.cancel();
    _typingStopTimer?.cancel();
    _syncSafetyTimer?.cancel();
    for (final t in _typingClearTimers.values) {
      t.cancel();
    }
    _typingClearTimers.clear();
    _ffi?.shutdown();
    super.dispose();
  }
}
