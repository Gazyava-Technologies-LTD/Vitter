import 'dart:async';
import 'dart:io';

import 'package:file_picker/file_picker.dart';
import 'package:flutter/services.dart';
import 'package:kequi/kequi.dart';
import 'package:material_ui/material_ui.dart';

import '../../core/app_strings.dart';
import '../../core/clipboard_image.dart';
import '../../core/file_cache.dart';
import '../../core/viber_models.dart';
import '../../core/vitter_controller.dart';
import '../../core/voice_recorder.dart';
import '../theme.dart';
import '../widgets/compose_dialogs.dart';
import '../widgets/composer_pickers.dart';
import '../widgets/profile_panel.dart';
import '../widgets/viber_doodle_background.dart';
import '../widgets/viber_message_content.dart';

enum _SidebarTab { chats, business, contacts }

class MessengerPage extends StatefulWidget {
  const MessengerPage({
    super.key,
    required this.controller,
    required this.onOpenSettings,
  });

  final VitterController controller;
  final VoidCallback onOpenSettings;

  @override
  State<MessengerPage> createState() => _MessengerPageState();
}

class _MessengerPageState extends State<MessengerPage> {
  final _searchCtrl = TextEditingController();
  final _chatSearchCtrl = TextEditingController();
  final _msgCtrl = TextEditingController();
  final _msgFocus = FocusNode();
  final _scrollCtrl = ScrollController();

  String? _lastChatId;
  int _lastMsgCount = 0;
  _SidebarTab _sidebarTab = _SidebarTab.chats;

  // Right-side 1:1 Viber Profile / Chat Info panel state
  ProfilePanelMode? _profileMode;
  ViberMember? _profileMember;

  // Inline in-chat search & global search state
  bool _chatSearchOpen = false;
  List<ViberMessage> _chatSearchResults = const [];
  List<ViberMessage> _globalSearchResults = const [];
  bool _dismissedResyncBanner = false;

  // Message actions, composer pickers, mentions & voice recording
  ViberMessage? _replyingTo;
  ViberMessage? _editingMessage;
  bool _pickerOpen = false;
  final List<String> _pendingMentionIds = [];
  String? _mentionQuery;
  final VoiceRecorder _recorder = VoiceRecorder();
  Timer? _recordTickTimer;
  int _recordSeconds = 0;

  static const _desktopChannel = MethodChannel('vitter/desktop');

  @override
  void initState() {
    super.initState();
    widget.controller.addListener(_onControllerChanged);
    _desktopChannel.setMethodCallHandler(_handleDesktopChannel);
  }

  Future<dynamic> _handleDesktopChannel(MethodCall call) async {
    if (call.method == 'filesDropped' && call.arguments is List) {
      final paths = (call.arguments as List).whereType<String>().toList();
      if (paths.isNotEmpty && widget.controller.selectedChatId != null) {
        for (final path in paths) {
          if (File(path).existsSync()) {
            await widget.controller.sendRichMessage(localFilePath: path);
          }
        }
      }
    }
    return null;
  }

