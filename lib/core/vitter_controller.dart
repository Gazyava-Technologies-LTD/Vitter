import 'dart:async';
import 'dart:convert';

import 'package:material_ui/material_ui.dart';

import 'viber_bridge_client.dart';
import 'viber_models.dart';
import 'viber_runtime.dart';

/// Main state controller for Vitter.
/// Orchestrates the headless Viber Qt6 engine via `vitter_bridge` JSON-RPC,
/// polls live QML state (LoginWizardV2 or MainWindow), and dispatches real Viber actions.
class VitterController extends ChangeNotifier {
  VitterController({
    ViberRuntime? runtime,
    ViberBridgeClient? bridge,
  })  : _runtime = runtime ?? ViberRuntime(),
        _bridge = bridge ?? ViberBridgeClient();

  final ViberRuntime _runtime;
  final ViberBridgeClient _bridge;

  Timer? _pollTimer;
  bool _polling = false;
  bool _disposed = false;

  ViberSessionPhase _phase = ViberSessionPhase.idle;
  ViberQrState _qrState = const ViberQrState();
  ViberAccount _account = const ViberAccount();
  List<ViberChat> _chats = const [];
  String? _selectedChatId;
  List<ViberMessage> _messages = const [];
  ViberCallState _callState = const ViberCallState();
  ViberSettingsData _settings = const ViberSettingsData();
  ViberSyncState _syncState = const ViberSyncState();
  String _searchQuery = '';
  String? _statusError;
  double _downloadProgress = 0;
  bool _extractingEngine = false;

  // Appearance preferences
  ThemeMode _themeMode = ThemeMode.system;
  bool _useDynamicColor = false;
  Locale? _localeOverride;
  String? customViberDir;

  ViberSessionPhase get phase => _phase;
  ViberQrState get qrState => _qrState;
  ViberAccount get account => _account;
  List<ViberChat> get chats => _chats;
  String? get selectedChatId => _selectedChatId;
  List<ViberMessage> get messages => _messages;
  ViberCallState get callState => _callState;
  ViberSettingsData get settings => _settings;
  ViberSyncState get syncState => _syncState;
  String get searchQuery => _searchQuery;
  String? get statusError => _statusError;
  double get downloadProgress => _downloadProgress;
  bool get extractingEngine => _extractingEngine;
  String? get engineDir => _runtime.engineDir;
  bool get bridgeConnected => _bridge.isConnected;

  ThemeMode get themeMode => _themeMode;
  bool get useDynamicColor => _useDynamicColor;
  Locale? get localeOverride => _localeOverride;

  ViberChat? get selectedChat {
    if (_selectedChatId == null) return null;
    for (final c in _chats) {
      if (c.id == _selectedChatId) return c;
    }
    return null;
  }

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

  Future<void> initialize() async {
    _statusError = null;
    _phase = ViberSessionPhase.startingEngine;
    notifyListeners();

    // 1. Check if a vitter_bridge is already running
    if (await _bridge.connect(timeout: const Duration(milliseconds: 500))) {
      await _bridge.hideWindows();
      _startPolling();
      return;
    }

    // 2. Locate Viber engine
    final dir = await _runtime.locateViberEngineDir(customDir: customViberDir);
    if (dir == null) {
      _phase = ViberSessionPhase.engineMissing;
      notifyListeners();
      return;
    }

    await _launchAndConnect(dir);
  }

  Future<void> downloadAndStartEngine() async {
    _statusError = null;
    _downloadProgress = 0;
    _extractingEngine = false;
    _phase = ViberSessionPhase.downloadingEngine;
    notifyListeners();

    try {
      final dir = await _runtime.bootstrapWindowsEngine(
        onProgress: (received, total) {
          if (_disposed) return;
          _downloadProgress = total > 0 ? (received / total).clamp(0.0, 1.0) : 0;
          notifyListeners();
        },
        onExtracting: () {
          if (_disposed) return;
          _extractingEngine = true;
          notifyListeners();
        },
      );
      await _launchAndConnect(dir);
    } catch (e) {
      _statusError = '$e';
      _phase = ViberSessionPhase.engineMissing;
      notifyListeners();
    }
  }

