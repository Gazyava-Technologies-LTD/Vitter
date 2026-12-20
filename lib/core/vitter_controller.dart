import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:material_ui/material_ui.dart';
import 'package:path/path.dart' as p;
import 'package:path_provider/path_provider.dart';

import 'file_cache.dart';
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
  Timer? _onlinePollTimer;
  DateTime? _lastBatchOnlineFetchAt;
  bool _initialOnlineFetched = false;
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
  bool _statusErrorFromConnection = false;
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
  bool _deleteWithoutTrace = true;
  bool _keepDeletedMessages = true;
  bool _keepEditHistory = true;
  bool _hideTypingStatus = false;
  bool _hideReadReceipts = false;
  String _viberPlusIconId = 'classic';
  bool _showPlusBadge = true;
  bool _autoDownloadPhotos = true;
  bool _autoDownloadVideos = false;
  bool _notificationsEnabled = true;
  bool _notificationSound = true;
  bool _minimizeToTray = true;
  bool _unreadOnly = false;
  bool _showArchived = false;
  bool _showChatWallpaper = true;
  bool _hideCompletedNotes = false;
  final Map<String, String> _draftsByChat = {};
  final Map<String, ViberOnlineStatus> _onlineByPhone = {};
  final Map<String, DateTime> _chatMetaFetchedAt = {};
  void Function(
    String chatId,
    String senderName,
    String preview,
    String avatarPath,
  )? onIncomingNotification;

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
  bool get deleteWithoutTrace => _deleteWithoutTrace;
  bool get keepDeletedMessages => _keepDeletedMessages;
  bool get keepEditHistory => _keepEditHistory;
  bool get hideTypingStatus => _hideTypingStatus;
  bool get hideReadReceipts => _hideReadReceipts;
  String get viberPlusIconId => _viberPlusIconId;
  bool get showPlusBadge => _showPlusBadge;
  bool get autoDownloadPhotos => _autoDownloadPhotos;
  bool get autoDownloadVideos => _autoDownloadVideos;
  bool get notificationsEnabled => _notificationsEnabled;
  bool get notificationSound => _notificationSound;
  bool get minimizeToTray => _minimizeToTray;
  bool get unreadOnly => _unreadOnly;
  bool get showArchived => _showArchived;
  bool get showChatWallpaper => _showChatWallpaper;
  bool get hideCompletedNotes => _hideCompletedNotes;

  int get totalUnreadChatsCount =>
      _chats.where((c) => !c.isArchived && c.unreadCount > 0).length;

  int get archivedCount => _chats.where((c) => c.isArchived).length;

  List<ViberChat> get filteredChats => _filterChatList(
        _chats
            .where((c) => !c.isBusiness && (c.isArchived == _showArchived))
            .toList(),
      );

  List<ViberChat> get businessChats =>
      _chats.where((c) => c.isBusiness && !c.isArchived).toList();

  List<ViberChat> get filteredBusinessChats => _filterChatList(businessChats);

  ViberOnlineStatus? onlineStatusFor(String phoneOrId) {
    if (phoneOrId.isEmpty) return null;
    final clean =
        phoneOrId.startsWith('+') ? phoneOrId.substring(1) : phoneOrId;
    final direct = _onlineByPhone[phoneOrId] ??
        _onlineByPhone['+$clean'] ??
        _onlineByPhone[clean];
    if (direct != null) return direct;

    final contact = lookupContact(phoneOrId);
    if (contact != null) {
      if (contact.phoneNumber.isNotEmpty) {
        final cClean = contact.phoneNumber.startsWith('+')
            ? contact.phoneNumber.substring(1)
            : contact.phoneNumber;
        final byPhone = _onlineByPhone[contact.phoneNumber] ??
            _onlineByPhone['+$cClean'] ??
            _onlineByPhone[cClean];
        if (byPhone != null) return byPhone;
      }
      if (contact.memberId.isNotEmpty) {
        final byMid = _onlineByPhone[contact.memberId];
        if (byMid != null) return byMid;
      }
    }
    return null;
  }

  /// Requests online / last-seen status in batches from Viber SN (`OP 158 -> OP 159`)
  /// for the active direct chat, top direct chats, and optionally contacts.
  void refreshOnlineStatuses({
    List<String>? extraPhones,
    bool includeContacts = false,
    bool force = false,
  }) {
    final ffi = _ffi;
    if (ffi == null ||
        _disposed ||
        _phase != ViberSessionPhase.authenticated ||
        !_account.connected) {
      return;
    }
    final now = DateTime.now();
    if (!force &&
        extraPhones == null &&
        _lastBatchOnlineFetchAt != null &&
        now.difference(_lastBatchOnlineFetchAt!).inSeconds < 20) {
      return;
    }

    final targets = <String>{};
    void addTarget(String raw) {
      final trimmed = raw.trim();
      if (trimmed.isEmpty) return;
      final contact = lookupContact(trimmed);
      if (contact != null && contact.phoneNumber.isNotEmpty) {
        targets.add(contact.phoneNumber);
      } else {
        targets.add(trimmed);
      }
    }

    if (extraPhones != null) {
      for (final p in extraPhones) {
        addTarget(p);
      }
    }

    final current = selectedChat;
    if (current != null &&
        !current.isGroup &&
        !current.isBusiness &&
        !current.isMyNotes) {
      addTarget(current.peerNumber);
    }

    if (extraPhones == null) {
      _lastBatchOnlineFetchAt = now;
      var chatCount = 0;
      for (final c in _chats) {
        if (c.isGroup || c.isBusiness || c.isMyNotes || c.peerNumber.isEmpty) {
          continue;
        }
        addTarget(c.peerNumber);
        chatCount++;
        if (chatCount >= 30) break;
      }
      if (includeContacts) {
        var contactCount = 0;
        for (final c in _contacts) {
          if (c.phoneNumber.isEmpty) continue;
          addTarget(c.phoneNumber);
          contactCount++;
          if (contactCount >= 40) break;
        }
      }
    }

    if (targets.isEmpty) return;
    final list = targets.toList();
    const chunkSize = 25;
    for (var i = 0; i < list.length; i += chunkSize) {
      final end = (i + chunkSize < list.length) ? i + chunkSize : list.length;
      ffi.command('request_last_online', {
        'phones': list.sublist(i, end),
      });
    }
  }

  void setShowArchived(bool value) {
    if (_showArchived == value) return;
    _showArchived = value;
    notifyListeners();
  }

  ViberChat? get myNotesChat {
    for (final c in _chats) {
      if (c.isMyNotes) return c;
    }
    return null;
  }

  List<ViberChat> _filterChatList(List<ViberChat> source) {
    final q = _searchQuery.trim().toLowerCase();
    return source.where((c) {
      if (_unreadOnly && c.unreadCount <= 0) return false;
      if (q.isEmpty) return true;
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
    if (_themeMode == mode) return;
    _themeMode = mode;
    _saveUiPrefs();
    notifyListeners();
  }

  void setUseDynamicColor(bool value) {
    if (_useDynamicColor == value) return;
    _useDynamicColor = value;
    _saveUiPrefs();
    notifyListeners();
  }

  void setLocaleOverride(Locale? locale) {
    if (_localeOverride?.languageCode == locale?.languageCode) return;
    _localeOverride = locale;
    _saveUiPrefs();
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

  void setDeleteWithoutTrace(bool value) {
    if (_deleteWithoutTrace == value) return;
    _deleteWithoutTrace = value;
    _saveUiPrefs();
    notifyListeners();
  }

  void setKeepDeletedMessages(bool value) {
    if (_keepDeletedMessages == value) return;
    _keepDeletedMessages = value;
    _saveUiPrefs();
    _syncPrivacyPrefsToCore();
    notifyListeners();
  }

  void setKeepEditHistory(bool value) {
    if (_keepEditHistory == value) return;
    _keepEditHistory = value;
    _saveUiPrefs();
    _syncPrivacyPrefsToCore();
    notifyListeners();
  }

  void setHideTypingStatus(bool value) {
    if (_hideTypingStatus == value) return;
    _hideTypingStatus = value;
    _saveUiPrefs();
    _syncPrivacyPrefsToCore();
    notifyListeners();
  }

  void setHideReadReceipts(bool value) {
    if (_hideReadReceipts == value) return;
    _hideReadReceipts = value;
    _saveUiPrefs();
    _syncPrivacyPrefsToCore();
    notifyListeners();
  }

  void setViberPlusIconId(String id) {
    if (_viberPlusIconId == id) return;
    _viberPlusIconId = id;
    _saveUiPrefs();
    notifyListeners();
  }

  void setShowPlusBadge(bool value) {
    if (_showPlusBadge == value) return;
    _showPlusBadge = value;
    _saveUiPrefs();
    notifyListeners();
  }

  void _syncPrivacyPrefsToCore() {
    _ffi?.command('set_privacy_prefs', {
      'keep_deleted': _keepDeletedMessages,
      'keep_edit_history': _keepEditHistory,
      'hide_typing': _hideTypingStatus,
      'hide_read_receipts': _hideReadReceipts,
    });
  }

  void setAutoDownloadPhotos(bool value) {
    if (_autoDownloadPhotos == value) return;
    _autoDownloadPhotos = value;
    _saveUiPrefs();
    notifyListeners();
  }

  void setAutoDownloadVideos(bool value) {
    if (_autoDownloadVideos == value) return;
    _autoDownloadVideos = value;
    _saveUiPrefs();
    notifyListeners();
  }

  void setNotificationsEnabled(bool value) {
    if (_notificationsEnabled == value) return;
    _notificationsEnabled = value;
    _saveUiPrefs();
    notifyListeners();
  }

  void setNotificationSound(bool value) {
    if (_notificationSound == value) return;
    _notificationSound = value;
    _saveUiPrefs();
    notifyListeners();
  }

  void setMinimizeToTray(bool value) {
    if (_minimizeToTray == value) return;
    _minimizeToTray = value;
    _saveUiPrefs();
    notifyListeners();
  }

  void setUnreadOnly(bool value) {
    if (_unreadOnly == value) return;
    _unreadOnly = value;
    _saveUiPrefs();
    notifyListeners();
  }

  void setShowChatWallpaper(bool value) {
    if (_showChatWallpaper == value) return;
    _showChatWallpaper = value;
    _saveUiPrefs();
    notifyListeners();
  }

  void setHideCompletedNotes(bool value) {
    if (_hideCompletedNotes == value) return;
    _hideCompletedNotes = value;
    _saveUiPrefs();
    notifyListeners();
  }

  String draftFor(String chatId) => _draftsByChat[chatId] ?? '';

  void setDraft(String chatId, String text) {
    final trimmed = text;
    if (trimmed.trim().isEmpty) {
      if (_draftsByChat.remove(chatId) != null) {
        _saveDrafts();
      }
    } else if (_draftsByChat[chatId] != trimmed) {
      _draftsByChat[chatId] = trimmed;
      _saveDrafts();
    }
  }

  Future<int> getMediaCacheSizeBytes() async {
    final dirPath = _dataDirPath;
    if (dirPath == null || dirPath.isEmpty) return 0;
    final mediaDir = Directory(p.join(dirPath, 'media'));
    if (!mediaDir.existsSync()) return 0;
    var total = 0;
    try {
      await for (final ent in mediaDir.list(recursive: true, followLinks: false)) {
        if (ent is File) {
          total += await ent.length();
        }
      }
    } catch (_) {}
    return total;
  }

  Future<void> clearMediaCache() async {
    final dirPath = _dataDirPath;
    if (dirPath == null || dirPath.isEmpty) return;
    final mediaDir = Directory(p.join(dirPath, 'media'));
    if (!mediaDir.existsSync()) return;
    try {
      await for (final ent in mediaDir.list(followLinks: false)) {
        if (ent is File) {
          await ent.delete();
        }
      }
    } catch (_) {}
    _requestedMediaDownloads.clear();
    _failedMediaDownloads.clear();
    FileMediaCache.clear();
    if (_selectedChatId != null) {
      _reloadMessages(_selectedChatId!);
    }
    _reloadChats();
    notifyListeners();
  }

  void _loadUiPrefs() {
    final dir = _dataDirPath;
    if (dir == null || dir.isEmpty) return;
    try {
      final file = File(p.join(dir, 'ui_prefs.json'));
      if (file.existsSync()) {
        final decoded = jsonDecode(file.readAsStringSync());
        if (decoded is Map<String, dynamic>) {
          _hideOwnPhone = decoded['hide_own_phone'] == true;
          _hideOthersPhones = decoded['hide_others_phones'] == true;
          _deleteWithoutTrace = decoded['delete_without_trace'] != false;
          _keepDeletedMessages = decoded['keep_deleted_messages'] != false;
          _keepEditHistory = decoded['keep_edit_history'] != false;
          _hideTypingStatus = decoded['hide_typing_status'] == true;
          _hideReadReceipts = decoded['hide_read_receipts'] == true;
          final iconId = decoded['viber_plus_icon_id'] as String?;
          if (iconId != null && iconId.isNotEmpty) {
            _viberPlusIconId = iconId;
          }
          _showPlusBadge = decoded['show_plus_badge'] != false;
          _autoDownloadPhotos = decoded['auto_download_photos'] != false;
          _autoDownloadVideos = decoded['auto_download_videos'] == true;
          _notificationsEnabled = decoded['notifications_enabled'] != false;
          _notificationSound = decoded['notification_sound'] != false;
          _minimizeToTray = decoded['minimize_to_tray'] != false;
          _unreadOnly = decoded['unread_only'] == true;
          _showChatWallpaper = decoded['show_chat_wallpaper'] != false;
          _hideCompletedNotes = decoded['hide_completed_notes'] == true;
          _useDynamicColor = decoded['use_dynamic_color'] == true;
          final tm = decoded['theme_mode'] as String?;
          if (tm == 'light') {
            _themeMode = ThemeMode.light;
          } else if (tm == 'dark') {
            _themeMode = ThemeMode.dark;
          } else {
            _themeMode = ThemeMode.system;
          }
          final loc = decoded['locale_code'] as String?;
          if (loc != null && loc.isNotEmpty) {
            _localeOverride = Locale(loc);
          }
        }
      }
    } catch (_) {}
    try {
      final dfile = File(p.join(dir, 'drafts.json'));
      if (dfile.existsSync()) {
        final decoded = jsonDecode(dfile.readAsStringSync());
        if (decoded is Map<String, dynamic>) {
          _draftsByChat.clear();
          decoded.forEach((k, v) {
            if (v is String && v.trim().isNotEmpty) {
              _draftsByChat[k] = v;
            }
          });
        }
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
          'delete_without_trace': _deleteWithoutTrace,
          'keep_deleted_messages': _keepDeletedMessages,
          'keep_edit_history': _keepEditHistory,
          'hide_typing_status': _hideTypingStatus,
          'hide_read_receipts': _hideReadReceipts,
          'viber_plus_icon_id': _viberPlusIconId,
          'show_plus_badge': _showPlusBadge,
          'auto_download_photos': _autoDownloadPhotos,
          'auto_download_videos': _autoDownloadVideos,
          'notifications_enabled': _notificationsEnabled,
          'notification_sound': _notificationSound,
          'minimize_to_tray': _minimizeToTray,
          'unread_only': _unreadOnly,
          'show_chat_wallpaper': _showChatWallpaper,
          'hide_completed_notes': _hideCompletedNotes,
          'use_dynamic_color': _useDynamicColor,
          'theme_mode': _themeMode.name,
          'locale_code': _localeOverride?.languageCode ?? '',
        }),
      );
    } catch (_) {}
  }

  void _saveDrafts() {
    final dir = _dataDirPath;
    if (dir == null || dir.isEmpty) return;
    try {
      final file = File(p.join(dir, 'drafts.json'));
      file.writeAsStringSync(jsonEncode(_draftsByChat));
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

      _syncPrivacyPrefsToCore();
      _reloadContacts();
      _syncStatusFromCore();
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
    _onlinePollTimer?.cancel();
    _onlinePollTimer = Timer.periodic(
      const Duration(seconds: 45),
      (_) => refreshOnlineStatuses(),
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
              _syncPrivacyPrefsToCore();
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
          needChats = true;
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
          final localPath = ev['local_path'] as String? ?? '';
          if (localPath.isNotEmpty) {
            FileMediaCache.markExists(localPath);
          }
          if (dlId.isNotEmpty) {
            _requestedMediaDownloads.remove(dlId);
            _failedMediaDownloads.remove(dlId);
          }
          needStatus = true;
          needContacts = true;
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

        case 'last_online_updated':
          final phone = ev['phone'] as String? ?? '';
          final isOnline = ev['is_online'] == true;
          final lastMs = (ev['last_online_ms'] as num?)?.toInt() ?? 0;
          if (phone.isNotEmpty) {
            final clean = phone.startsWith('+') ? phone.substring(1) : phone;
            final st = ViberOnlineStatus(
              isOnline: isOnline,
              lastOnlineMs: lastMs,
            );
            _onlineByPhone[phone] = st;
            _onlineByPhone[clean] = st;
            _onlineByPhone['+$clean'] = st;
            final contact = lookupContact(phone) ?? lookupContact('+$clean');
            if (contact != null) {
              if (contact.memberId.isNotEmpty) {
                _onlineByPhone[contact.memberId] = st;
              }
              if (contact.id.isNotEmpty) {
                _onlineByPhone[contact.id] = st;
              }
            }
          }
          break;

        case 'incoming_message_notification':
          final cid = ev['chat_id'] as String? ?? '';
          final sender = ev['sender_name'] as String? ?? '';
          final preview = ev['preview'] as String? ?? '';
          if (_notificationsEnabled && cid.isNotEmpty) {
            ViberChat? matchedChat;
            for (final c in _chats) {
              if (c.id == cid) {
                matchedChat = c;
                break;
              }
            }
            if (matchedChat == null || !matchedChat.isMuted) {
              var avatarPath = '';
              if (matchedChat != null &&
                  matchedChat.avatarPath.isNotEmpty &&
                  File(matchedChat.avatarPath).existsSync()) {
                avatarPath = matchedChat.avatarPath;
              } else {
                for (final contact in _contacts) {
                  if (contact.avatarPath.isEmpty ||
                      !File(contact.avatarPath).existsSync()) {
                    continue;
                  }
                  if (cid == 'peer:${contact.phoneNumber}' ||
                      cid == 'peer:${contact.memberId}' ||
                      (sender.isNotEmpty && contact.name == sender)) {
                    avatarPath = contact.avatarPath;
                    break;
                  }
                }
              }
              onIncomingNotification?.call(cid, sender, preview, avatarPath);
            }
          }
          break;

        case 'error':
          _statusError = ev['message'] as String? ?? '';
          _statusErrorFromConnection = false;
          break;
      }
    }

    if (!changed || _disposed) return;

    if (needStatus) _syncStatusFromCore();
    if (_phase == ViberSessionPhase.authenticated) {
      if (needContacts) {
        _syncPrivacyPrefsToCore();
      _reloadContacts();
        _syncStatusFromCore();
      }
      if (needChats) _reloadChats();
      if (_account.connected && !_initialOnlineFetched && _chats.isNotEmpty) {
        _initialOnlineFetched = true;
        refreshOnlineStatuses(force: true);
      }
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
    final rawDisplayName = (status['display_name'] as String? ?? '').trim();
    var avatarDownloadId = (status['avatar_download_id'] as String? ?? '').trim();
    var avatarPath = (status['avatar_local_path'] as String? ?? '').trim();
    final qrUri = status['qr_uri'] as String? ?? '';
    final lastError = status['last_error'] as String? ?? '';
    _needsMetadataResync = status['needs_metadata_resync'] == true;

    final selfContact = lookupContact(memberId) ?? lookupContact(phone);
    final resolvedDisplayName = !_isLowQualityName(rawDisplayName)
        ? rawDisplayName
        : (selfContact != null && !_isLowQualityName(selfContact.name)
            ? selfContact.name
            : (rawDisplayName.isNotEmpty ? rawDisplayName : phone));
    if (avatarDownloadId.isEmpty &&
        selfContact != null &&
        selfContact.avatarDownloadId.isNotEmpty) {
      avatarDownloadId = selfContact.avatarDownloadId;
    }
    if ((avatarPath.isEmpty || !FileMediaCache.exists(avatarPath)) &&
        selfContact != null &&
        selfContact.avatarPath.isNotEmpty) {
      avatarPath = selfContact.avatarPath;
    }
    if (avatarDownloadId.isNotEmpty &&
        (avatarPath.isEmpty || !FileMediaCache.exists(avatarPath)) &&
        !_requestedMediaDownloads.contains(avatarDownloadId) &&
        !_failedMediaDownloads.contains(avatarDownloadId)) {
      _requestedMediaDownloads.add(avatarDownloadId);
      ffi.downloadMedia(avatarDownloadId, isPhoto: true);
    }

    _account = ViberAccount(
      contactId: memberId,
      phone: phone,
      displayName: resolvedDisplayName,
      avatarPath: avatarPath,
      connected: connected,
    );

    if (lastError.isNotEmpty) {
      _statusError = lastError;
      _statusErrorFromConnection = true;
    } else if (state == 'ready' && connected && _statusErrorFromConnection) {
      _statusError = null;
      _statusErrorFromConnection = false;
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
        isBlocked: c['is_blocked'] == true,
      );
      void indexContact(String key, ViberContact candidate) {
        if (key.isEmpty) return;
        final prev = _contactsByKey[key];
        if (prev == null ||
            (_isLowQualityName(prev.name) && !_isLowQualityName(candidate.name))) {
          _contactsByKey[key] = candidate;
        }
      }

      indexContact(contact.id, contact);
      if (contact.phoneNumber.isNotEmpty) {
        indexContact(contact.phoneNumber, contact);
        final bare = contact.phoneNumber.startsWith('+')
            ? contact.phoneNumber.substring(1)
            : contact.phoneNumber;
        indexContact(bare, contact);
        indexContact('+$bare', contact);
      }
      if (contact.memberId.isNotEmpty) {
        indexContact(contact.memberId, contact);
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

  static bool _isLowQualityName(String value) {
    final t = value.trim();
    if (t.isEmpty) return true;
    final lower = t.toLowerCase();
    if (lower == 'unknown' || lower == 'you' || lower == 'viber user') {
      return true;
    }
    if (t.startsWith('Group #') ||
        t.startsWith('Community #') ||
        t.startsWith('peer:') ||
        t.startsWith('group:')) {
      return true;
    }
    if (t.length >= 8 && t.endsWith('=') && !t.contains(' ')) return true;
    return _looksLikePhone(t);
  }

  String _resolveName(String id, String fallbackName, {String? chatFallback}) {
    final cleanId = id.trim();
    final cleanFallback = fallbackName.trim();
    final byId = lookupContact(cleanId);
    if (byId != null && !_isLowQualityName(byId.name)) {
      return byId.name;
    }
    for (final m in _members) {
      if ((m.contactId == cleanId || m.phone == cleanId) &&
          !_isLowQualityName(m.name) &&
          m.name != cleanId) {
        return m.name;
      }
    }
    if (!_isLowQualityName(cleanFallback)) {
      return cleanFallback;
    }
    if (chatFallback != null && !_isLowQualityName(chatFallback)) {
      return chatFallback.trim();
    }
    if (byId != null && byId.name.isNotEmpty) {
      return byId.name;
    }
    if (cleanFallback.isNotEmpty &&
        cleanFallback.toLowerCase() != 'unknown') {
      return cleanFallback;
    }
    return cleanId.isNotEmpty ? cleanId : 'Viber user';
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
      final isOwnSender = lastSenderRaw == 'You' ||
          (_account.phone.isNotEmpty &&
              lastSenderRaw.replaceFirst('+', '') ==
                  _account.phone.replaceFirst('+', ''));
      final lastSender = (chatType == 4 || isOwnSender)
          ? ''
          : (lastSenderRaw.isNotEmpty
              ? _resolveName(lastSenderRaw, lastSenderRaw)
              : '');
      final preview =
          (isGroup && chatType != 4 && lastSender.isNotEmpty && lastText.isNotEmpty)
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
        pinnedMessageToken: (c['pinned_message_token'] as num?)?.toInt() ?? 0,
        isArchived: c['is_archived'] == true,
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

      // Auto-download photos (and optionally videos) when a chat is opened; skip already-failed downloads so UI never blinks.
      final shouldAutoDl =
          (mediaType == 1 && _autoDownloadPhotos) ||
          ((mediaType == 3 || mediaType == 14) && _autoDownloadVideos);
      if (shouldAutoDl &&
          downloadId.isNotEmpty &&
          localPath.isEmpty &&
          !_requestedMediaDownloads.contains(downloadId) &&
          !_failedMediaDownloads.contains(downloadId)) {
        _requestedMediaDownloads.add(downloadId);
        _ffi?.downloadMedia(
          downloadId,
          bucket: bucket,
          isPhoto: mediaType == 1,
        );
      }

      var body = (m['body'] as String? ?? '').trim();
      if (body.isEmpty && downloadId.isNotEmpty) {
        body = mediaType == 1 ? '[Photo]' : '[Media]';
      }

      final reactionsRaw = m['reactions'] as String? ?? '';
      final reactions = <String, List<String>>{};
      if (reactionsRaw.isNotEmpty) {
        try {
          final decoded = jsonDecode(reactionsRaw);
          if (decoded is Map<String, dynamic>) {
            decoded.forEach((k, v) {
              if (v is List) {
                reactions[k] = v.map((e) => '$e').toList();
              }
            });
          }
        } catch (_) {}
      }

      final editHistoryRaw = m['edit_history'] as String? ?? '';
      final editHistory = <ViberEditHistoryEntry>[];
      if (editHistoryRaw.isNotEmpty) {
        try {
          final decoded = jsonDecode(editHistoryRaw);
          if (decoded is List) {
            for (final item in decoded) {
              if (item is Map<String, dynamic>) {
                final prevBody = (item['body'] as String? ?? '').trim();
                if (prevBody.isNotEmpty) {
                  editHistory.add(
                    ViberEditHistoryEntry(
                      body: prevBody,
                      editedAtMs: (item['edited_at'] as num?)?.toInt() ?? 0,
                    ),
                  );
                }
              }
            }
          }
        } catch (_) {}
      }

      return ViberMessage(
        id: token != 0 ? '$token' : 'seq_$seq',
        chatId: m['chat_id'] as String? ?? _selectedChatId ?? '',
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
        isEdited: m['is_edited'] == true,
        isPinned: m['is_pinned'] == true,
        reactions: reactions,
        noteChecked: m['note_checked'] == true,
        isDeletedRemotely: m['is_deleted_remotely'] == true,
        editHistory: editHistory,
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

  ViberContact? lookupContact(String idOrPhone) {
    final trimmed = idOrPhone.trim();
    if (trimmed.isEmpty) return null;
    final direct = _contactsByKey[trimmed];
    if (direct != null) return direct;
    final bare = trimmed.startsWith('+') ? trimmed.substring(1) : trimmed;
    return _contactsByKey[bare] ?? _contactsByKey['+$bare'];
  }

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
    if (_selectedChatId == chatId && _messages.isNotEmpty) return;
    _selectedChatId = chatId;
    _hasMoreMessages = true;
    _loadingMoreMessages = false;

    final ffi = _ffi;
    if (ffi != null) {
      // Optimistically zero unreadCount in-memory instead of synchronously re-querying all 113 chats via FFI.
      var hadUnread = false;
      for (var i = 0; i < _chats.length; i++) {
        final c = _chats[i];
        if (c.id == chatId && c.unreadCount > 0) {
          hadUnread = true;
          _chats = List<ViberChat>.of(_chats);
          _chats[i] = ViberChat(
            id: c.id,
            name: c.name,
            lastMessage: c.lastMessage,
            timestamp: c.timestamp,
            unreadCount: 0,
            isGroup: c.isGroup,
            groupId: c.groupId,
            peerNumber: c.peerNumber,
            avatarDownloadId: c.avatarDownloadId,
            avatarPath: c.avatarPath,
            isMuted: c.isMuted,
            isPinned: c.isPinned,
            memberCount: c.memberCount,
            chatType: c.chatType,
            pinnedMessageToken: c.pinnedMessageToken,
            isArchived: c.isArchived,
          );
          break;
        }
      }
      if (hadUnread) {
        ffi.markChatRead(chatId);
      }
      _reloadParticipants(chatId);
      _reloadMessages(chatId);

      // Throttle GroupInfo to 2 minutes, but refresh 1:1 LastOnline more frequently (20s).
      final now = DateTime.now();
      final lastFetch = _chatMetaFetchedAt[chatId];
      final chat = selectedChat;
      if (chat != null && chat.isGroup && chat.groupId > 0) {
        if (lastFetch == null || now.difference(lastFetch).inSeconds >= 120) {
          _chatMetaFetchedAt[chatId] = now;
          ffi.requestGroupInfo(chat.groupId);
        }
      } else if (chat != null &&
          !chat.isGroup &&
          !chat.isBusiness &&
          !chat.isMyNotes &&
          chat.peerNumber.isNotEmpty) {
        if (lastFetch == null || now.difference(lastFetch).inSeconds >= 20) {
          _chatMetaFetchedAt[chatId] = now;
          refreshOnlineStatuses(extraPhones: [chat.peerNumber], force: true);
        }
      }
    }
    notifyListeners();
  }

  Future<void> sendRichMessage({
    String text = '',
    int mediaType = 0,
    String? localFilePath,
    String? downloadId,
    String? bucket,
    int lat = 0,
    int lon = 0,
    int duration = 0,
    Map<String, dynamic>? msgInfo,
    ViberMessage? replyTo,
    List<String>? mentions,
  }) async {
    final chatId = _selectedChatId;
    final ffi = _ffi;
    if (chatId == null || ffi == null) return;
    if (text.trim().isEmpty &&
        (localFilePath == null || localFilePath.isEmpty) &&
        (downloadId == null || downloadId.isEmpty) &&
        mediaType == 0) {
      return;
    }

    if (_typingActive) {
      _typingActive = false;
      _typingStopTimer?.cancel();
      ffi.sendTyping(chatId, false);
    }

    _draftsByChat.remove(chatId);
    _saveDrafts();

    final payload = <String, dynamic>{
      'chat_id': chatId,
      'text': text.trim(),
      'media_type': mediaType,
      if (localFilePath != null && localFilePath.isNotEmpty)
        'local_file_path': localFilePath,
      if (downloadId != null && downloadId.isNotEmpty)
        'download_id': downloadId,
      if (bucket != null && bucket.isNotEmpty) 'bucket': bucket,
      if (lat != 0) 'lat': lat,
      if (lon != 0) 'lon': lon,
      if (duration != 0) 'duration': duration,
      if (msgInfo != null && msgInfo.isNotEmpty) 'msg_info': msgInfo,
      if (replyTo != null && replyTo.tokenInt > 0) ...{
        'reply_to_token': replyTo.tokenInt,
        'reply_sender': replyTo.isOutgoing ? 'You' : replyTo.senderName,
        'reply_preview': replyTo.text.isNotEmpty ? replyTo.text : '[Media]',
      },
      if (mentions != null && mentions.isNotEmpty) 'mentions': mentions,
    };

    _statusError = null;
    _statusErrorFromConnection = false;
    ffi.command('send_rich_message', payload);
    _reloadMessages(chatId);
    _reloadChats();
    notifyListeners();
  }

  void editMessage(ViberMessage msg, String newText) {
    final chatId = _selectedChatId;
    final ffi = _ffi;
    final trimmed = newText.trim();
    if (chatId == null || ffi == null || trimmed.isEmpty || msg.tokenInt <= 0) {
      return;
    }
    ffi.command('edit_message', {
      'chat_id': chatId,
      'token': msg.tokenInt,
      'text': trimmed,
    });
  }

  void deleteMessage(ViberMessage msg, {required bool forEveryone}) {
    final chatId = msg.chatId.isNotEmpty ? msg.chatId : _selectedChatId;
    final ffi = _ffi;
    if (chatId == null || ffi == null || msg.tokenInt <= 0) return;
    ffi.command('delete_message', {
      'chat_id': chatId,
      'token': msg.tokenInt,
      'for_everyone': forEveryone,
      'silent': _deleteWithoutTrace,
    });
  }

  void forwardMessage(ViberMessage msg, String targetChatId) {
    final ffi = _ffi;
    if (ffi == null || msg.tokenInt <= 0 || targetChatId.isEmpty) return;
    ffi.command('forward_message', {
      'from_token': msg.tokenInt,
      'target_chat_id': targetChatId,
    });
  }

  void toggleReaction(ViberMessage msg, String emoji) {
    final ffi = _ffi;
    if (ffi == null || msg.tokenInt <= 0 || emoji.isEmpty) return;
    ffi.command('toggle_reaction', {
      'token': msg.tokenInt,
      'emoji': emoji,
    });
  }

  void pinMessage(ViberMessage msg, {required bool pinned}) {
    final chatId = msg.chatId.isNotEmpty ? msg.chatId : _selectedChatId;
    final ffi = _ffi;
    if (chatId == null || ffi == null || msg.tokenInt <= 0) return;
    ffi.command('pin_message', {
      'chat_id': chatId,
      'token': msg.tokenInt,
      'pinned': pinned,
    });
  }

  void toggleNoteChecked(ViberMessage msg) {
    final ffi = _ffi;
    if (ffi == null || msg.tokenInt <= 0) return;
    ffi.command('toggle_note_checked', {'token': msg.tokenInt});
  }

  void votePoll(ViberMessage msg, int optionIndex) {
    final ffi = _ffi;
    if (ffi == null || msg.tokenInt <= 0) return;
    ffi.command('vote_poll', {
      'token': msg.tokenInt,
      'option_index': optionIndex,
    });
  }

  void sendBotAction(String chatId, Map<String, dynamic> payload) {
    final ffi = _ffi;
    if (ffi == null || chatId.isEmpty) return;
    ffi.command('send_bot_action', {
      'chat_id': chatId,
      'payload': jsonEncode(payload),
    });
  }

  void createGroup(String name, List<String> members) {
    final ffi = _ffi;
    if (ffi == null || name.trim().isEmpty) return;
    ffi.command('create_group', {
      'name': name.trim(),
      'members': members,
    });
  }

  void groupAddMembers(int groupId, List<String> members) {
    final ffi = _ffi;
    if (ffi == null || groupId <= 0 || members.isEmpty) return;
    ffi.command('group_add_members', {
      'group_id': groupId,
      'members': members,
    });
  }

  void groupRemoveMembers(int groupId, List<String> members) {
    final ffi = _ffi;
    if (ffi == null || groupId <= 0 || members.isEmpty) return;
    ffi.command('group_remove_members', {
      'group_id': groupId,
      'members': members,
    });
  }

  void groupLeave(int groupId) {
    final ffi = _ffi;
    if (ffi == null || groupId <= 0) return;
    ffi.command('group_leave', {'group_id': groupId});
    if (_selectedChatId == 'group:$groupId') {
      _selectedChatId = null;
      _messages = const [];
      _members = const [];
    }
    notifyListeners();
  }

  void groupRename(int groupId, String newName) {
    final ffi = _ffi;
    if (ffi == null || groupId <= 0 || newName.trim().isEmpty) return;
    ffi.command('group_rename', {
      'group_id': groupId,
      'name': newName.trim(),
    });
  }

  void setChatArchived(ViberChat chat, bool archived) {
    final ffi = _ffi;
    if (ffi == null) return;
    ffi.command('set_chat_archived', {
      'chat_id': chat.id,
      'archived': archived,
    });
  }

  void clearChatHistory(ViberChat chat) {
    final ffi = _ffi;
    if (ffi == null) return;
    ffi.command('clear_chat_history', {'chat_id': chat.id});
  }

  void deleteChat(ViberChat chat) {
    final ffi = _ffi;
    if (ffi == null) return;
    ffi.command('delete_chat', {'chat_id': chat.id});
    if (_selectedChatId == chat.id) {
      _selectedChatId = null;
      _messages = const [];
      _members = const [];
    }
    notifyListeners();
  }

  void addContact(String phone, String name) {
    final ffi = _ffi;
    if (ffi == null || phone.trim().isEmpty) return;
    ffi.command('add_contact', {
      'phone': phone.trim(),
      'name': name.trim(),
    });
  }

  void renameContact(String idOrPhone, String newName) {
    final ffi = _ffi;
    if (ffi == null || idOrPhone.isEmpty || newName.trim().isEmpty) return;
    ffi.command('rename_contact', {
      'id': idOrPhone,
      'name': newName.trim(),
    });
  }

  void setContactBlocked(String idOrPhone, bool blocked) {
    final ffi = _ffi;
    if (ffi == null || idOrPhone.isEmpty) return;
    ffi.command('set_contact_blocked', {
      'id': idOrPhone,
      'blocked': blocked,
    });
  }

  List<ViberMessage> searchAllMessages(String query) {
    final ffi = _ffi;
    if (ffi == null || query.trim().isEmpty) return const [];
    final raw = ffi.queryList('search_all_messages', {
      'query': query.trim(),
      'limit': 100,
    });
    return _parseMessages(raw);
  }

  void clearStatusError() {
    if (_statusError == null) return;
    _statusError = null;
    _statusErrorFromConnection = false;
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

    _draftsByChat.remove(chatId);
    _saveDrafts();
    ffi.sendMessage(chatId, trimmed);
    _reloadMessages(chatId);
    _reloadChats();
    notifyListeners();
  }

  void notifyTyping() {
    if (_hideTypingStatus) return;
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
      _syncPrivacyPrefsToCore();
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
    _onlinePollTimer?.cancel();
    for (final t in _typingClearTimers.values) {
      t.cancel();
    }
    _typingClearTimers.clear();
    _ffi?.shutdown();
    super.dispose();
  }
}