  @override
  void didUpdateWidget(covariant MessengerPage oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.controller != widget.controller) {
      oldWidget.controller.removeListener(_onControllerChanged);
      widget.controller.addListener(_onControllerChanged);
    }
  }

  @override
  void dispose() {
    _recordTickTimer?.cancel();
    if (_recorder.isRecording) {
      unawaited(_recorder.stop(cancel: true));
    }
    widget.controller.removeListener(_onControllerChanged);
    _searchCtrl.dispose();
    _chatSearchCtrl.dispose();
    _msgCtrl.dispose();
    _msgFocus.dispose();
    _scrollCtrl.dispose();
    super.dispose();
  }

  void _onControllerChanged() {
    final curChatId = widget.controller.selectedChatId;
    final curMsgCount = widget.controller.messages.length;
    final switchedChat = curChatId != _lastChatId;
    final addedNew = !switchedChat &&
        curMsgCount > _lastMsgCount &&
        !widget.controller.loadingMoreMessages;

    final prevChatId = _lastChatId;
    _lastChatId = curChatId;
    _lastMsgCount = curMsgCount;

    if (switchedChat) {
      if (prevChatId != null) {
        widget.controller.setDraft(prevChatId, _msgCtrl.text);
      }
      final nextDraft =
          curChatId != null ? widget.controller.draftFor(curChatId) : '';
      if (_msgCtrl.text != nextDraft) {
        _msgCtrl.text = nextDraft;
        _msgCtrl.selection = TextSelection.collapsed(offset: nextDraft.length);
      }
      _chatSearchOpen = false;
      _chatSearchCtrl.clear();
      _chatSearchResults = const [];
      _replyingTo = null;
      _editingMessage = null;
      _mentionQuery = null;
      _pendingMentionIds.clear();
      if (_profileMode == ProfilePanelMode.memberProfile) {
        _profileMode = ProfilePanelMode.chatInfo;
        _profileMember = null;
      }
    }

    // With reverse: true on the chat ListView, switching chats opens directly at
    // scrollOffset == 0.0 (newest message at bottom) on Frame 0 with zero jump!
    if (addedNew && _scrollCtrl.hasClients) {
      final pos = _scrollCtrl.position;
      if (pos.pixels > 0 && pos.pixels < 160) {
        WidgetsBinding.instance.addPostFrameCallback((_) {
          if (_scrollCtrl.hasClients) {
            _scrollCtrl.jumpTo(0.0);
          }
        });
      }
    }
  }

  Future<void> _send() async {
    final text = _msgCtrl.text.trim();
    if (text.isEmpty) return;
    _msgCtrl.clear();
    final editing = _editingMessage;
    final reply = _replyingTo;
    final mentions = List<String>.from(_pendingMentionIds);
    setState(() {
      _editingMessage = null;
      _replyingTo = null;
      _mentionQuery = null;
      _pendingMentionIds.clear();
    });
    if (editing != null) {
      widget.controller.editMessage(editing, text);
      return;
    }
    if (reply != null ||
        mentions.isNotEmpty ||
        text.contains('http://') ||
        text.contains('https://')) {
      await widget.controller.sendRichMessage(
        text: text,
        replyTo: reply,
        mentions: mentions,
      );
    } else {
      await widget.controller.sendMessage(text);
    }
  }

  void _updateMentionQuery(String text) {
    final chat = widget.controller.selectedChat;
    if (chat == null || !chat.isGroup || chat.isMyNotes) {
      if (_mentionQuery != null) setState(() => _mentionQuery = null);
      return;
    }
    final sel = _msgCtrl.selection.baseOffset;
    final prefix = (sel >= 0 && sel <= text.length) ? text.substring(0, sel) : text;
    final m = RegExp(r'(?:^|\s)@([^\s@]{0,24})$').firstMatch(prefix);
    final next = m?.group(1);
    if (next != _mentionQuery) {
      setState(() => _mentionQuery = next);
    }
  }

  void _insertMention(ViberMember member) {
    final text = _msgCtrl.text;
    final sel = _msgCtrl.selection.baseOffset.clamp(0, text.length);
    final prefix = text.substring(0, sel);
    final suffix = text.substring(sel);
    final atIdx = prefix.lastIndexOf('@');
    if (atIdx < 0) return;
    final replacement = '@${member.name} ';
    final nextText = '${prefix.substring(0, atIdx)}$replacement$suffix';
    _msgCtrl.text = nextText;
    _msgCtrl.selection =
        TextSelection.collapsed(offset: atIdx + replacement.length);
    final key = member.phone.isNotEmpty ? member.phone : member.contactId;
    if (key.isNotEmpty && !_pendingMentionIds.contains(key)) {
      _pendingMentionIds.add(key);
    }
    setState(() => _mentionQuery = null);
    _msgFocus.requestFocus();
  }

  Future<void> _handlePasteShortcut() async {
    final tr = AppStrings.of(context);
    final pngPath = await readClipboardImageToTempPng();
    if (pngPath != null) {
      await widget.controller.sendRichMessage(
        localFilePath: pngPath,
        mediaType: 1,
        replyTo: _replyingTo,
      );
      if (mounted) {
        setState(() => _replyingTo = null);
        LiquidToast.show(
          LiquidToast(
            icon: Icons.check_circle_outline_rounded,
            color: Theme.of(context).colorScheme.primaryContainer,
            message: Text(tr.pasteImagePrompt),
          ),
        );
      }
      return;
    }
    // Fallback to standard text paste
    final data = await Clipboard.getData(Clipboard.kTextPlain);
    final pasted = data?.text;
    if (pasted != null && pasted.isNotEmpty) {
      final sel = _msgCtrl.selection;
      final start = sel.start >= 0 ? sel.start : _msgCtrl.text.length;
      final end = sel.end >= 0 ? sel.end : _msgCtrl.text.length;
      final next = _msgCtrl.text.replaceRange(start, end, pasted);
      _msgCtrl.text = next;
      _msgCtrl.selection = TextSelection.collapsed(offset: start + pasted.length);
    }
  }

  Future<void> _pickAndSendFiles({required FileType type, List<String>? exts}) async {
    final files = await FilePicker.pickFiles(
      type: type,
      allowedExtensions: exts,
    );
    if (files.isEmpty) return;
    final reply = _replyingTo;
    if (reply != null && mounted) {
      setState(() => _replyingTo = null);
    }
    for (final f in files) {
      final path = f.path;
      if (path != null && path.isNotEmpty) {
        await widget.controller.sendRichMessage(
          localFilePath: path,
          replyTo: reply,
        );
      }
    }
  }

  Future<void> _startVoiceRecording() async {
    final ok = await _recorder.start();
    if (!ok) {
      // Fallback: let user pick an audio file if mic is unavailable
      await _pickAndSendFiles(
        type: FileType.custom,
        exts: ['m4a', 'mp3', 'wav', 'ogg', 'opus'],
      );
      return;
    }
    setState(() => _recordSeconds = 0);
    _recordTickTimer?.cancel();
    _recordTickTimer = Timer.periodic(const Duration(seconds: 1), (_) {
      if (!mounted) return;
      setState(() => _recordSeconds = _recorder.elapsedSeconds);
    });
  }

  Future<void> _stopVoiceRecording({bool cancel = false}) async {
    _recordTickTimer?.cancel();
    _recordTickTimer = null;
    final result = await _recorder.stop(cancel: cancel);
    if (mounted) setState(() => _recordSeconds = 0);
    if (result != null && !cancel) {
      await widget.controller.sendRichMessage(
        localFilePath: result.$1,
        mediaType: 2,
        duration: result.$2,
        replyTo: _replyingTo,
      );
      if (mounted && _replyingTo != null) {
        setState(() => _replyingTo = null);
      }
    }
  }

  Future<void> _showAttachMenu(BuildContext context) async {
    final tr = AppStrings.of(context);
    final box = context.findRenderObject() as RenderBox?;
    final pos = box != null
        ? box.localToGlobal(Offset.zero)
        : const Offset(360, 560);
    final choice = await showMenu<String>(
      context: context,
      position: RelativeRect.fromLTRB(pos.dx, pos.dy - 240, pos.dx + 220, pos.dy),
      items: [
        PopupMenuItem(
          value: 'media',
          child: ListTile(
            dense: true,
            contentPadding: EdgeInsets.zero,
            leading: const Icon(Icons.photo_library_rounded, size: 19),
            title: Text(tr.attachPhotoVideo),
          ),
        ),
        PopupMenuItem(
          value: 'file',
          child: ListTile(
            dense: true,
            contentPadding: EdgeInsets.zero,
            leading: const Icon(Icons.insert_drive_file_rounded, size: 19),
            title: Text(tr.attachFile),
          ),
        ),
        PopupMenuItem(
          value: 'audio',
          child: ListTile(
            dense: true,
            contentPadding: EdgeInsets.zero,
            leading: const Icon(Icons.audio_file_rounded, size: 19),
            title: Text(tr.attachAudio),
          ),
        ),
        PopupMenuItem(
          value: 'location',
          child: ListTile(
            dense: true,
            contentPadding: EdgeInsets.zero,
            leading: const Icon(Icons.location_on_rounded, size: 19),
            title: Text(tr.attachLocation),
          ),
        ),
        PopupMenuItem(
          value: 'contact',
          child: ListTile(
            dense: true,
            contentPadding: EdgeInsets.zero,
            leading: const Icon(Icons.person_pin_rounded, size: 19),
            title: Text(tr.attachContact),
          ),
        ),
        PopupMenuItem(
          value: 'poll',
          child: ListTile(
            dense: true,
            contentPadding: EdgeInsets.zero,
            leading: const Icon(Icons.poll_rounded, size: 19),
            title: Text(tr.attachPoll),
          ),
        ),
      ],
    );
    if (!context.mounted || choice == null) return;
    switch (choice) {
      case 'media':
        await _pickAndSendFiles(
          type: FileType.custom,
          exts: ['jpg', 'jpeg', 'png', 'webp', 'gif', 'mp4', 'mov', 'mkv'],
        );
        break;
      case 'file':
        await _pickAndSendFiles(type: FileType.any);
        break;
      case 'audio':
        await _pickAndSendFiles(
          type: FileType.custom,
          exts: ['m4a', 'mp3', 'wav', 'ogg', 'opus'],
        );
        break;
      case 'location':
        final loc = await showSendLocationDialog(context);
        if (loc != null) {
          await widget.controller.sendRichMessage(
            mediaType: 5,
            lat: (loc.$1 * 1e7).round(),
            lon: (loc.$2 * 1e7).round(),
            msgInfo: loc.$3.isNotEmpty ? {'Address': loc.$3} : null,
          );
        }
        break;
      case 'contact':
        final c = await showSendContactDialog(
          context,
          widget.controller.contacts,
        );
        if (c != null) {
          await widget.controller.sendRichMessage(
            mediaType: 9,
            text: c.$1,
            msgInfo: {'Name': c.$1, 'PhoneNumber': c.$2},
          );
        }
        break;
      case 'poll':
        final poll = await showCreatePollDialog(context);
        if (poll != null) {
          await widget.controller.sendRichMessage(
            mediaType: 7,
            text: poll.$1,
            msgInfo: {
              'poll': {
                'question': poll.$1,
                'options': [
                  for (final o in poll.$2)
                    {'text': o, 'votes': 0, 'voters': <String>[]},
                ],
              },
            },
          );
        }
        break;
    }
  }

  Future<void> _showMessageContextMenu(
    BuildContext context,
    Offset globalPos,
    ViberMessage msg,
    ViberChat chat,
  ) async {
    final tr = AppStrings.of(context);
    final hasFile = msg.mediaPath.isNotEmpty && File(msg.mediaPath).existsSync();
    final hasThumb =
        msg.thumbPath.isNotEmpty && File(msg.thumbPath).existsSync();
    final canSaveMedia = hasFile ||
        hasThumb ||
        (msg.downloadId.isNotEmpty && msg.mediaType != 0);
    final canEdit = msg.isOutgoing && msg.mediaType == 0 && msg.text.isNotEmpty;
    final res = await showMenu<String>(
      context: context,
      position: RelativeRect.fromLTRB(
        globalPos.dx,
        globalPos.dy,
        globalPos.dx + 1,
        globalPos.dy + 1,
      ),
      items: [
        PopupMenuItem<String>(
          enabled: false,
          padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 2),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              for (final emoji in kQuickReactions)
                InkWell(
                  borderRadius: BorderRadius.circular(16),
                  onTap: () => Navigator.of(context).pop('react:$emoji'),
                  child: Padding(
                    padding: const EdgeInsets.symmetric(
                      horizontal: 5,
                      vertical: 4,
                    ),
                    child: Text(emoji, style: const TextStyle(fontSize: 18)),
                  ),
                ),
            ],
          ),
        ),
        const PopupMenuDivider(height: 6),
        PopupMenuItem(
          value: 'reply',
          child: ListTile(
            dense: true,
            contentPadding: EdgeInsets.zero,
            leading: const Icon(Icons.reply_rounded, size: 18),
            title: Text(tr.actionReply),
          ),
        ),
        PopupMenuItem(
          value: 'forward',
          child: ListTile(
            dense: true,
            contentPadding: EdgeInsets.zero,
            leading: const Icon(Icons.forward_rounded, size: 18),
            title: Text(tr.actionForward),
          ),
        ),
        if (canEdit)
          PopupMenuItem(
            value: 'edit',
            child: ListTile(
              dense: true,
              contentPadding: EdgeInsets.zero,
              leading: const Icon(Icons.edit_rounded, size: 18),
              title: Text(tr.actionEdit),
            ),
          ),
        PopupMenuItem(
          value: 'pin',
          child: ListTile(
            dense: true,
            contentPadding: EdgeInsets.zero,
            leading: Icon(
              msg.isPinned ? Icons.push_pin_rounded : Icons.push_pin_outlined,
              size: 18,
            ),
            title: Text(msg.isPinned ? tr.actionUnpin : tr.actionPin),
          ),
        ),
        if (msg.text.isNotEmpty)
          PopupMenuItem(
            value: 'copy',
            child: ListTile(
              dense: true,
              contentPadding: EdgeInsets.zero,
              leading: const Icon(Icons.copy_rounded, size: 18),
              title: Text(tr.actionCopy),
            ),
          ),
        if (msg.editHistory.isNotEmpty)
          PopupMenuItem(
            value: 'edit_history',
            child: ListTile(
              dense: true,
              contentPadding: EdgeInsets.zero,
              leading: const Icon(Icons.history_rounded, size: 18),
              title: Text(tr.actionEditHistory),
            ),
          ),
        if (canSaveMedia)
          PopupMenuItem(
            value: 'save',
            child: ListTile(
              dense: true,
              contentPadding: EdgeInsets.zero,
              leading: const Icon(Icons.save_alt_rounded, size: 18),
              title: Text(tr.actionSaveAs),
            ),
          ),
        PopupMenuItem(
          value: 'delete',
          child: ListTile(
            dense: true,
            contentPadding: EdgeInsets.zero,
            leading: Icon(
              Icons.delete_outline_rounded,
              size: 18,
              color: Theme.of(context).colorScheme.error,
            ),
            title: Text(
              tr.actionDelete,
              style: TextStyle(color: Theme.of(context).colorScheme.error),
            ),
          ),
        ),
      ],
    );
    if (!context.mounted || res == null) return;
    if (res.startsWith('react:')) {
      widget.controller.toggleReaction(msg, res.substring(6));
      return;
    }
    switch (res) {
      case 'reply':
        setState(() {
          _editingMessage = null;
          _replyingTo = msg;
        });
        _msgFocus.requestFocus();
        break;
      case 'forward':
        final targetId = await showForwardMessageDialog(
          context,
          widget.controller.chats,
        );
        if (targetId != null && targetId.isNotEmpty) {
          widget.controller.forwardMessage(msg, targetId);
        }
        break;
      case 'edit':
        setState(() {
          _replyingTo = null;
          _editingMessage = msg;
        });
        _msgCtrl.text = msg.text;
        _msgCtrl.selection = TextSelection.collapsed(offset: msg.text.length);
        _msgFocus.requestFocus();
        break;
      case 'pin':
        widget.controller.pinMessage(msg, pinned: !msg.isPinned);
        break;
      case 'copy':
        await Clipboard.setData(ClipboardData(text: msg.text));
        if (context.mounted) {
          LiquidToast.show(
            LiquidToast(
              icon: Icons.copy_rounded,
              color: Theme.of(context).colorScheme.primaryContainer,
              message: Text(tr.copiedToast),
            ),
          );
        }
        break;
      case 'edit_history':
        await _showEditHistoryDialog(context, msg);
        break;
      case 'save':
        final sourcePath = hasFile ? msg.mediaPath : (hasThumb ? msg.thumbPath : '');
        if (sourcePath.isEmpty) {
          widget.controller.ensureMediaDownloaded(msg);
          if (context.mounted) {
            LiquidToast.show(
              LiquidToast(
                icon: Icons.download_rounded,
                color: Theme.of(context).colorScheme.primaryContainer,
                message: Text(tr.updateDownloading),
              ),
            );
          }
          break;
        }
        final suggested = ViberMessageContent.extractFileName(msg);
        final rawBytes = await File(sourcePath).readAsBytes();
        final savedUri = await FilePicker.saveFile(
          fileName: suggested.isNotEmpty ? suggested : 'vitter_file',
          bytes: rawBytes,
        );
        if (savedUri != null && context.mounted) {
          LiquidToast.show(
            LiquidToast(
              icon: Icons.check_circle_outline_rounded,
              color: Theme.of(context).colorScheme.primaryContainer,
              message: Text(tr.savedToast),
            ),
          );
        }
        break;
      case 'delete':
        final mode = await showDialog<String>(
          context: context,
          builder: (ctx) => AlertDialog(
            title: Text(tr.deleteMessageTitle),
            actions: [
              TextButton(
                onPressed: () => Navigator.of(ctx).pop(),
                child: Text(tr.cancelLabel),
              ),
              TextButton(
                onPressed: () => Navigator.of(ctx).pop('me'),
                child: Text(tr.actionDeleteForMe),
              ),
              if (msg.isOutgoing)
                FilledButton(
                  onPressed: () => Navigator.of(ctx).pop('all'),
                  child: Text(tr.actionDeleteForAll),
                ),
            ],
          ),
        );
        if (mode == 'me') {
          widget.controller.deleteMessage(msg, forEveryone: false);
        } else if (mode == 'all') {
          widget.controller.deleteMessage(msg, forEveryone: true);
        }
        break;
    }
  }

  String _formatEditHistoryTime(int ms) {
    if (ms <= 0) return '';
    final dt = DateTime.fromMillisecondsSinceEpoch(ms).toLocal();
    final dd = dt.day.toString().padLeft(2, '0');
    final mm = dt.month.toString().padLeft(2, '0');
    final hh = dt.hour.toString().padLeft(2, '0');
    final min = dt.minute.toString().padLeft(2, '0');
    return '$dd.$mm.${dt.year} $hh:$min';
  }

  Future<void> _showEditHistoryDialog(
    BuildContext context,
    ViberMessage msg,
  ) async {
    final tr = AppStrings.of(context);
    final cs = Theme.of(context).colorScheme;
    await showDialog<void>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Row(
          children: [
            const Icon(Icons.history_rounded, size: 20),
            const SizedBox(width: 8),
            Expanded(child: Text(tr.editHistoryTitle)),
          ],
        ),
        content: SizedBox(
          width: 420,
          child: SingleChildScrollView(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              mainAxisSize: MainAxisSize.min,
              children: [
                Container(
                  padding: const EdgeInsets.all(10),
                  decoration: BoxDecoration(
                    color: cs.primaryContainer.withValues(alpha: 0.45),
                    borderRadius: BorderRadius.circular(10),
                  ),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        tr.editHistoryCurrent,
                        style: TextStyle(
                          fontSize: 11,
                          fontWeight: FontWeight.w600,
                          color: cs.primary,
                        ),
                      ),
                      const SizedBox(height: 4),
                      SelectableText(
                        msg.text,
                        style: const TextStyle(fontSize: 13.5),
                      ),
                    ],
                  ),
                ),
                const SizedBox(height: 10),
                for (int i = msg.editHistory.length - 1; i >= 0; i--) ...[
                  Container(
                    margin: const EdgeInsets.only(bottom: 8),
                    padding: const EdgeInsets.all(10),
                    decoration: BoxDecoration(
                      color: cs.surfaceContainerHighest.withValues(alpha: 0.6),
                      borderRadius: BorderRadius.circular(10),
                    ),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Row(
                          mainAxisAlignment: MainAxisAlignment.spaceBetween,
                          children: [
                            Text(
                              '${tr.editHistoryPrevious} #${i + 1}',
                              style: TextStyle(
                                fontSize: 11,
                                fontWeight: FontWeight.w500,
                                color: cs.onSurfaceVariant,
                              ),
                            ),
                            if (msg.editHistory[i].editedAtMs > 0)
                              Text(
                                _formatEditHistoryTime(
                                  msg.editHistory[i].editedAtMs,
                                ),
                                style: TextStyle(
                                  fontSize: 11,
                                  color: cs.onSurfaceVariant,
                                  fontFeatures: const [
                                    FontFeature.tabularFigures(),
                                  ],
                                ),
                              ),
                          ],
                        ),
                        const SizedBox(height: 4),
                        SelectableText(
                          msg.editHistory[i].body,
                          style: const TextStyle(fontSize: 13.5),
                        ),
                      ],
                    ),
                  ),
                ],
              ],
            ),
          ),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(),
            child: Text(tr.closeLabel),
          ),
        ],
      ),
    );
  }

  Future<void> _showChatContextMenu(
    BuildContext context,
    Offset globalPos,
    ViberChat chat,
  ) async {
    final tr = AppStrings.of(context);
    final res = await showMenu<String>(
      context: context,
      position: RelativeRect.fromLTRB(
        globalPos.dx,
        globalPos.dy,
        globalPos.dx + 1,
        globalPos.dy + 1,
      ),
      items: [
        PopupMenuItem(
          value: 'pin',
          child: Text(chat.isPinned ? tr.unpinChat : tr.pinChat),
        ),
        PopupMenuItem(
          value: 'mute',
          child: Text(
            chat.isMuted ? tr.unmuteNotifications : tr.muteNotifications,
          ),
        ),
        PopupMenuItem(
          value: 'archive',
          child: Text(chat.isArchived ? tr.actionUnarchive : tr.actionArchive),
        ),
        PopupMenuItem(value: 'clear', child: Text(tr.actionClearHistory)),
        if (!chat.isMyNotes)
          PopupMenuItem(
            value: 'delete',
            child: Text(
              tr.actionDeleteChat,
              style: TextStyle(color: Theme.of(context).colorScheme.error),
            ),
          ),
      ],
    );
    if (!context.mounted || res == null) return;
    switch (res) {
      case 'pin':
        widget.controller.toggleChatPinned(chat);
        break;
      case 'mute':
        widget.controller.toggleChatMuted(chat);
        break;
      case 'archive':
        widget.controller.setChatArchived(chat, !chat.isArchived);
        break;
      case 'clear':
        widget.controller.clearChatHistory(chat);
        break;
      case 'delete':
        widget.controller.deleteChat(chat);
        break;
    }
  }

  String _formatOnlineSubtitle(ViberOnlineStatus st, AppStrings tr) {
    if (st.isOnline) return tr.onlineNowLabel;
    if (st.lastOnlineMs <= 0) return tr.offlineLabel;
    final dt = DateTime.fromMillisecondsSinceEpoch(st.lastOnlineMs).toLocal();
    final now = DateTime.now();
    final hh = dt.hour.toString().padLeft(2, '0');
    final mm = dt.minute.toString().padLeft(2, '0');
    if (dt.year == now.year && dt.month == now.month && dt.day == now.day) {
      return tr.lastSeenLabel('$hh:$mm');
    }
    final dd = dt.day.toString().padLeft(2, '0');
    final mo = dt.month.toString().padLeft(2, '0');
    return tr.lastSeenLabel('$dd.$mo $hh:$mm');
  }

  Widget _withOnlineDot(
    Widget avatar,
    bool isOnline,
    ViberColors viber,
    Color ringColor, {
    double dotSize = 11,
  }) {
    if (!isOnline) return avatar;
    return Stack(
      clipBehavior: Clip.none,
      children: [
        avatar,
        Positioned(
          right: -0.5,
          bottom: -0.5,
          child: Container(
            width: dotSize,
            height: dotSize,
            decoration: BoxDecoration(
              color: viber.onlineGreen,
              shape: BoxShape.circle,
              border: Border.all(color: ringColor, width: 2),
            ),
          ),
        ),
      ],
    );
  }

  void _openChatInfo() {
    setState(() {
      if (_profileMode == ProfilePanelMode.chatInfo) {
        _profileMode = null;
      } else {
        _profileMode = ProfilePanelMode.chatInfo;
        _profileMember = null;
      }
    });
  }

  void _openMyProfile() {
    setState(() {
      if (_profileMode == ProfilePanelMode.myProfile) {
        _profileMode = null;
      } else {
        _profileMode = ProfilePanelMode.myProfile;
        _profileMember = null;
      }
    });
  }

  void _openMemberProfile(ViberMember member) {
    final target = member.phone.isNotEmpty ? member.phone : member.contactId;
    if (target.isNotEmpty) {
      widget.controller.refreshOnlineStatuses(
        extraPhones: [target],
        force: true,
      );
    }
    setState(() {
      _profileMode = ProfilePanelMode.memberProfile;
      _profileMember = member;
    });
  }

  void _openSenderProfile(ViberMessage msg) {
    for (final m in widget.controller.members) {
      if (m.contactId == msg.senderId || m.phone == msg.senderId) {
        _openMemberProfile(m);
        return;
      }
    }
    final c = widget.controller.lookupContact(msg.senderId);
    _openMemberProfile(
      ViberMember(
        contactId: msg.senderId,
        name: msg.senderName.isNotEmpty
            ? msg.senderName
            : (c?.name ?? msg.senderId),
        phone: c?.phoneNumber ?? '',
        avatarDownloadId: c?.avatarDownloadId ?? '',
        avatarPath: c?.avatarPath ?? '',
      ),
    );
  }

  void _runChatSearch(String query) {
    final chatId = widget.controller.selectedChatId;
    if (chatId == null || query.trim().isEmpty) {
      setState(() => _chatSearchResults = const []);
      return;
    }
    final results = widget.controller.searchInChat(chatId, query);
    setState(() => _chatSearchResults = results);
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final cs = theme.colorScheme;
    final viber = ViberColors.of(context);
    final tr = AppStrings.of(context);
    final ctrl = widget.controller;
    final sync = ctrl.syncState;
    final selectedChat = ctrl.selectedChat;
    final showRightPanel = _profileMode != null &&
        (_profileMode == ProfilePanelMode.myProfile ||
            selectedChat != null ||
            _profileMember != null);

    return Scaffold(
      backgroundColor: viber.sidebarBg,
      body: Column(
        children: [
          if (sync.active)
            _buildSyncBanner(theme, cs, tr, sync)
          else if (ctrl.needsMetadataResync && !_dismissedResyncBanner)
            _buildMetadataResyncBanner(theme, cs, tr, ctrl),
          Expanded(
            child: Row(
              children: [
                // Left sidebar pane (316px matching Rakuten Viber Desktop)
                RepaintBoundary(
                  child: SizedBox(
                  width: 316,
                  child: Container(
                    decoration: BoxDecoration(
                      color: viber.sidebarBg,
                      border: Border(
                        right: BorderSide(color: viber.hairline, width: 1),
                      ),
                    ),
                    child: Column(
                      children: [
                        _buildSidebarTopBar(theme, cs, viber, tr, ctrl),
                        _buildChatsSectionHeader(theme, cs, viber, tr, ctrl),
                        _buildSidebarFilterPills(theme, cs, viber, tr, ctrl),
                        if (ctrl.showArchived ||
                            (_sidebarTab == _SidebarTab.chats &&
                                ctrl.archivedCount > 0))
                          Padding(
                            padding: const EdgeInsets.fromLTRB(12, 0, 12, 6),
                            child: InkWell(
                              borderRadius: BorderRadius.circular(10),
                              onTap: () =>
                                  ctrl.setShowArchived(!ctrl.showArchived),
                              child: Container(
                                padding: const EdgeInsets.symmetric(
                                  horizontal: 10,
                                  vertical: 7,
                                ),
                                decoration: BoxDecoration(
                                  color: viber.searchFill,
                                  borderRadius: BorderRadius.circular(10),
                                ),
                                child: Row(
                                  children: [
                                    Icon(
                                      ctrl.showArchived
                                          ? Icons.arrow_back_rounded
                                          : Icons.archive_outlined,
                                      size: 16,
                                      color: viber.viberPurpleLight,
                                    ),
                                    const SizedBox(width: 8),
                                    Expanded(
                                      child: Text(
                                        ctrl.showArchived
                                            ? tr.backToChatsLabel
                                            : '${tr.archivedChatsLabel} (${ctrl.archivedCount})',
                                        style: theme.textTheme.labelMedium
                                            ?.copyWith(
                                          color: viber.incomingText,
                                          fontWeight: FontWeight.w500,
                                        ),
                                      ),
                                    ),
                                  ],
                                ),
                              ),
                            ),
                          ),
                        if (_globalSearchResults.isNotEmpty)
                          Container(
                            constraints: const BoxConstraints(maxHeight: 200),
                            margin: const EdgeInsets.fromLTRB(12, 0, 12, 6),
                            decoration: BoxDecoration(
                              color: viber.searchFill,
                              borderRadius: BorderRadius.circular(12),
                            ),
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.start,
                              mainAxisSize: MainAxisSize.min,
                              children: [
                                Padding(
                                  padding: const EdgeInsets.fromLTRB(
                                    10,
                                    6,
                                    10,
                                    4,
                                  ),
                                  child: Text(
                                    '${tr.globalSearchMode} (${_globalSearchResults.length})',
                                    style: theme.textTheme.labelSmall?.copyWith(
                                      color: viber.viberPurpleLight,
                                      fontWeight: FontWeight.w600,
                                    ),
                                  ),
                                ),
                                Flexible(
                                  child: ListView.builder(
                                    shrinkWrap: true,
                                    itemCount: _globalSearchResults.length > 20
                                        ? 20
                                        : _globalSearchResults.length,
                                    itemBuilder: (_, idx) {
                                      final hit = _globalSearchResults[idx];
                                      final chatTitle = ctrl.chats
                                          .where((c) => c.id == hit.chatId)
                                          .map((c) => c.isMyNotes
                                              ? tr.myNotesTitle
                                              : c.name)
                                          .firstOrNull;
                                      return ListTile(
                                        dense: true,
                                        visualDensity: VisualDensity.compact,
                                        title: Text(
                                          chatTitle ?? hit.senderName,
                                          maxLines: 1,
                                          overflow: TextOverflow.ellipsis,
                                          style: theme.textTheme.labelMedium,
                                        ),
                                        subtitle: Text(
                                          hit.text,
                                          maxLines: 1,
                                          overflow: TextOverflow.ellipsis,
                                          style: theme.textTheme.bodySmall,
                                        ),
                                        trailing: Text(
                                          hit.timestamp,
                                          style: theme.textTheme.labelSmall
                                              ?.copyWith(
                                            color: viber.incomingMuted,
                                          ),
                                        ),
                                        onTap: () => ctrl.openChat(hit.chatId),
                                      );
                                    },
                                  ),
                                ),
                              ],
                            ),
                          ),
                        Expanded(
                          child: switch (_sidebarTab) {
                            _SidebarTab.contacts =>
                              _buildContactsList(theme, cs, viber, tr),
                            _SidebarTab.business => _buildChatList(
                                theme,
                                cs,
                                viber,
                                tr,
                                ctrl.filteredBusinessChats,
                                emptyMessage: tr.noBusinessChats,
                              ),
                            _SidebarTab.chats => _buildChatList(
                                theme,
                                cs,
                                viber,
                                tr,
                                ctrl.filteredChats,
                              ),
                          },
                        ),
                      ],
                    ),
                  ),
                  ),
                ),
                // Center active conversation pane
                Expanded(
                  child: RepaintBoundary(
                    child: _buildConversationPane(theme, cs, viber, tr),
                  ),
                ),
                // Right 1:1 Viber Profile / Chat Info pane
                if (showRightPanel)
                  RepaintBoundary(
                    child: ViberProfilePanel(
                      controller: ctrl,
                      mode: _profileMode!,
                      chat: selectedChat,
                      member: _profileMember,
                      onClose: () => setState(() {
                        _profileMode = null;
                        _profileMember = null;
                      }),
                      onOpenImage: (path) => _showImageLightbox(context, path),
                      onTriggerSearch: () {
                        setState(() => _chatSearchOpen = true);
                      },
                      onOpenSettings: widget.onOpenSettings,
                      onBackToGroup: selectedChat != null
                          ? () => setState(() {
                                _profileMode = ProfilePanelMode.chatInfo;
                                _profileMember = null;
                              })
                          : null,
                      onSelectMember: _openMemberProfile,
                    ),
                  ),
              ],
            ),
          ),
        ],
      ),
    );
  }

  /// Compact Rakuten Viber Desktop top bar: user avatar + pill search + purple compose icon.
  Widget _buildSidebarTopBar(
    ThemeData theme,
    ColorScheme cs,
    ViberColors viber,
    AppStrings tr,
    VitterController ctrl,
  ) {
    final acc = ctrl.account;
    final hasAvatar = FileMediaCache.exists(acc.avatarPath);
    final initial = acc.displayName.isNotEmpty
        ? acc.displayName.characters.first.toUpperCase()
        : 'V';

    return Padding(
      padding: const EdgeInsets.fromLTRB(12, 10, 12, 10),
      child: Row(
        children: [
          MouseRegion(
            cursor: SystemMouseCursors.click,
            child: Tooltip(
              message: acc.connected ? tr.connectedToViber : tr.connectingToViber,
              child: GestureDetector(
                onTap: _openMyProfile,
                child: Stack(
                  clipBehavior: Clip.none,
                  children: [
                    hasAvatar
                        ? CircleAvatar(
                            radius: 16,
                            backgroundImage: FileMediaCache.resizedFileImage(
                              acc.avatarPath,
                              cacheWidth: 96,
                            ),
                          )
                        : CircleAvatar(
                            radius: 16,
                            backgroundColor: const Color(0xFF2E2759),
                            foregroundColor: Colors.white,
                            child: Text(
                              initial,
                              style: const TextStyle(
                                fontSize: 13,
                                fontWeight: FontWeight.w600,
                              ),
                            ),
                          ),
                    Positioned(
                      right: -1,
                      bottom: -1,
                      child: Container(
                        width: 9,
                        height: 9,
                        decoration: BoxDecoration(
                          color: acc.connected
                              ? viber.onlineGreen
                              : viber.incomingMuted,
                          shape: BoxShape.circle,
                          border: Border.all(
                            color: viber.sidebarBg,
                            width: 1.5,
                          ),
                        ),
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ),
          const SizedBox(width: 10),
          Expanded(
            child: SizedBox(
              height: 34,
              child: TextField(
                controller: _searchCtrl,
                style: TextStyle(color: viber.incomingText, fontSize: 13),
                onChanged: (q) {
                  ctrl.searchChats(q);
                  setState(() {
                    _globalSearchResults = q.trim().length >= 2
                        ? ctrl.searchAllMessages(q)
                        : const [];
                  });
                },
                decoration: InputDecoration(
                  hintText: tr.searchChats,
                  hintStyle: TextStyle(
                    color: viber.incomingMuted,
                    fontSize: 13,
                  ),
                  prefixIcon: Icon(
                    Icons.search_rounded,
                    size: 17,
                    color: viber.incomingMuted,
                  ),
                  prefixIconConstraints: const BoxConstraints(
                    minWidth: 34,
                    minHeight: 34,
                  ),
                  suffixIcon: _searchCtrl.text.isNotEmpty
                      ? IconButton(
                          padding: EdgeInsets.zero,
                          icon: Icon(
                            Icons.close_rounded,
                            size: 15,
                            color: viber.incomingMuted,
                          ),
                          onPressed: () {
                            _searchCtrl.clear();
                            ctrl.searchChats('');
                            setState(() {
                              _globalSearchResults = const [];
                            });
                          },
                        )
                      : null,
                  isDense: true,
                  contentPadding: const EdgeInsets.symmetric(
                    horizontal: 10,
                    vertical: 7,
                  ),
                  filled: true,
                  fillColor: viber.searchFill,
                  border: OutlineInputBorder(
                    borderRadius: BorderRadius.circular(18),
                    borderSide: BorderSide.none,
                  ),
                  enabledBorder: OutlineInputBorder(
                    borderRadius: BorderRadius.circular(18),
                    borderSide: BorderSide.none,
                  ),
                  focusedBorder: OutlineInputBorder(
                    borderRadius: BorderRadius.circular(18),
                    borderSide: BorderSide(
                      color: viber.viberPurple.withValues(alpha: 0.5),
                      width: 1,
                    ),
                  ),
                ),
              ),
            ),
          ),
          const SizedBox(width: 8),
          PopupMenuButton<String>(
            tooltip: tr.newGroupTitle,
            padding: EdgeInsets.zero,
            onSelected: (v) async {
              if (v == 'group') {
                final res = await showCreateGroupDialog(
                  context,
                  widget.controller.contacts,
                );
                if (res != null) {
                  widget.controller.createGroup(res.$1, res.$2);
                }
              } else if (v == 'contact') {
                final res = await showAddContactDialog(context);
                if (res != null) {
                  widget.controller.addContact(res.$1, res.$2);
                }
              } else if (v == 'link') {
                final url = await showTextInputDialog(
                  context,
                  title: tr.joinByLinkTitle,
                  hint: tr.inviteLinkHint,
                  confirmLabel: tr.openLabel,
                );
                if (url != null && url.isNotEmpty) {
                  await widget.controller.openExternalUrl(url);
                }
              }
            },
            itemBuilder: (_) => [
              PopupMenuItem(
                value: 'group',
                child: ListTile(
                  dense: true,
                  contentPadding: EdgeInsets.zero,
                  leading: const Icon(Icons.group_add_rounded, size: 18),
                  title: Text(tr.newGroupTitle),
                ),
              ),
              PopupMenuItem(
                value: 'contact',
                child: ListTile(
                  dense: true,
                  contentPadding: EdgeInsets.zero,
                  leading: const Icon(Icons.person_add_rounded, size: 18),
                  title: Text(tr.addContactTitle),
                ),
              ),
              PopupMenuItem(
                value: 'link',
                child: ListTile(
                  dense: true,
                  contentPadding: EdgeInsets.zero,
                  leading: const Icon(Icons.link_rounded, size: 18),
                  title: Text(tr.joinByLinkTitle),
                ),
              ),
            ],
            child: Container(
              width: 34,
              height: 34,
              decoration: BoxDecoration(
                color: viber.viberPurple.withValues(alpha: 0.2),
                borderRadius: BorderRadius.circular(9),
              ),
              child: Icon(
                Icons.edit_note_rounded,
                size: 19,
                color: viber.viberPurpleLight,
              ),
            ),
          ),
        ],
      ),
    );
  }

  /// "Chats (N)" section header row matching Rakuten Viber Desktop Screenshot 2.
  Widget _buildChatsSectionHeader(
    ThemeData theme,
    ColorScheme cs,
    ViberColors viber,
    AppStrings tr,
    VitterController ctrl,
  ) {
    final unreadChats = ctrl.totalUnreadChatsCount;
    return Padding(
      padding: const EdgeInsets.fromLTRB(14, 0, 8, 6),
      child: Row(
        children: [
          Text(
            tr.navChats,
            style: TextStyle(
              color: viber.incomingText,
              fontSize: 15,
              fontWeight: FontWeight.w700,
              letterSpacing: -0.1,
            ),
          ),
          if (unreadChats > 0) ...[
            const SizedBox(width: 7),
            Container(
              padding: const EdgeInsets.symmetric(horizontal: 6.5, vertical: 1.5),
              decoration: BoxDecoration(
                color: viber.viberPurple,
                borderRadius: BorderRadius.circular(10),
              ),
              child: Text(
                '$unreadChats',
                style: const TextStyle(
                  color: Colors.white,
                  fontSize: 11,
                  fontWeight: FontWeight.w700,
                  fontFeatures: [FontFeature.tabularFigures()],
                ),
              ),
            ),
          ],
          const Spacer(),
          IconButton(
            tooltip: tr.syncNow,
            visualDensity: VisualDensity.compact,
            constraints: const BoxConstraints(minWidth: 30, minHeight: 30),
            padding: const EdgeInsets.all(4),
            onPressed: ctrl.startHistorySync,
            icon: Icon(
              Icons.sync_rounded,
              size: 17,
              color: viber.incomingMuted,
            ),
          ),
          IconButton(
            tooltip: tr.markAllRead,
            visualDensity: VisualDensity.compact,
            constraints: const BoxConstraints(minWidth: 30, minHeight: 30),
            padding: const EdgeInsets.all(4),
            onPressed: ctrl.markAllChatsRead,
            icon: Icon(
              Icons.done_all_rounded,
              size: 17,
              color: viber.incomingMuted,
            ),
          ),
          IconButton(
            tooltip: tr.navSettings,
            visualDensity: VisualDensity.compact,
            constraints: const BoxConstraints(minWidth: 30, minHeight: 30),
            padding: const EdgeInsets.all(4),
            onPressed: widget.onOpenSettings,
            icon: Icon(
              Icons.settings_outlined,
              size: 17,
              color: viber.incomingMuted,
            ),
          ),
        ],
      ),
    );
  }

  /// Compact pill filter chips: All | Unread | Business | Contacts (matches Screenshot 2).
  Widget _buildSidebarFilterPills(
    ThemeData theme,
    ColorScheme cs,
    ViberColors viber,
    AppStrings tr,
    VitterController ctrl,
  ) {
    Widget pill({
      required String label,
      required bool active,
      required VoidCallback onTap,
      int badge = 0,
    }) {
      return MouseRegion(
        cursor: SystemMouseCursors.click,
        child: GestureDetector(
          onTap: onTap,
          child: AnimatedContainer(
            duration: const Duration(milliseconds: 120),
            height: 28,
            padding: const EdgeInsets.symmetric(horizontal: 12),
            decoration: BoxDecoration(
              color: active ? viber.viberPurple : viber.searchFill,
              borderRadius: BorderRadius.circular(14),
            ),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                Text(
                  label,
                  style: TextStyle(
                    color: active
                        ? Colors.white
                        : viber.incomingText.withValues(alpha: 0.85),
                    fontSize: 12.5,
                    fontWeight: active ? FontWeight.w600 : FontWeight.w500,
                  ),
                ),
                if (badge > 0) ...[
                  const SizedBox(width: 5),
                  Container(
                    padding: const EdgeInsets.symmetric(
                      horizontal: 5,
                      vertical: 0.5,
                    ),
                    decoration: BoxDecoration(
                      color: active
                          ? Colors.white.withValues(alpha: 0.24)
                          : viber.viberPurple,
                      borderRadius: BorderRadius.circular(8),
                    ),
                    child: Text(
                      '$badge',
                      style: const TextStyle(
                        color: Colors.white,
                        fontSize: 10.5,
                        fontWeight: FontWeight.w700,
                        fontFeatures: [FontFeature.tabularFigures()],
                      ),
                    ),
                  ),
                ],
              ],
            ),
          ),
        ),
      );
    }

    return SizedBox(
      height: 36,
      child: ListView(
        scrollDirection: Axis.horizontal,
        padding: const EdgeInsets.fromLTRB(12, 0, 12, 8),
        children: [
          pill(
            label: tr.allFilterLabel,
            active: _sidebarTab == _SidebarTab.chats && !ctrl.unreadOnly,
            onTap: () {
              ctrl.setUnreadOnly(false);
              setState(() => _sidebarTab = _SidebarTab.chats);
            },
          ),
          const SizedBox(width: 6),
          pill(
            label: tr.unreadFilterLabel,
            active: _sidebarTab == _SidebarTab.chats && ctrl.unreadOnly,
            badge: ctrl.totalUnreadChatsCount,
            onTap: () {
              ctrl.setUnreadOnly(true);
              setState(() => _sidebarTab = _SidebarTab.chats);
            },
          ),
          const SizedBox(width: 6),
          pill(
            label: tr.navBusiness,
            active: _sidebarTab == _SidebarTab.business,
            onTap: () {
              ctrl.setUnreadOnly(false);
              setState(() => _sidebarTab = _SidebarTab.business);
            },
          ),
          const SizedBox(width: 6),
          pill(
            label: tr.navContacts,
            active: _sidebarTab == _SidebarTab.contacts,
            onTap: () {
              setState(() => _sidebarTab = _SidebarTab.contacts);
              widget.controller.refreshOnlineStatuses(includeContacts: true);
            },
          ),
        ],
      ),
    );
  }

  Widget _buildSyncBanner(
    ThemeData theme,
    ColorScheme cs,
    AppStrings tr,
    ViberSyncState sync,
  ) {
    final viber = ViberColors.of(context);
    final pct = (sync.progress * 100).round().clamp(0, 100);
    final label =
        sync.stage.isNotEmpty ? sync.stage : tr.syncHistoryInProgress;
    return Material(
      color: viber.headerBg,
      child: Container(
        decoration: BoxDecoration(
          border: Border(bottom: BorderSide(color: viber.hairline, width: 1)),
        ),
        padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 10),
        child: Row(
          children: [
            Container(
              width: 28,
              height: 28,
              decoration: BoxDecoration(
                color: viber.viberPurple.withValues(alpha: 0.18),
                shape: BoxShape.circle,
              ),
              child: Icon(
                Icons.sync_rounded,
                color: viber.viberPurpleLight,
                size: 16,
              ),
            ),
            const SizedBox(width: 12),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                mainAxisSize: MainAxisSize.min,
                children: [
                  Row(
                    children: [
                      Expanded(
                        child: Text(
                          label,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: TextStyle(
                            color: viber.incomingText,
                            fontSize: 13,
                            fontWeight: FontWeight.w500,
                          ),
                        ),
                      ),
                      const SizedBox(width: 10),
                      Text(
                        '$pct%',
                        style: TextStyle(
                          color: viber.viberPurpleLight,
                          fontSize: 13,
                          fontWeight: FontWeight.w700,
                          fontFeatures: const [FontFeature.tabularFigures()],
                        ),
                      ),
                    ],
                  ),
                  const SizedBox(height: 6),
                  ClipRRect(
                    borderRadius: BorderRadius.circular(4),
                    child: LinearProgressIndicator(
                      minHeight: 4,
                      backgroundColor: viber.searchFill,
                      color: viber.viberPurple,
                      value: sync.progress > 0 ? sync.progress : null,
                    ),
                  ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget _buildMetadataResyncBanner(
    ThemeData theme,
    ColorScheme cs,
    AppStrings tr,
    VitterController ctrl,
  ) {
    return Material(
      color: cs.surfaceContainerHigh,
      child: Container(
        decoration: BoxDecoration(
          border: Border(
            bottom: BorderSide(color: cs.outlineVariant.withValues(alpha: 0.35)),
          ),
        ),
        padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 6),
        child: Row(
          children: [
            Icon(Icons.sync_rounded, size: 17, color: cs.primary),
            const SizedBox(width: 10),
            Expanded(
              child: Text(
                tr.resyncMetadataBanner,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: theme.textTheme.bodySmall?.copyWith(
                  color: cs.onSurface,
                ),
              ),
            ),
            const SizedBox(width: 8),
            FilledButton.tonal(
              onPressed: ctrl.startHistorySync,
              style: FilledButton.styleFrom(
                visualDensity: VisualDensity.compact,
                padding: const EdgeInsets.symmetric(horizontal: 12),
              ),
              child: Text(tr.syncNow),
            ),
            const SizedBox(width: 4),
            IconButton(
              onPressed: () => setState(() => _dismissedResyncBanner = true),
              icon: const Icon(Icons.close_rounded, size: 17),
              visualDensity: VisualDensity.compact,
            ),
          ],
        ),
      ),
    );
  }

  Widget _buildContactsList(
    ThemeData theme,
    ColorScheme cs,
    ViberColors viber,
    AppStrings tr,
  ) {
    final contacts = widget.controller.filteredContacts;
    if (contacts.isEmpty) {
      return Center(
        child: Padding(
          padding: const EdgeInsets.all(24),
          child: Text(
            tr.noParticipants,
            style: theme.textTheme.bodyMedium?.copyWith(
              color: viber.incomingMuted,
            ),
          ),
        ),
      );
    }

    return ListView.builder(
      padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 4),
      itemCount: contacts.length,
      itemBuilder: (context, index) {
        final c = contacts[index];
        final displayName = c.name.isNotEmpty
            ? c.name
            : (widget.controller.hideOthersPhones
                ? tr.phoneHiddenLabel
                : c.phoneNumber);
        final initial = displayName.isNotEmpty
            ? displayName.characters.first.toUpperCase()
            : '?';
        final hasAvatar = FileMediaCache.exists(c.avatarPath);
        final contactKey = c.phoneNumber.isNotEmpty
            ? c.phoneNumber
            : (c.memberId.isNotEmpty ? c.memberId : c.id);
        final onlineStatus = widget.controller.onlineStatusFor(contactKey);
        final onlineStr = onlineStatus != null
            ? _formatOnlineSubtitle(onlineStatus, tr)
            : '';
        final showPhone = !widget.controller.hideOthersPhones &&
            _isReadablePhone(c.phoneNumber) &&
            c.phoneNumber != displayName;
        final phoneFormatted = c.phoneNumber.startsWith('+')
            ? c.phoneNumber
            : '+${c.phoneNumber}';
        final avatarWidget = hasAvatar
            ? CircleAvatar(
                radius: 21,
                backgroundImage: FileMediaCache.resizedFileImage(
                  c.avatarPath,
                  cacheWidth: 96,
                ),
              )
            : CircleAvatar(
                radius: 21,
                backgroundColor: viber.searchFill,
                foregroundColor: viber.incomingText,
                child: Text(
                  initial,
                  style: const TextStyle(
                    fontWeight: FontWeight.w600,
                  ),
                ),
              );
        final radius = BorderRadius.circular(10);
        return Padding(
          padding: const EdgeInsets.symmetric(vertical: 1.5),
          child: MouseRegion(
            cursor: SystemMouseCursors.click,
            child: Material(
              color: Colors.transparent,
              borderRadius: radius,
              child: InkWell(
                borderRadius: radius,
                hoverColor: viber.hoverChatBg,
                onTap: () {
                  setState(() => _sidebarTab = _SidebarTab.chats);
                  widget.controller.openContactChat(c);
                },
                child: Padding(
                  padding: const EdgeInsets.symmetric(
                    horizontal: 10,
                    vertical: 8,
                  ),
                  child: Row(
                    children: [
                      _withOnlineDot(
                        avatarWidget,
                        onlineStatus?.isOnline == true,
                        viber,
                        viber.sidebarBg,
                      ),
                      const SizedBox(width: 12),
                      Expanded(
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Text(
                              displayName,
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: TextStyle(
                                color: viber.incomingText,
                                fontSize: 13.5,
                                fontWeight: FontWeight.w600,
                              ),
                            ),
                            if (onlineStr.isNotEmpty)
                              Text(
                                onlineStr,
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                                style: TextStyle(
                                  color: onlineStatus?.isOnline == true
                                      ? viber.onlineGreen
                                      : viber.incomingMuted,
                                  fontSize: 12,
                                  fontWeight: onlineStatus?.isOnline == true
                                      ? FontWeight.w500
                                      : FontWeight.w400,
                                ),
                              )
                            else if (showPhone)
                              Text(
                                phoneFormatted,
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                                style: TextStyle(
                                  color: viber.incomingMuted,
                                  fontSize: 12,
                                  fontFeatures: const [
                                    FontFeature.tabularFigures(),
                                  ],
                                ),
                              ),
                          ],
                        ),
                      ),
                    ],
                  ),
                ),
              ),
            ),
          ),
        );
      },
    );
  }

  /// Translates raw `[Photo]`/`[Video]`/`[File]`/`[URL]` previews into clean Rakuten Viber
  /// icon + human-readable preview label (matching Screenshot 2).
  (IconData?, String) _formatChatPreview(ViberChat chat, AppStrings tr) {
    final raw = chat.lastMessage.trim();
    if (raw.isEmpty) {
      return (
        null,
        chat.isGroup && chat.memberCount > 0
            ? tr.participantsCount(chat.memberCount)
            : ' ',
      );
    }
    String tail = raw;
    String prefix = '';
    final colonIdx = raw.indexOf(': ');
    if (colonIdx > 0 && colonIdx < 36) {
      final candidate = raw.substring(colonIdx + 2).trim();
      if ((candidate.startsWith('[') && candidate.endsWith(']')) ||
          ViberMessageContent.isCustomStickerUrlText(candidate)) {
        prefix = '${raw.substring(0, colonIdx)}: ';
        tail = candidate;
      }
    }
    if (ViberMessageContent.isCustomStickerUrlText(tail)) {
      return (
        Icons.sticky_note_2_outlined,
        '$prefix${tr.stickerMessagePreview}',
      );
    }
    if (tail.startsWith('[')) {
      final extracted = ViberMessageContent.extractFormattedPreviewText(tail);
      if (extracted != null && extracted.isNotEmpty) {
        return (null, '$prefix$extracted');
      }
      if (tail.contains('"Type"') || tail.contains('"type"')) {
        return (Icons.article_outlined, '$prefix${tr.businessMessagePreview}');
      }
    }
    return switch (tail) {
      '[Formatted message]' => (
          Icons.article_outlined,
          '$prefix${tr.businessMessagePreview}',
        ),
      '[Photo]' => (Icons.photo_outlined, '$prefix${tr.photoMessagePreview}'),
      '[Video]' => (
          Icons.play_circle_outline_rounded,
          '$prefix${tr.videoMessagePreview}',
        ),
      '[Video note]' => (
          Icons.videocam_outlined,
          '$prefix${tr.videoMessagePreview}',
        ),
      '[File]' => (
          Icons.insert_drive_file_outlined,
          '$prefix${tr.fileMessagePreview}',
        ),
      '[Voice message]' => (
          Icons.mic_none_rounded,
          '$prefix${tr.voiceMessagePreview}',
        ),
      '[Sticker]' => (
          Icons.sticky_note_2_outlined,
          '$prefix${tr.stickerMessagePreview}',
        ),
      '[GIF]' => (Icons.gif_box_outlined, '$prefix${tr.gifMessagePreview}'),
      '[Location]' => (
          Icons.location_on_outlined,
          '$prefix${tr.locationMessagePreview}',
        ),
      '[Contact]' => (
          Icons.person_outline_rounded,
          '$prefix${tr.contactMessagePreview}',
        ),
      '[URL]' => (Icons.link_rounded, '$prefix${tr.linkMessagePreview}'),
      _ => (null, raw),
    };
  }

  Widget _buildChatList(
    ThemeData theme,
    ColorScheme cs,
    ViberColors viber,
    AppStrings tr,
    List<ViberChat> chats, {
    String? emptyMessage,
  }) {
    if (chats.isEmpty) {
      final ctrl = widget.controller;
      final isFiltered = ctrl.unreadOnly ||
          ctrl.searchQuery.trim().isNotEmpty ||
          ctrl.showArchived ||
          ctrl.chats.isNotEmpty;
      if (emptyMessage != null || isFiltered) {
        final IconData emptyIcon;
        final String resolvedEmpty;
        if (emptyMessage != null) {
          emptyIcon = Icons.storefront_rounded;
          resolvedEmpty = emptyMessage;
        } else if (ctrl.searchQuery.trim().isNotEmpty) {
          emptyIcon = Icons.search_off_rounded;
          resolvedEmpty = tr.noSearchMatches;
        } else if (ctrl.unreadOnly) {
          emptyIcon = Icons.mark_chat_read_outlined;
          resolvedEmpty = tr.noUnreadChats;
        } else if (ctrl.showArchived) {
          emptyIcon = Icons.archive_outlined;
          resolvedEmpty = tr.noArchivedChats;
        } else {
          emptyIcon = Icons.chat_bubble_outline_rounded;
          resolvedEmpty = tr.noMessagesYet;
        }
        return Center(
          child: Padding(
            padding: const EdgeInsets.all(24),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                Icon(
                  emptyIcon,
                  size: 34,
                  color: viber.incomingMuted.withValues(alpha: 0.65),
                ),
                const SizedBox(height: 10),
                Text(
                  resolvedEmpty,
                  style: TextStyle(
                    color: viber.incomingMuted,
                    fontSize: 13.5,
                  ),
                  textAlign: TextAlign.center,
                ),
              ],
            ),
          ),
        );
      }
      return Center(
        child: Padding(
          padding: const EdgeInsets.all(24),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              Icon(Icons.sync_rounded, size: 36, color: viber.viberPurpleLight),
              const SizedBox(height: 12),
              Text(
                tr.syncHistoryTitle,
                style: theme.textTheme.titleMedium,
                textAlign: TextAlign.center,
              ),
              const SizedBox(height: 6),
              Text(
                tr.syncHistoryDesc,
                style: theme.textTheme.bodySmall?.copyWith(
                  color: viber.incomingMuted,
                ),
                textAlign: TextAlign.center,
              ),
              const SizedBox(height: 14),
              FilledButton.icon(
                onPressed: widget.controller.startHistorySync,
                icon: const Icon(Icons.sync_rounded, size: 18),
                label: Text(tr.syncHistoryStart),
              ),
            ],
          ),
        ),
      );
    }

    return ListView.builder(
      padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 2),
      itemCount: chats.length,
      itemBuilder: (context, index) {
        final chat = chats[index];
        final selected = chat.id == widget.controller.selectedChatId;
        final typing = widget.controller.typingSenderFor(chat.id);
        final radius = BorderRadius.circular(10);
        final (previewIcon, formattedPreview) = _formatChatPreview(chat, tr);
        final draft = widget.controller.draftFor(chat.id);
        final hasDraft = draft.trim().isNotEmpty;

        return Padding(
          padding: const EdgeInsets.symmetric(vertical: 1.5),
          child: MouseRegion(
            cursor: SystemMouseCursors.click,
            child: Material(
              color: selected ? viber.selectedChatBg : Colors.transparent,
              borderRadius: radius,
              child: GestureDetector(
                onSecondaryTapDown: (d) =>
                    _showChatContextMenu(context, d.globalPosition, chat),
                child: InkWell(
                  borderRadius: radius,
                  hoverColor: viber.hoverChatBg,
                  highlightColor: viber.selectedChatBg.withValues(alpha: 0.6),
                  splashColor: viber.viberPurple.withValues(alpha: 0.12),
                  onTap: () => widget.controller.openChat(chat.id),
                  child: Padding(
                    padding: const EdgeInsets.symmetric(
                      horizontal: 8,
                      vertical: 8,
                    ),
                    child: Row(
                      children: [
                        _withOnlineDot(
                          _buildAvatar(chat, viber, radius: 22),
                          !chat.isGroup &&
                              !chat.isBusiness &&
                              !chat.isMyNotes &&
                              widget.controller
                                      .onlineStatusFor(chat.peerNumber)
                                      ?.isOnline ==
                                  true,
                          viber,
                          selected ? viber.selectedChatBg : viber.sidebarBg,
                          dotSize: 12,
                        ),
                        const SizedBox(width: 11),
                        Expanded(
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Row(
                                children: [
                                  Expanded(
                                    child: Row(
                                      children: [
                                        Flexible(
                                          child: Text(
                                            chat.isMyNotes
                                                ? tr.myNotesTitle
                                                : chat.name,
                                            maxLines: 1,
                                            overflow: TextOverflow.ellipsis,
                                            style: TextStyle(
                                              color: viber.incomingText,
                                              fontSize: 13.5,
                                              fontWeight: FontWeight.w600,
                                            ),
                                          ),
                                        ),
                                        if (chat.isBusiness) ...[
                                          const SizedBox(width: 4),
                                          Icon(
                                            Icons.verified_rounded,
                                            size: 14,
                                            color: viber.verifiedBlue,
                                          ),
                                        ],
                                      ],
                                    ),
                                  ),
                                  if (chat.isMuted) ...[
                                    const SizedBox(width: 4),
                                    Icon(
                                      Icons.volume_off_rounded,
                                      size: 13,
                                      color: viber.incomingMuted
                                          .withValues(alpha: 0.7),
                                    ),
                                  ],
                                  if (chat.isPinned) ...[
                                    const SizedBox(width: 4),
                                    Icon(
                                      Icons.push_pin_rounded,
                                      size: 12,
                                      color: viber.incomingMuted
                                          .withValues(alpha: 0.7),
                                    ),
                                  ],
                                  if (chat.timestamp.isNotEmpty) ...[
                                    const SizedBox(width: 6),
                                    Text(
                                      chat.timestamp,
                                      style: TextStyle(
                                        color: chat.unreadCount > 0
                                            ? viber.viberPurpleLight
                                            : viber.incomingMuted,
                                        fontSize: 11,
                                        fontWeight: chat.unreadCount > 0
                                            ? FontWeight.w600
                                            : FontWeight.w400,
                                        fontFeatures: const [
                                          FontFeature.tabularFigures(),
                                        ],
                                      ),
                                    ),
                                  ],
                                ],
                              ),
                              const SizedBox(height: 3),
                              Row(
                                children: [
                                  if (typing == null &&
                                      !hasDraft &&
                                      previewIcon != null) ...[
                                    Icon(
                                      previewIcon,
                                      size: 14,
                                      color: viber.incomingMuted,
                                    ),
                                    const SizedBox(width: 4),
                                  ],
                                  Expanded(
                                    child: Text(
                                      typing != null
                                          ? tr.typingLabel(typing)
                                          : hasDraft
                                              ? '${tr.draftPrefix}${draft.trim()}'
                                              : formattedPreview,
                                      maxLines: 1,
                                      overflow: TextOverflow.ellipsis,
                                      style: TextStyle(
                                        color: typing != null
                                            ? viber.viberPurpleLight
                                            : (hasDraft
                                                ? viber.dangerRed
                                                : (chat.unreadCount > 0
                                                    ? viber.incomingText
                                                        .withValues(alpha: 0.9)
                                                    : viber.incomingMuted)),
                                        fontSize: 12.5,
                                        fontWeight: chat.unreadCount > 0 &&
                                                typing == null &&
                                                !hasDraft
                                            ? FontWeight.w500
                                            : FontWeight.w400,
                                        fontStyle: typing != null
                                            ? FontStyle.italic
                                            : FontStyle.normal,
                                      ),
                                    ),
                                  ),
                                  if (chat.unreadCount > 0) ...[
                                    const SizedBox(width: 6),
                                    Container(
                                      constraints: const BoxConstraints(
                                        minWidth: 20,
                                        minHeight: 20,
                                      ),
                                      alignment: Alignment.center,
                                      padding: const EdgeInsets.symmetric(
                                        horizontal: 6,
                                        vertical: 1.5,
                                      ),
                                      decoration: BoxDecoration(
                                        color: chat.isMuted
                                            ? const Color(0xFF44444F)
                                            : viber.viberPurple,
                                        borderRadius: BorderRadius.circular(10),
                                      ),
                                      child: Text(
                                        '${chat.unreadCount}',
                                        style: const TextStyle(
                                          color: Colors.white,
                                          fontSize: 11,
                                          fontWeight: FontWeight.w700,
                                          fontFeatures: [
                                            FontFeature.tabularFigures(),
                                          ],
                                        ),
                                      ),
                                    ),
                                  ],
                                ],
                              ),
                            ],
                          ),
                        ),
                      ],
                    ),
                  ),
                ),
              ),
            ),
          ),
        );
      },
    );
  }

  Widget _buildAvatar(ViberChat chat, ViberColors viber, {double radius = 20}) {
    if (chat.isMyNotes) {
      return Container(
        width: radius * 2,
        height: radius * 2,
        decoration: const BoxDecoration(
          shape: BoxShape.circle,
          gradient: LinearGradient(
            begin: Alignment.topLeft,
            end: Alignment.bottomRight,
            colors: [Color(0xFF8471FF), Color(0xFF5D48E0)],
          ),
        ),
        child: Icon(
          Icons.checklist_rounded,
          size: radius * 1.05,
          color: Colors.white,
        ),
      );
    }
    if (FileMediaCache.exists(chat.avatarPath)) {
      return CircleAvatar(
        radius: radius,
        backgroundImage: FileMediaCache.resizedFileImage(
          chat.avatarPath,
          cacheWidth: (radius * 4).round(),
        ),
      );
    }
    if (chat.isBusiness) {
      return CircleAvatar(
        radius: radius,
        backgroundColor: const Color(0xFF1F2A3E),
        foregroundColor: viber.verifiedBlue,
        child: Icon(Icons.storefront_rounded, size: radius * 0.95),
      );
    }
    final initial =
        chat.name.isNotEmpty ? chat.name.characters.first.toUpperCase() : '?';
    return CircleAvatar(
      radius: radius,
      backgroundColor: const Color(0xFF33333D),
      foregroundColor: Colors.white.withValues(alpha: 0.9),
      child: Text(
        initial,
        style: TextStyle(
          fontSize: radius * 0.78,
          fontWeight: FontWeight.w600,
        ),
      ),
    );
  }

  /// Resolves the 30px circular sender avatar for incoming group messages (Screenshot 1).
  Widget _buildSenderAvatar(ViberMessage msg, ViberColors viber) {
    String path = '';
    for (final m in widget.controller.members) {
      if (m.contactId == msg.senderId || m.phone == msg.senderId) {
        if (FileMediaCache.exists(m.avatarPath)) {
          path = m.avatarPath;
        }
        break;
      }
    }
    if (path.isEmpty) {
      final c = widget.controller.lookupContact(msg.senderId);
      if (c != null && FileMediaCache.exists(c.avatarPath)) {
        path = c.avatarPath;
      }
    }
    final initial = msg.senderName.isNotEmpty
        ? msg.senderName.characters.first.toUpperCase()
        : '?';
    return MouseRegion(
      cursor: SystemMouseCursors.click,
      child: GestureDetector(
        onTap: () => _openSenderProfile(msg),
        child: path.isNotEmpty
            ? CircleAvatar(
                radius: 15,
                backgroundImage: FileMediaCache.resizedFileImage(
                  path,
                  cacheWidth: 72,
                ),
              )
            : CircleAvatar(
                radius: 15,
                backgroundColor: const Color(0xFF383842),
                foregroundColor: Colors.white.withValues(alpha: 0.88),
                child: Text(
                  initial,
                  style: const TextStyle(
                    fontSize: 12.5,
                    fontWeight: FontWeight.w600,
                  ),
                ),
              ),
      ),
    );
  }

  /// Builds the bottom-right timestamp + delivery/read ticks widget (reused inside
  /// text bubbles AND inside the translucent pill overlay on full-bleed photos).
  Widget _buildTimestampRow(
    ViberMessage msg,
    ViberColors viber,
    AppStrings tr, {
    bool onPhotoOverlay = false,
  }) {
    final textColor = onPhotoOverlay
        ? Colors.white.withValues(alpha: 0.92)
        : (msg.isOutgoing ? viber.outgoingMuted : viber.incomingMuted);

    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        if (msg.isPinned) ...[
          Icon(Icons.push_pin_rounded, size: 11, color: textColor),
          const SizedBox(width: 4),
        ],
        if (msg.isEdited) ...[
          if (msg.editHistory.isNotEmpty)
            MouseRegion(
              cursor: SystemMouseCursors.click,
              child: GestureDetector(
                onTap: () => _showEditHistoryDialog(context, msg),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Icon(Icons.history_rounded, size: 11, color: textColor),
                    const SizedBox(width: 2),
                    Text(
                      tr.editedLabel,
                      style: TextStyle(
                        color: textColor,
                        fontSize: 11,
                        fontStyle: FontStyle.italic,
                        decoration: TextDecoration.underline,
                        decorationColor: textColor.withValues(alpha: 0.6),
                      ),
                    ),
                  ],
                ),
              ),
            )
          else
            Text(
              tr.editedLabel,
              style: TextStyle(
                color: textColor,
                fontSize: 11,
                fontStyle: FontStyle.italic,
              ),
            ),
          const SizedBox(width: 4),
        ],
        if (msg.timestamp.isNotEmpty)
          Text(
            msg.timestamp,
            style: TextStyle(
              color: textColor,
              fontSize: 11,
              fontFeatures: const [FontFeature.tabularFigures()],
            ),
          ),
        if (msg.isOutgoing) ...[
          const SizedBox(width: 4),
          if (msg.status < 0) ...[
            Icon(
              Icons.error_outline_rounded,
              size: 13,
              color: onPhotoOverlay ? const Color(0xFFFF8A80) : Colors.white,
            ),
            const SizedBox(width: 3),
            Text(
              tr.notSentLabel,
              style: TextStyle(
                color: onPhotoOverlay ? const Color(0xFFFF8A80) : Colors.white,
                fontSize: 11,
                fontWeight: FontWeight.w600,
              ),
            ),
          ] else if (msg.status == 0)
            Tooltip(
              message: tr.sendingLabel,
              child: Icon(
                Icons.schedule_rounded,
                size: 12.5,
                color: textColor,
              ),
            )
          else
            Icon(
              msg.status >= 2 ? Icons.done_all_rounded : Icons.done_rounded,
              size: 14,
              color: msg.status >= 3 ? viber.readCyan : textColor,
            ),
        ],
      ],
    );
  }

  static bool _isReadablePhone(String s) {
    final bare = s.startsWith('+') ? s.substring(1) : s;
    return bare.length >= 6 &&
        bare.length <= 16 &&
        RegExp(r'^\d+$').hasMatch(bare);
  }

  static DateTime? _msgDate(int rawTs) {
    if (rawTs <= 0) return null;
    final ms = rawTs > 100000000000 ? rawTs : rawTs * 1000;
    return DateTime.fromMillisecondsSinceEpoch(ms).toLocal();
  }

  static bool _isSameDay(DateTime? a, DateTime? b) {
    if (a == null || b == null) return true;
    return a.year == b.year && a.month == b.month && a.day == b.day;
  }

  String _formatDateDivider(DateTime dt, AppStrings tr) {
    final now = DateTime.now();
    final today = DateTime(now.year, now.month, now.day);
    final target = DateTime(dt.year, dt.month, dt.day);
    final diff = today.difference(target).inDays;
    if (diff == 0) return tr.todayLabel;
    if (diff == 1) return tr.yesterdayLabel;
    final dd = dt.day.toString().padLeft(2, '0');
    final mo = dt.month.toString().padLeft(2, '0');
    return '$dd.$mo.${dt.year}';
  }

  void _showImageLightbox(BuildContext context, String imagePath) {
    final isNetwork =
        imagePath.startsWith('http://') || imagePath.startsWith('https://');
    showDialog<void>(
      context: context,
      builder: (ctx) => Dialog(
        backgroundColor: Colors.transparent,
        insetPadding: const EdgeInsets.all(24),
        child: Stack(
          alignment: Alignment.topRight,
          children: [
            ClipRRect(
              borderRadius: BorderRadius.circular(16),
              child: InteractiveViewer(
                minScale: 0.5,
                maxScale: 4.0,
                child: isNetwork
                    ? Image.network(imagePath, fit: BoxFit.contain)
                    : Image.file(File(imagePath), fit: BoxFit.contain),
              ),
            ),
            Padding(
              padding: const EdgeInsets.all(8),
              child: IconButton.filledTonal(
                onPressed: () => Navigator.of(ctx).pop(),
                icon: const Icon(Icons.close_rounded),
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget _buildConversationPane(
    ThemeData theme,
    ColorScheme cs,
    ViberColors viber,
    AppStrings tr,
  ) {
    final chat = widget.controller.selectedChat;
    if (chat == null) {
      return ViberDoodleBackground(
        enabled: widget.controller.showChatWallpaper,
        child: Center(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              Icon(
                Icons.chat_bubble_outline_rounded,
                size: 48,
                color: viber.incomingMuted.withValues(alpha: 0.6),
              ),
              const SizedBox(height: 12),
              Text(
                tr.selectChatPrompt,
                style: theme.textTheme.bodyLarge?.copyWith(
                  color: viber.incomingMuted,
                ),
              ),
            ],
          ),
        ),
      );
    }

    final isSearching =
        _chatSearchOpen && _chatSearchCtrl.text.trim().isNotEmpty;
    final rawMessages =
        isSearching ? _chatSearchResults : widget.controller.messages;
    final messages = chat.isMyNotes && widget.controller.hideCompletedNotes
        ? rawMessages.where((m) => !m.noteChecked).toList()
        : rawMessages;
    final membersCount = widget.controller.members.isNotEmpty
        ? widget.controller.members.length
        : chat.memberCount;
    final typing = widget.controller.typingSenderFor(chat.id);
    final contact =
        !chat.isGroup ? widget.controller.lookupContact(chat.peerNumber) : null;
    final readablePhone = _isReadablePhone(chat.peerNumber)
        ? chat.peerNumber
        : (contact != null && _isReadablePhone(contact.phoneNumber)
            ? contact.phoneNumber
            : '');
    final showPeerPhone =
        readablePhone.isNotEmpty && !widget.controller.hideOthersPhones;
    final onlineStatus = !chat.isGroup && !chat.isBusiness && !chat.isMyNotes
        ? widget.controller.onlineStatusFor(
            readablePhone.isNotEmpty ? readablePhone : chat.peerNumber,
          )
        : null;
    final onlineStr = onlineStatus != null
        ? _formatOnlineSubtitle(onlineStatus, tr)
        : '';
    final subtitleText = typing != null
        ? tr.typingLabel(typing)
        : chat.isMyNotes
            ? ''
            : chat.isBusiness
                ? tr.businessChatSubtitle
                : (chat.isGroup && membersCount > 0
                    ? tr.participantsCount(membersCount)
                    : (onlineStr.isNotEmpty
                        ? onlineStr
                        : (showPeerPhone
                            ? (readablePhone.startsWith('+')
                                ? readablePhone
                                : '+$readablePhone')
                            : '')));
    final pinnedMsg = widget.controller.messages
        .where((m) =>
            m.isPinned ||
            (chat.pinnedMessageToken > 0 &&
                m.tokenInt == chat.pinnedMessageToken))
        .firstOrNull;

    return Column(
      children: [
        // Conversation header (56px flat Rakuten Viber bar)
        Container(
          height: 56,
          padding: const EdgeInsets.symmetric(horizontal: 12),
          decoration: BoxDecoration(
            color: viber.headerBg,
            border: Border(bottom: BorderSide(color: viber.hairline, width: 1)),
          ),
          child: Row(
            children: [
              Expanded(
                child: MouseRegion(
                  cursor: SystemMouseCursors.click,
                  child: Material(
                    color: Colors.transparent,
                    borderRadius: BorderRadius.circular(10),
                    child: InkWell(
                      borderRadius: BorderRadius.circular(10),
                      hoverColor: viber.hoverChatBg,
                      onTap: _openChatInfo,
                      child: Padding(
                        padding: const EdgeInsets.symmetric(
                          horizontal: 6,
                          vertical: 4,
                        ),
                        child: Row(
                          children: [
                            _withOnlineDot(
                              _buildAvatar(chat, viber, radius: 18),
                              onlineStatus?.isOnline == true,
                              viber,
                              viber.headerBg,
                              dotSize: 10.5,
                            ),
                            const SizedBox(width: 11),
                            Expanded(
                              child: Column(
                                mainAxisAlignment: MainAxisAlignment.center,
                                crossAxisAlignment: CrossAxisAlignment.start,
                                children: [
                                  Row(
                                    children: [
                                      Flexible(
                                        child: Text(
                                          chat.isMyNotes
                                              ? tr.myNotesTitle
                                              : chat.name,
                                          style: TextStyle(
                                            color: viber.incomingText,
                                            fontSize: 15,
                                            fontWeight: FontWeight.w600,
                                          ),
                                          overflow: TextOverflow.ellipsis,
                                        ),
                                      ),
                                      if (chat.isBusiness) ...[
                                        const SizedBox(width: 5),
                                        Icon(
                                          Icons.verified_rounded,
                                          size: 15,
                                          color: viber.verifiedBlue,
                                        ),
                                      ],
                                    ],
                                  ),
                                  if (subtitleText.isNotEmpty)
                                    Row(
                                      mainAxisSize: MainAxisSize.min,
                                      children: [
                                        if (typing == null &&
                                            onlineStatus != null) ...[
                                          Container(
                                            width: 7,
                                            height: 7,
                                            margin: const EdgeInsets.only(
                                              right: 5,
                                            ),
                                            decoration: BoxDecoration(
                                              color: onlineStatus.isOnline
                                                  ? viber.onlineGreen
                                                  : viber.incomingMuted
                                                      .withValues(alpha: 0.55),
                                              shape: BoxShape.circle,
                                            ),
                                          ),
                                        ],
                                        Flexible(
                                          child: Text(
                                            subtitleText,
                                            maxLines: 1,
                                            overflow: TextOverflow.ellipsis,
                                            style: TextStyle(
                                              fontSize: 12,
                                              color: typing != null
                                                  ? viber.viberPurpleLight
                                                  : (onlineStatus?.isOnline ==
                                                          true
                                                      ? viber.onlineGreen
                                                      : viber.incomingMuted),
                                            ),
                                          ),
                                        ),
                                      ],
                                    ),
                                ],
                              ),
                            ),
                          ],
                        ),
                      ),
                    ),
                  ),
                ),
              ),
              IconButton(
                tooltip: tr.searchInChat,
                onPressed: () {
                  setState(() {
                    _chatSearchOpen = !_chatSearchOpen;
                    if (!_chatSearchOpen) {
                      _chatSearchCtrl.clear();
                      _chatSearchResults = const [];
                    }
                  });
                },
                icon: Icon(
                  _chatSearchOpen
                      ? Icons.search_off_rounded
                      : Icons.search_rounded,
                  size: 20,
                  color: _chatSearchOpen
                      ? viber.viberPurpleLight
                      : viber.incomingMuted,
                ),
              ),
              IconButton(
                tooltip: tr.chatInfoTitle,
                onPressed: _openChatInfo,
                icon: Icon(
                  _profileMode == ProfilePanelMode.chatInfo
                      ? Icons.info_rounded
                      : Icons.info_outline_rounded,
                  size: 20,
                  color: _profileMode == ProfilePanelMode.chatInfo
                      ? viber.viberPurpleLight
                      : viber.incomingMuted,
                ),
              ),
            ],
          ),
        ),
        // Pinned message bar
        if (pinnedMsg != null)
          Container(
            padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 6),
            decoration: BoxDecoration(
              color: cs.surfaceContainerLow,
              border: Border(
                bottom: BorderSide(
                  color: cs.outlineVariant.withValues(alpha: 0.3),
                ),
              ),
            ),
            child: Row(
              children: [
                Icon(Icons.push_pin_rounded, size: 16, color: cs.primary),
                const SizedBox(width: 8),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        tr.pinnedMessageLabel,
                        style: theme.textTheme.labelSmall?.copyWith(
                          color: cs.primary,
                          fontWeight: FontWeight.w600,
                        ),
                      ),
                      Text(
                        pinnedMsg.text.isNotEmpty ? pinnedMsg.text : '[Media]',
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: theme.textTheme.bodySmall,
                      ),
                    ],
                  ),
                ),
                IconButton(
                  tooltip: tr.actionUnpin,
                  visualDensity: VisualDensity.compact,
                  onPressed: () =>
                      widget.controller.pinMessage(pinnedMsg, pinned: false),
                  icon: const Icon(Icons.close_rounded, size: 16),
                ),
              ],
            ),
          ),
        // Optional inline in-chat search bar
        if (_chatSearchOpen)
          Container(
            padding: const EdgeInsets.fromLTRB(16, 8, 16, 8),
            decoration: BoxDecoration(
              color: cs.surfaceContainerLow,
              border: Border(
                bottom: BorderSide(
                  color: cs.outlineVariant.withValues(alpha: 0.3),
                ),
              ),
            ),
            child: Row(
              children: [
                Expanded(
                  child: TextField(
                    controller: _chatSearchCtrl,
                    autofocus: true,
                    onChanged: _runChatSearch,
                    decoration: InputDecoration(
                      hintText: tr.searchInChatHint,
                      prefixIcon: const Icon(Icons.search_rounded, size: 18),
                      isDense: true,
                      contentPadding: const EdgeInsets.symmetric(
                        horizontal: 12,
                        vertical: 8,
                      ),
                      filled: true,
                      fillColor: cs.surfaceContainerHigh,
                      border: OutlineInputBorder(
                        borderRadius: BorderRadius.circular(10),
                        borderSide: BorderSide.none,
                      ),
                    ),
                  ),
                ),
                const SizedBox(width: 8),
                IconButton(
                  onPressed: () => setState(() {
                    _chatSearchOpen = false;
                    _chatSearchCtrl.clear();
                    _chatSearchResults = const [];
                  }),
                  icon: const Icon(Icons.close_rounded, size: 18),
                ),
              ],
            ),
          ),
        // Messages list on GPU-cached Rakuten Viber doodle canvas.
        // Uses reverse: true so Frame 0 renders the newest messages at the bottom
        // with zero scroll jump and zero double-layout on chat switch!
        Expanded(
          child: ViberDoodleBackground(
            enabled: widget.controller.showChatWallpaper,
            child: messages.isEmpty
                ? Center(
                    child: Text(
                      isSearching ? tr.noSearchMatches : tr.noMessagesYet,
                      style: theme.textTheme.bodyMedium?.copyWith(
                        color: viber.incomingMuted,
                      ),
                    ),
                  )
                : SelectionArea(
                    child: ListView.builder(
                      key: ValueKey(chat.id),
                      controller: _scrollCtrl,
                      reverse: true,
                      addAutomaticKeepAlives: false,
                      padding: const EdgeInsets.symmetric(
                        horizontal: 16,
                        vertical: 12,
                      ),
                      itemCount: messages.length +
                          (!isSearching && widget.controller.hasMoreMessages
                              ? 1
                              : 0),
                      itemBuilder: (context, revIndex) {
                        final showLoadEarlier =
                            !isSearching && widget.controller.hasMoreMessages;
                        if (showLoadEarlier && revIndex == messages.length) {
                          return Center(
                            child: Padding(
                              padding: const EdgeInsets.only(bottom: 12),
                              child: TextButton.icon(
                                onPressed: widget.controller.loadingMoreMessages
                                    ? null
                                    : widget.controller.loadMoreMessages,
                                icon: widget.controller.loadingMoreMessages
                                    ? const SizedBox(
                                        width: 16,
                                        height: 16,
                                        child: CircularProgressIndicator(
                                          strokeWidth: 2,
                                        ),
                                      )
                                    : const Icon(Icons.history_rounded, size: 18),
                                label: Text(tr.loadEarlier),
                              ),
                            ),
                          );
                        }
                        final msgIndex = messages.length - 1 - revIndex;
                        final msg = messages[msgIndex];
                        final prevMsg =
                            msgIndex > 0 ? messages[msgIndex - 1] : null;
                        final nextMsg = msgIndex + 1 < messages.length
                            ? messages[msgIndex + 1]
                            : null;
                        final curDate = _msgDate(msg.rawTimestamp);
                        final prevDate = prevMsg != null
                            ? _msgDate(prevMsg.rawTimestamp)
                            : null;
                        final nextDate = nextMsg != null
                            ? _msgDate(nextMsg.rawTimestamp)
                            : null;
                        final showDateDivider = curDate != null &&
                            (prevDate == null ||
                                !_isSameDay(prevDate, curDate));

                        final isGroupIncoming =
                            chat.isGroup && !chat.isMyNotes && !msg.isOutgoing;
                        final sameSenderAsPrev = isGroupIncoming &&
                            prevMsg != null &&
                            !prevMsg.isOutgoing &&
                            prevMsg.senderId == msg.senderId &&
                            !showDateDivider;
                        final sameSenderAsNext = isGroupIncoming &&
                            nextMsg != null &&
                            !nextMsg.isOutgoing &&
                            nextMsg.senderId == msg.senderId &&
                            _isSameDay(curDate, nextDate);

                        final isFullPhoto =
                            ViberMessageContent.isFullBleedPhoto(msg);
                        final bubbleRadius = BorderRadius.only(
                          topLeft: const Radius.circular(16),
                          topRight: const Radius.circular(16),
                          bottomLeft: Radius.circular(
                            msg.isOutgoing || sameSenderAsNext ? 16 : 4,
                          ),
                          bottomRight: Radius.circular(
                            !msg.isOutgoing ? 16 : 4,
                          ),
                        );
                        final showFooterMeta = !isFullPhoto &&
                            (msg.timestamp.isNotEmpty ||
                                msg.isOutgoing ||
                                msg.isEdited ||
                                msg.isPinned);

                        return Column(
                          crossAxisAlignment: CrossAxisAlignment.stretch,
                          children: [
                            if (showDateDivider)
                              Center(
                                child: Container(
                                  margin:
                                      const EdgeInsets.symmetric(vertical: 10),
                                  padding: const EdgeInsets.symmetric(
                                    horizontal: 12,
                                    vertical: 3.5,
                                  ),
                                  decoration: BoxDecoration(
                                    color: viber.datePillBg,
                                    borderRadius: BorderRadius.circular(12),
                                  ),
                                  child: Text(
                                    _formatDateDivider(curDate, tr),
                                    style: TextStyle(
                                      color: viber.incomingText
                                          .withValues(alpha: 0.85),
                                      fontSize: 11.5,
                                      fontWeight: FontWeight.w500,
                                    ),
                                  ),
                                ),
                              ),
                            Align(
                              alignment: msg.isOutgoing
                                  ? Alignment.centerRight
                                  : Alignment.centerLeft,
                              child: _HoverableMessageRow(
                                isOutgoing: msg.isOutgoing,
                                replyTooltip: tr.actionReply,
                                replyIconColor: viber.incomingMuted,
                                onReply: () {
                                  setState(() {
                                    _editingMessage = null;
                                    _replyingTo = msg;
                                  });
                                  _msgFocus.requestFocus();
                                },
                                onSecondaryTapDown: (d) =>
                                    _showMessageContextMenu(
                                  context,
                                  d.globalPosition,
                                  msg,
                                  chat,
                                ),
                                padding: EdgeInsets.only(
                                  top: sameSenderAsPrev ? 1.5 : 3.5,
                                  bottom: sameSenderAsNext ? 1.5 : 3.5,
                                ),
                                leadingOutside: isGroupIncoming
                                    ? (!sameSenderAsNext
                                        ? Padding(
                                            padding: const EdgeInsets.only(
                                              right: 8,
                                              bottom: 2,
                                            ),
                                            child:
                                                _buildSenderAvatar(msg, viber),
                                          )
                                        : const SizedBox(width: 38))
                                    : null,
                                notesCheckbox: (chat.isMyNotes &&
                                        msg.isOutgoing)
                                    ? Padding(
                                        padding: const EdgeInsets.only(
                                          right: 10,
                                          bottom: 10,
                                        ),
                                        child: MouseRegion(
                                          cursor: SystemMouseCursors.click,
                                          child: GestureDetector(
                                            onTap: () => widget.controller
                                                .toggleNoteChecked(msg),
                                            child: Container(
                                              width: 19,
                                              height: 19,
                                              decoration: BoxDecoration(
                                                shape: BoxShape.circle,
                                                color: msg.noteChecked
                                                    ? viber.viberPurple
                                                    : Colors.transparent,
                                                border: Border.all(
                                                  color: msg.noteChecked
                                                      ? viber.viberPurple
                                                      : viber.incomingText
                                                          .withValues(
                                                            alpha: 0.65,
                                                          ),
                                                  width: 1.4,
                                                ),
                                              ),
                                              child: msg.noteChecked
                                                  ? const Icon(
                                                      Icons.check_rounded,
                                                      size: 13,
                                                      color: Colors.white,
                                                    )
                                                  : null,
                                            ),
                                          ),
                                        ),
                                      )
                                    : null,
                                bubble: Container(
                                  constraints: const BoxConstraints(
                                    maxWidth: 460,
                                  ),
                                  padding: isFullPhoto
                                      ? const EdgeInsets.all(2)
                                      : const EdgeInsets.fromLTRB(
                                          12,
                                          8,
                                          12,
                                          7,
                                        ),
                                  decoration: BoxDecoration(
                                    color: msg.isOutgoing
                                        ? viber.outgoingBubble
                                        : viber.incomingBubble,
                                    borderRadius: isFullPhoto
                                        ? BorderRadius.circular(15)
                                        : bubbleRadius,
                                    border: msg.isOutgoing && msg.status < 0
                                        ? Border.all(
                                            color: viber.dangerRed,
                                            width: 1.5,
                                          )
                                        : null,
                                  ),
                                  child: Column(
                                    crossAxisAlignment: CrossAxisAlignment.end,
                                    mainAxisSize: MainAxisSize.min,
                                    children: [
                                      Column(
                                        crossAxisAlignment:
                                            CrossAxisAlignment.start,
                                        mainAxisSize: MainAxisSize.min,
                                        children: [
                                          if (msg.isDeletedRemotely)
                                            Padding(
                                              padding: EdgeInsets.fromLTRB(
                                                isFullPhoto ? 8 : 0,
                                                isFullPhoto ? 6 : 0,
                                                isFullPhoto ? 8 : 0,
                                                4,
                                              ),
                                              child: Container(
                                                padding:
                                                    const EdgeInsets.symmetric(
                                                  horizontal: 7,
                                                  vertical: 2.5,
                                                ),
                                                decoration: BoxDecoration(
                                                  color: viber.dangerRed
                                                      .withValues(alpha: 0.16),
                                                  borderRadius:
                                                      BorderRadius.circular(8),
                                                ),
                                                child: Row(
                                                  mainAxisSize:
                                                      MainAxisSize.min,
                                                  children: [
                                                    Icon(
                                                      Icons
                                                          .delete_outline_rounded,
                                                      size: 12,
                                                      color: msg.isOutgoing
                                                          ? const Color(
                                                              0xFFFFB4AB,
                                                            )
                                                          : viber.dangerRed,
                                                    ),
                                                    const SizedBox(width: 4),
                                                    Text(
                                                      tr.deletedBySenderBadge,
                                                      style: TextStyle(
                                                        fontSize: 11,
                                                        fontWeight:
                                                            FontWeight.w600,
                                                        color: msg.isOutgoing
                                                            ? const Color(
                                                                0xFFFFB4AB,
                                                              )
                                                            : viber.dangerRed,
                                                      ),
                                                    ),
                                                  ],
                                                ),
                                              ),
                                            ),
                                          if (isGroupIncoming &&
                                              !sameSenderAsPrev &&
                                              msg.senderName.isNotEmpty)
                                            Padding(
                                              padding: const EdgeInsets.only(
                                                bottom: 3,
                                              ),
                                              child: MouseRegion(
                                                cursor:
                                                    SystemMouseCursors.click,
                                                child: GestureDetector(
                                                  onTap: () =>
                                                      _openSenderProfile(msg),
                                                  child: Text(
                                                    msg.senderName,
                                                    style: TextStyle(
                                                      color: ViberColors
                                                          .senderNameColor(
                                                        msg.senderName,
                                                        theme.brightness,
                                                      ),
                                                      fontSize: 12.5,
                                                      fontWeight:
                                                          FontWeight.w600,
                                                    ),
                                                  ),
                                                ),
                                              ),
                                            ),
                                          ViberMessageContent(
                                            message: msg,
                                            controller: widget.controller,
                                            isMyNotes: chat.isMyNotes,
                                            mediaTimestampOverlay: isFullPhoto
                                                ? _buildTimestampRow(
                                                    msg,
                                                    viber,
                                                    tr,
                                                    onPhotoOverlay: true,
                                                  )
                                                : null,
                                            onOpenImage: (p) =>
                                                _showImageLightbox(context, p),
                                            onOpenContact: (phone) => widget
                                                .controller
                                                .openChat('peer:$phone'),
                                          ),
                                        ],
                                      ),
                                      if (showFooterMeta)
                                        Padding(
                                          padding:
                                              const EdgeInsets.only(top: 3),
                                          child: _buildTimestampRow(
                                            msg,
                                            viber,
                                            tr,
                                          ),
                                        ),
                                    ],
                                  ),
                                ),
                              ),
                            ),
                          ],
                        );
                      },
                    ),
                  ),
          ),
        ),
        // @mention autocomplete strip for group chats
        if (_mentionQuery != null && widget.controller.members.isNotEmpty)
          Builder(
            builder: (_) {
              final mq = _mentionQuery!.toLowerCase();
              final matches = widget.controller.members
                  .where((m) => mq.isEmpty || m.name.toLowerCase().contains(mq))
                  .take(6)
                  .toList();
              if (matches.isEmpty) return const SizedBox.shrink();
              return Container(
                height: 44,
                padding: const EdgeInsets.symmetric(horizontal: 12),
                decoration: BoxDecoration(
                  color: cs.surfaceContainerLow,
                  border: Border(
                    top: BorderSide(
                      color: cs.outlineVariant.withValues(alpha: 0.35),
                    ),
                  ),
                ),
                child: ListView.separated(
                  scrollDirection: Axis.horizontal,
                  itemCount: matches.length,
                  separatorBuilder: (_, _) => const SizedBox(width: 6),
                  itemBuilder: (_, idx) {
                    final m = matches[idx];
                    return ActionChip(
                      label: Text('@${m.name}'),
                      onPressed: () => _insertMention(m),
                      visualDensity: VisualDensity.compact,
                    );
                  },
                ),
              );
            },
          ),
        // Reply / Edit preview strip
        if (_replyingTo != null || _editingMessage != null)
          Container(
            padding: const EdgeInsets.fromLTRB(16, 6, 8, 6),
            decoration: BoxDecoration(
              color: cs.surfaceContainerLow,
              border: Border(
                top: BorderSide(
                  color: cs.outlineVariant.withValues(alpha: 0.35),
                ),
              ),
            ),
            child: Row(
              children: [
                Icon(
                  _editingMessage != null
                      ? Icons.edit_rounded
                      : Icons.reply_rounded,
                  size: 16,
                  color: cs.primary,
                ),
                const SizedBox(width: 8),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        _editingMessage != null
                            ? tr.editingMessageLabel
                            : '${tr.replyingToLabel}: ${_replyingTo!.isOutgoing ? "You" : _replyingTo!.senderName}',
                        style: theme.textTheme.labelSmall?.copyWith(
                          color: cs.primary,
                          fontWeight: FontWeight.w600,
                        ),
                      ),
                      Text(
                        (_editingMessage ?? _replyingTo)!.text.isNotEmpty
                            ? (_editingMessage ?? _replyingTo)!.text
                            : '[Media]',
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: theme.textTheme.bodySmall,
                      ),
                    ],
                  ),
                ),
                IconButton(
                  visualDensity: VisualDensity.compact,
                  onPressed: () => setState(() {
                    _replyingTo = null;
                    _editingMessage = null;
                  }),
                  icon: const Icon(Icons.close_rounded, size: 17),
                ),
              ],
            ),
          ),
        // Dismissible server/send error banner (e.g. OP 74 rejection or upload failure)
        if ((widget.controller.statusError ?? '').isNotEmpty)
          Container(
            width: double.infinity,
            padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 7),
            decoration: BoxDecoration(
              color: cs.errorContainer,
              border: Border(
                top: BorderSide(color: cs.error.withValues(alpha: 0.35)),
              ),
            ),
            child: Row(
              children: [
                Icon(
                  Icons.error_outline_rounded,
                  size: 16,
                  color: cs.onErrorContainer,
                ),
                const SizedBox(width: 8),
                Expanded(
                  child: Text(
                    widget.controller.statusError!,
                    maxLines: 2,
                    overflow: TextOverflow.ellipsis,
                    style: theme.textTheme.bodySmall?.copyWith(
                      color: cs.onErrorContainer,
                    ),
                  ),
                ),
                IconButton(
                  visualDensity: VisualDensity.compact,
                  onPressed: widget.controller.clearStatusError,
                  icon: Icon(
                    Icons.close_rounded,
                    size: 16,
                    color: cs.onErrorContainer,
                  ),
                ),
              ],
            ),
          ),
        // Emoji / Stickers / GIF picker panel
        if (_pickerOpen)
          ComposerPickerPanel(
            onPickEmoji: (emoji) {
              final sel = _msgCtrl.selection;
              final start = sel.start >= 0 ? sel.start : _msgCtrl.text.length;
              final end = sel.end >= 0 ? sel.end : _msgCtrl.text.length;
              _msgCtrl.text = _msgCtrl.text.replaceRange(start, end, emoji);
              _msgCtrl.selection =
                  TextSelection.collapsed(offset: start + emoji.length);
              setState(() {});
            },
            onPickSticker: (stickerId, imageUrl) async {
              setState(() => _pickerOpen = false);
              await widget.controller.sendRichMessage(
                mediaType: 4,
                downloadId: '$stickerId',
                msgInfo: {'stickerId': stickerId, 'stickerUrl': imageUrl},
              );
            },
            onPickGifFile: (path) async {
              setState(() => _pickerOpen = false);
              await widget.controller.sendRichMessage(
                mediaType: 6,
                localFilePath: path,
              );
            },
            onPickGifUrl: (url) async {
              setState(() => _pickerOpen = false);
              await widget.controller.sendRichMessage(
                mediaType: 6,
                text: url,
                msgInfo: {'URL': url, 'Title': 'GIF'},
              );
            },
            onClose: () => setState(() => _pickerOpen = false),
          ),
        // Composer
        CallbackShortcuts(
          bindings: {
            const SingleActivator(LogicalKeyboardKey.keyV, control: true):
                _handlePasteShortcut,
            const SingleActivator(LogicalKeyboardKey.escape): () {
              if (_replyingTo != null ||
                  _editingMessage != null ||
                  _pickerOpen) {
                setState(() {
                  _replyingTo = null;
                  _editingMessage = null;
                  _pickerOpen = false;
                });
              }
            },
          },
          child: Container(
            padding: const EdgeInsets.fromLTRB(10, 8, 12, 8),
            decoration: BoxDecoration(
              color: viber.composerBg,
              border: Border(top: BorderSide(color: viber.hairline, width: 1)),
            ),
            child: _recorder.isRecording
                ? Row(
                    children: [
                      Icon(Icons.mic_rounded, color: viber.dangerRed, size: 22),
                      const SizedBox(width: 8),
                      Text(
                        '${tr.recordingVoiceLabel} ${ViberMessageContent.formatDuration(_recordSeconds)}',
                        style: theme.textTheme.bodyMedium?.copyWith(
                          color: viber.dangerRed,
                          fontFeatures: const [FontFeature.tabularFigures()],
                        ),
                      ),
                      const Spacer(),
                      TextButton(
                        onPressed: () => _stopVoiceRecording(cancel: true),
                        child: Text(tr.cancelRecordingTooltip),
                      ),
                      const SizedBox(width: 8),
                      FilledButton.icon(
                        onPressed: () => _stopVoiceRecording(cancel: false),
                        icon: const Icon(Icons.send_rounded, size: 18),
                        label: Text(tr.sendLabel),
                      ),
                    ],
                  )
                : Row(
                    children: [
                      Builder(
                        builder: (btnCtx) => IconButton(
                          tooltip: tr.attachTooltip,
                          visualDensity: VisualDensity.compact,
                          onPressed: () => _showAttachMenu(btnCtx),
                          icon: Icon(
                            Icons.add_rounded,
                            size: 22,
                            color: viber.incomingMuted,
                          ),
                        ),
                      ),
                      IconButton(
                        tooltip: tr.emojiPickerTooltip,
                        visualDensity: VisualDensity.compact,
                        isSelected: _pickerOpen,
                        onPressed: () =>
                            setState(() => _pickerOpen = !_pickerOpen),
                        icon: Icon(
                          _pickerOpen
                              ? Icons.keyboard_rounded
                              : Icons.sentiment_satisfied_alt_outlined,
                          size: 21,
                          color: _pickerOpen
                              ? viber.viberPurpleLight
                              : viber.incomingMuted,
                        ),
                      ),
                      const SizedBox(width: 6),
                      Expanded(
                        child: TextField(
                          controller: _msgCtrl,
                          focusNode: _msgFocus,
                          style: TextStyle(
                            color: viber.incomingText,
                            fontSize: 14,
                          ),
                          onChanged: (v) {
                            final cid = widget.controller.selectedChatId;
                            if (cid != null) {
                              widget.controller.setDraft(cid, v);
                            }
                            _updateMentionQuery(v);
                            widget.controller.notifyTyping();
                            setState(() {});
                          },
                          onSubmitted: (_) => _send(),
                          decoration: InputDecoration(
                            hintText: tr.messageHint,
                            hintStyle: TextStyle(
                              color: viber.incomingMuted,
                              fontSize: 14,
                            ),
                            isDense: true,
                            filled: false,
                            contentPadding: const EdgeInsets.symmetric(
                              horizontal: 8,
                              vertical: 10,
                            ),
                            border: InputBorder.none,
                            enabledBorder: InputBorder.none,
                            focusedBorder: InputBorder.none,
                          ),
                        ),
                      ),
                      const SizedBox(width: 8),
                      if (_msgCtrl.text.trim().isEmpty &&
                          _editingMessage == null)
                        MouseRegion(
                          cursor: SystemMouseCursors.click,
                          child: Tooltip(
                            message: tr.recordVoiceTooltip,
                            child: GestureDetector(
                              onTap: _startVoiceRecording,
                              child: Container(
                                width: 36,
                                height: 36,
                                decoration: BoxDecoration(
                                  color: viber.viberPurple,
                                  shape: BoxShape.circle,
                                ),
                                child: const Icon(
                                  Icons.mic_rounded,
                                  size: 19,
                                  color: Colors.white,
                                ),
                              ),
                            ),
                          ),
                        )
                      else
                        MouseRegion(
                          cursor: SystemMouseCursors.click,
                          child: Tooltip(
                            message: tr.sendLabel,
                            child: GestureDetector(
                              onTap: _send,
                              child: Container(
                                width: 36,
                                height: 36,
                                decoration: BoxDecoration(
                                  color: viber.viberPurple,
                                  shape: BoxShape.circle,
                                ),
                                child: Icon(
                                  _editingMessage != null
                                      ? Icons.check_rounded
                                      : Icons.send_rounded,
                                  size: 18,
                                  color: Colors.white,
                                ),
                              ),
                            ),
                          ),
                        ),
                    ],
                  ),
            ),
        ),
      ],
    );
  }
}