  Future<void> _launchAndConnect(String dir) async {
    _phase = ViberSessionPhase.startingEngine;
    _statusError = null;
    notifyListeners();

    try {
      await _runtime.startEngine(dir);
      // Wait up to 15 seconds for vitter_bridge to come online
      var connected = false;
      for (var i = 0; i < 30; i++) {
        await Future<void>.delayed(const Duration(milliseconds: 500));
        if (_disposed) return;
        if (await _bridge.connect(timeout: const Duration(milliseconds: 500))) {
          if (await _bridge.ping()) {
            connected = true;
            break;
          }
        }
      }
      if (!connected) {
        _statusError = 'Timed out waiting for vitter_bridge inside Viber engine';
        _phase = ViberSessionPhase.engineMissing;
        notifyListeners();
        return;
      }

      await _bridge.hideWindows();
      _startPolling();
    } catch (e) {
      _statusError = '$e';
      _phase = ViberSessionPhase.engineMissing;
      notifyListeners();
    }
  }

  void _startPolling() {
    _pollTimer?.cancel();
    unawaited(_pollOnce());
    _pollTimer = Timer.periodic(
      const Duration(milliseconds: 1200),
      (_) => unawaited(_pollOnce()),
    );
  }

  Future<void> _pollOnce() async {
    if (_polling || _disposed) return;
    _polling = true;
    try {
      // Keep original Viber Qt window hidden
      await _bridge.hideWindows();

      final probe = await _bridge.evalQmlJson(r'''
(function() {
  if (typeof Viber === "undefined" || !Viber) return { mode: "loading" };
  if (Viber.QrCodeState) {
    return {
      mode: "login",
      welcomeActive: !!(Viber.WelcomeState && Viber.WelcomeState.active),
      qrActive: !!Viber.QrCodeState.active,
      qrCodeUrl: String(Viber.QrCodeState.qrCodeUrl || ""),
      qrExpired: !!Viber.QrCodeState.qrCodeExpired,
      connectedToSn: !!Viber.QrCodeState.isConnectedToSN,
      activating: !!((Viber.PreRegisterState && Viber.PreRegisterState.active) ||
                     (Viber.RegistrationState && Viber.RegistrationState.active) ||
                     (Viber.ActivationSecureState && Viber.ActivationSecureState.active)),
      errorActive: !!(Viber.ErrorState && Viber.ErrorState.active),
      errorTitle: String((Viber.ErrorState && Viber.ErrorState.errorTitle) || ""),
      errorMessage: String((Viber.ErrorState && Viber.ErrorState.errorMessage) || "")
    };
  }
  var acc = (Viber.Globals && Viber.Globals.SelfAccount) || {};
  var conn = (Viber.Globals && Viber.Globals.ConnectionState) || {};
  var call = (Viber.Call && Viber.Call.activeCall) || {};
  var st = Viber.Settings || {};
  var curChat = Viber.Chat || {};
  var rh = Viber.RestoreHistoryManager || null;
  return {
    mode: "main",
    sync: {
      available: !!rh,
      active: !!(rh && rh.active),
      progress: Number((rh && rh.progress) || 0)
    },
    account: {
      contactId: String(acc.contactID || ""),
      phone: String(acc.number || ""),
      avatarPath: String(acc.avatarPath || ""),
      balanceString: String(conn.balanceString || ""),
      connected: !!conn.isConnectedToViberService,
      engineVersion: String((Viber.Globals && Viber.Globals.applicationVersion) || "")
    },
    activeChat: {
      id: String(curChat.chatID || ""),
      name: String(curChat.name || ""),
      isMuted: !!curChat.isMuted,
      isGroup: !!curChat.isGrouped,
      isChannel: !!curChat.isChannel,
      isCommunity: !!curChat.isCommunity,
      isBot: !!curChat.isBot,
      isVerified: !!curChat.isVerified,
      isReadOnly: !!curChat.isReadOnly
    },
    call: {
      isActive: !!call.isActive,
      isEstablished: !!call.isEstablished,
      isInProgress: !!call.isInProgress,
      isVideo: !!call.isVideo,
      isMuted: !!call.isMuted,
      chatId: String(call.chatID || ""),
      contactId: String((call.contact && call.contact.contactID) || ""),
      sharingPaused: !!call.sharingPaused
    },
    settings: {
      autoDownloadMedia: !!st.autoDownloadMedia,
      autoPlayVideos: !!st.autoPlayVideos,
      activeAudioInput: String(st.activeAudioInputDevice || ""),
      activeAudioOutput: String(st.activeAudioOutputDevice || ""),
      audioInputCount: Number((st.audioInputDevices && st.audioInputDevices.length) || 0),
      videoInputCount: Number((st.videoInputDevices && st.videoInputDevices.length) || 0)
    }
  };
})()
''');

      if (probe == null) return;
      final mode = probe['mode'] as String? ?? 'loading';

      if (mode == 'login') {
        if (probe['welcomeActive'] == true) {
          _phase = ViberSessionPhase.loginWelcome;
          // Automatically advance Viber's "Do you have Viber on your phone? -> Yes" screen
          await _bridge.evalQml('Viber.WelcomeState.onYesClicked()');
        } else if (probe['errorActive'] == true) {
          _phase = ViberSessionPhase.loginError;
        } else if (probe['activating'] == true) {
          _phase = ViberSessionPhase.loginActivating;
        } else {
          _phase = ViberSessionPhase.loginQr;
        }
        _qrState = ViberQrState(
          qrCodeUrl: probe['qrCodeUrl'] as String? ?? '',
          expired: probe['qrExpired'] == true,
          connectedToSn: probe['connectedToSn'] == true,
          errorTitle: probe['errorTitle'] as String? ?? '',
          errorMessage: probe['errorMessage'] as String? ?? '',
        );
        notifyListeners();
      } else if (mode == 'main') {
        _phase = ViberSessionPhase.authenticated;
        final acc = probe['account'] as Map<String, dynamic>? ?? const {};
        _account = ViberAccount(
          contactId: acc['contactId'] as String? ?? '',
          phone: acc['phone'] as String? ?? '',
          avatarPath: acc['avatarPath'] as String? ?? '',
          balanceString: acc['balanceString'] as String? ?? '',
          connected: acc['connected'] == true,
          engineVersion: acc['engineVersion'] as String? ?? '',
        );

        final call = probe['call'] as Map<String, dynamic>? ?? const {};
        _callState = ViberCallState(
          isActive: call['isActive'] == true,
          isEstablished: call['isEstablished'] == true,
          isInProgress: call['isInProgress'] == true,
          isVideo: call['isVideo'] == true,
          isMuted: call['isMuted'] == true,
          chatId: call['chatId'] as String? ?? '',
          contactId: call['contactId'] as String? ?? '',
          sharingPaused: call['sharingPaused'] == true,
        );

        final st = probe['settings'] as Map<String, dynamic>? ?? const {};
        _settings = ViberSettingsData(
          autoDownloadMedia: st['autoDownloadMedia'] == true,
          autoPlayVideos: st['autoPlayVideos'] == true,
          activeAudioInput: st['activeAudioInput'] as String? ?? '',
          activeAudioOutput: st['activeAudioOutput'] as String? ?? '',
          audioInputCount: (st['audioInputCount'] as num?)?.toInt() ?? 0,
          videoInputCount: (st['videoInputCount'] as num?)?.toInt() ?? 0,
        );

        final sy = probe['sync'] as Map<String, dynamic>? ?? const {};
        final rawProg = (sy['progress'] as num?)?.toDouble() ?? 0.0;
        _syncState = ViberSyncState(
          available: sy['available'] == true,
          active: sy['active'] == true,
          progress: rawProg > 1.0 ? (rawProg / 100.0).clamp(0.0, 1.0) : rawProg.clamp(0.0, 1.0),
        );

        await _syncChatsAndMessages();
        notifyListeners();
      }
    } catch (_) {
      // Transient poll errors are tolerated while engine transitions screens
    } finally {
      _polling = false;
    }
  }

  Future<void> _syncChatsAndMessages() async {
    if (_chats.isEmpty) {
      await _bridge.exposeModels();
    }

    final res = await _bridge.evalQmlJson(r'''
(function(root) {
  var chats = [];
  var msgs = [];
  try {
    function findModelInTree(obj, nameHint, depth, seen) {
      if (!obj || depth > 14) return null;
      if (obj.model && typeof obj.model === "object") {
        var ms = String(obj.model);
        if (ms.indexOf(nameHint) !== -1) return obj.model;
      }
      var lists = [obj.children, obj.data, obj.contentItem ? [obj.contentItem] : null];
      for (var l = 0; l < lists.length; l++) {
        var arr = lists[l];
        if (arr && arr.length) {
          for (var i = 0; i < arr.length; i++) {
            var hit = findModelInTree(arr[i], nameHint, depth + 1, seen);
            if (hit) return hit;
          }
        }
      }
      return null;
    }

    var convModel = (typeof __vitterConvModel !== "undefined" && __vitterConvModel)
      || findModelInTree(root, "ConversationModel", 0, [])
      || findModelInTree(root, "ChatsModel", 0, [])
      || (Viber.Search && Viber.Search.chatsModel)
      || null;

    if (convModel && typeof convModel.rowCount === "function") {
      var n = convModel.rowCount();
      if (n > 150) n = 150;
      for (var i = 0; i < n; i++) {
        var idx = convModel.index(i, 0);
        var item = (typeof convModel.getItem === "function")
          ? convModel.getItem(i)
          : ((typeof convModel.get === "function") ? convModel.get(i) : null);

        var id = "";
        var name = "";
        var lastMsg = "";
        var ts = "";
        var unread = 0;
        var avatar = "";
        var isMuted = false;
        var isGroup = false;

        if (item && typeof item === "object") {
          id = String(item.chatID || item.chatId || item.id || i);
          name = String(item.name || item.displayName || item.title || "");
          lastMsg = String(item.lastMessage || item.body || item.previewText || item.text || "");
          ts = String(item.date || item.time || item.timestamp || "");
          unread = Number(item.unreadCount || 0);
          avatar = String(item.iconPath || item.avatarPath || "");
          isMuted = !!item.isMuted;
          isGroup = !!item.isGroup || !!item.isGrouped;
        } else if (typeof convModel.data === "function") {
          // Read Qt.DisplayRole (0) and standard UserRole slots (256..285)
          var disp = convModel.data(idx, 0);
          if (disp !== undefined && disp !== null) name = String(disp);
          var strings = [];
          for (var r = 256; r < 290; r++) {
            var v = convModel.data(idx, r);
            if (v === undefined || v === null) continue;
            var sv = String(v);
            if (!sv || sv === "undefined" || sv === "null") continue;
            if (!id && (typeof v === "number" || /^\d{1,20}$/.test(sv))) {
              id = sv;
            } else if (typeof v === "string" && sv.length > 0 && sv.indexOf("file:") === -1 && sv.indexOf(":/") === -1) {
              strings.push(sv);
            } else if (!avatar && (sv.indexOf(".jpg") !== -1 || sv.indexOf(".png") !== -1)) {
              avatar = sv;
            }
          }
          if (!name && strings.length > 0) name = strings[0];
          if (!lastMsg && strings.length > 1) lastMsg = strings[1];
          if (!id) id = String(i);
        }

        if (name || lastMsg) {
          chats.push({
            id: id || String(i),
            name: name || ("Chat #" + (i + 1)),
            lastMessage: lastMsg,
            timestamp: ts,
            unreadCount: unread,
            avatarPath: avatar,
            isMuted: isMuted,
            isGroup: isGroup,
            isChannel: false,
            isCommunity: false,
            isBot: false,
            isVerified: false
          });
        }
      }
    }

    var chatModel = (typeof __vitterChatModel !== "undefined" && __vitterChatModel)
      || findModelInTree(root, "ChatModel", 0, [])
      || findModelInTree(root, "ChatItemsModel", 0, [])
      || null;

    if (chatModel && typeof chatModel.rowCount === "function") {
      var mn = chatModel.rowCount();
      var start = mn > 120 ? mn - 120 : 0;
      for (var j = start; j < mn; j++) {
        var mi = (typeof chatModel.getItem === "function") ? chatModel.getItem(j) : null;
        if (mi && typeof mi === "object") {
          var body = String(mi.text || mi.body || mi.formattedText || mi.messageText || mi.caption || "");
          if (!body && mi.type !== undefined) body = "[" + String(mi.type) + "]";
          msgs.push({
            id: String(mi.eventID || mi.id || j),
            text: body,
            senderName: String(mi.senderName || mi.authorName || mi.contactName || ""),
            timestamp: String(mi.time || mi.date || mi.timeString || ""),
            isOutgoing: !!(mi.isOutgoing || mi.outgoing || mi.isOwn),
            mediaPath: String(mi.mediaPath || mi.filePath || mi.localPath || ""),
            type: String(mi.type || "text")
          });
        }
      }
    }
  } catch (e) {}
  return { chats: chats, msgs: msgs };
})(this)
''');
    if (res == null) return;
    final rawChats = res['chats'] as List<dynamic>? ?? const [];
    if (rawChats.isNotEmpty) {
      _chats = rawChats.whereType<Map<String, dynamic>>().map((c) {
        return ViberChat(
          id: c['id'] as String? ?? '',
          name: c['name'] as String? ?? '',
          lastMessage: c['lastMessage'] as String? ?? '',
          timestamp: c['timestamp'] as String? ?? '',
          unreadCount: (c['unreadCount'] as num?)?.toInt() ?? 0,
          avatarPath: c['avatarPath'] as String? ?? '',
          isMuted: c['isMuted'] == true,
          isGroup: c['isGroup'] == true,
          isChannel: c['isChannel'] == true,
          isCommunity: c['isCommunity'] == true,
          isBot: c['isBot'] == true,
          isVerified: c['isVerified'] == true,
        );
      }).toList();
    }

    final rawMsgs = res['msgs'] as List<dynamic>? ?? const [];
    if (rawMsgs.isNotEmpty) {
      _messages = rawMsgs.whereType<Map<String, dynamic>>().map((m) {
        return ViberMessage(
          id: m['id'] as String? ?? '',
          text: m['text'] as String? ?? '',
          senderName: m['senderName'] as String? ?? '',
          timestamp: m['timestamp'] as String? ?? '',
          isOutgoing: m['isOutgoing'] == true,
          mediaPath: m['mediaPath'] as String? ?? '',
          type: m['type'] as String? ?? 'text',
        );
      }).toList();
    }
  }