/// Isolates hover state to a single message row so moving the pointer across the
/// chat never rebuilds the sidebar, profile panel, or neighboring messages.
class _HoverableMessageRow extends StatefulWidget {
  const _HoverableMessageRow({
    required this.isOutgoing,
    required this.replyTooltip,
    required this.replyIconColor,
    required this.onReply,
    required this.onSecondaryTapDown,
    required this.padding,
    required this.bubble,
    this.leadingOutside,
    this.notesCheckbox,
  });

  final bool isOutgoing;
  final String replyTooltip;
  final Color replyIconColor;
  final VoidCallback onReply;
  final GestureTapDownCallback onSecondaryTapDown;
  final EdgeInsets padding;
  final Widget bubble;
  final Widget? leadingOutside;
  final Widget? notesCheckbox;

  @override
  State<_HoverableMessageRow> createState() => _HoverableMessageRowState();
}

class _HoverableMessageRowState extends State<_HoverableMessageRow> {
  bool _hovered = false;

  Widget _buildReplyBtn({required bool leftSide}) {
    return Padding(
      padding: EdgeInsets.only(
        left: leftSide ? 0 : 2,
        right: leftSide ? 2 : 0,
        bottom: 4,
      ),
      child: IconButton(
        tooltip: widget.replyTooltip,
        visualDensity: VisualDensity.compact,
        constraints: const BoxConstraints(minWidth: 28, minHeight: 28),
        padding: const EdgeInsets.all(4),
        onPressed: widget.onReply,
        icon: Icon(
          Icons.reply_rounded,
          size: 16,
          color: widget.replyIconColor,
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    return MouseRegion(
      onEnter: (_) {
        if (!_hovered) setState(() => _hovered = true);
      },
      onExit: (_) {
        if (_hovered) setState(() => _hovered = false);
      },
      child: GestureDetector(
        onSecondaryTapDown: widget.onSecondaryTapDown,
        child: Padding(
          padding: widget.padding,
          child: Row(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.end,
            children: [
              ?widget.leadingOutside,
              if (widget.isOutgoing && _hovered) _buildReplyBtn(leftSide: true),
              ?widget.notesCheckbox,
              widget.bubble,
              if (!widget.isOutgoing && _hovered)
                _buildReplyBtn(leftSide: false),
            ],
          ),
        ),
      ),
    );
  }
}