  // ---- Real Viber Actions ----

  Future<void> refreshQr() async {
    await _bridge.evalQml('Viber.QrCodeState && Viber.QrCodeState.onRefreshQrClicked()');
    await _pollOnce();
  }

  Future<void> dismissLoginError() async {
    await _bridge.evalQml('Viber.ErrorState && Viber.ErrorState.onNextClicked()');
    await _pollOnce();
  }

  Future<void> openChat(String chatId) async {
    _selectedChatId = chatId;
    notifyListeners();
    final safe = jsonEncode(chatId);
    await _bridge.evalQml('''
(function() {
  if (Viber.openChat) { Viber.openChat($safe); }
  else if (Viber.ChatsManager && Viber.ChatsManager.setActiveChat) { Viber.ChatsManager.setActiveChat($safe); }
})()
''');
    await _pollOnce();
  }

  Future<void> sendMessage(String text) async {
    final trimmed = text.trim();
    if (trimmed.isEmpty) return;
    final safe = jsonEncode(trimmed);
    await _bridge.evalQml('''
(function() {
  if (!Viber.Chat) return;
  if (typeof Viber.Chat.sendMessage === "function") {
    Viber.Chat.sendMessage($safe);
  } else if (Viber.Chat.inputBox && typeof Viber.Chat.inputBox.sendText === "function") {
    Viber.Chat.inputBox.sendText($safe);
  }
})()
''');
    await _pollOnce();
  }

  Future<void> loadMoreMessages() async {
    await _bridge.evalQml('Viber.Chat && Viber.Chat.loadMoreMessages && Viber.Chat.loadMoreMessages()');
    await _pollOnce();
  }

  Future<void> markAllChatsRead() async {
    await _bridge.evalQml(
      '(Viber.ChatsManager && Viber.ChatsManager.setAllChatsViewed && Viber.ChatsManager.setAllChatsViewed()) || (Viber.ChatActions && Viber.ChatActions.setAllChatsViewed())',
    );
    await _pollOnce();
  }

  Future<void> toggleMuteCurrentChat() async {
    await _bridge.evalQml('Viber.ChatActions && Viber.ChatActions.toggleMute()');
    await _pollOnce();
  }

  Future<void> leaveCurrentChat() async {
    await _bridge.evalQml('Viber.ChatActions && Viber.ChatActions.leave()');
    _selectedChatId = null;
    await _pollOnce();
  }

  Future<void> startCall({required String chatId, required bool video}) async {
    final safe = jsonEncode(chatId);
    if (video) {
      await _bridge.evalQml('Viber.startVideoCall && Viber.startVideoCall($safe)');
    } else {
      await _bridge.evalQml('Viber.startCall && Viber.startCall($safe)');
    }
    await _pollOnce();
  }

  Future<void> toggleCallMute() async {
    await _bridge.evalQml('Viber.Call && Viber.Call.activeCall && Viber.Call.activeCall.mute(!Viber.Call.activeCall.isMuted)');
    await _pollOnce();
  }

  Future<void> searchChats(String query) async {
    _searchQuery = query;
    notifyListeners();
    final safe = jsonEncode(query);
    await _bridge.evalQml('Viber.Chat && Viber.Chat.Search && Viber.Chat.Search.setPattern($safe)');
  }

  Future<void> setAutoDownloadMedia(bool value) async {
    await _bridge.evalQml('if (Viber.Settings) Viber.Settings.autoDownloadMedia = ${value ? 'true' : 'false'}');
    await _pollOnce();
  }

  Future<void> setAutoPlayVideos(bool value) async {
    await _bridge.evalQml('if (Viber.Settings) Viber.Settings.autoPlayVideos = ${value ? 'true' : 'false'}');
    await _pollOnce();
  }

  Future<void> startHistorySync() async {
    await _bridge.evalQml('''
(function() {
  var rh = Viber && Viber.RestoreHistoryManager;
  if (!rh) return;
  if (typeof rh.restoreFromPrimary === "function") rh.restoreFromPrimary();
  if (typeof rh.startSync === "function") rh.startSync();
})()
''');
    await _pollOnce();
  }

  Future<void> cancelHistorySync() async {
    await _bridge.evalQml(
      'Viber && Viber.RestoreHistoryManager && Viber.RestoreHistoryManager.cancelSync()',
    );
    await _pollOnce();
  }

  Future<void> deactivateViber() async {
    await _bridge.evalQml('Viber.requestDeactivateViber && Viber.requestDeactivateViber()');
    await _pollOnce();
  }

  Future<String?> evalRawQml(String code) => _bridge.evalQml(code);

  @override
  void dispose() {
    _disposed = true;
    _pollTimer?.cancel();
    unawaited(_bridge.close());
    unawaited(_runtime.stopEngine());
    super.dispose();
  }
}
