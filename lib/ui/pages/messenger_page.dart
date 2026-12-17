import 'dart:io';

import 'package:kequi/kequi.dart';
import 'package:material_ui/material_ui.dart';

import '../../core/app_strings.dart';
import '../../core/viber_models.dart';
import '../../core/vitter_controller.dart';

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
  final _msgCtrl = TextEditingController();
  final _scrollCtrl = ScrollController();

  String? _lastChatId;
  int _lastMsgCount = 0;
  _SidebarTab _sidebarTab = _SidebarTab.chats;

  @override
  void initState() {
    super.initState();
    widget.controller.addListener(_onControllerChanged);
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
    widget.controller.removeListener(_onControllerChanged);
    _searchCtrl.dispose();
    _msgCtrl.dispose();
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

    _lastChatId = curChatId;
    _lastMsgCount = curMsgCount;

    if (switchedChat || addedNew) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (!_scrollCtrl.hasClients) return;
        final pos = _scrollCtrl.position;
        if (switchedChat || (pos.maxScrollExtent - pos.pixels) < 160) {
          _scrollCtrl.jumpTo(pos.maxScrollExtent);
        }
      });
    }
  }

  Future<void> _send() async {
    final text = _msgCtrl.text.trim();
    if (text.isEmpty) return;
    _msgCtrl.clear();
    await widget.controller.sendMessage(text);
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final cs = theme.colorScheme;
    final tr = AppStrings.of(context);
    final ctrl = widget.controller;
    final sync = ctrl.syncState;

    return Scaffold(
      body: Column(
        children: [
          if (sync.active) _buildSyncBanner(theme, cs, tr, sync),
          Expanded(
            child: Row(
              children: [
                // Left chat list pane
                SizedBox(
                  width: 330,
                  child: Container(
                    decoration: BoxDecoration(
                      color: cs.surfaceContainerLow,
                      border: Border(
                        right: BorderSide(
                          color: cs.outlineVariant.withValues(alpha: 0.35),
                        ),
                      ),
                    ),
                    child: Column(
                      children: [
                        _buildSidebarHeader(theme, cs, tr),
                        Padding(
                          padding: const EdgeInsets.fromLTRB(12, 0, 12, 10),
                          child: TextField(
                            controller: _searchCtrl,
                            onChanged: ctrl.searchChats,
                            decoration: InputDecoration(
                              hintText: tr.searchChats,
                              prefixIcon: const Icon(
                                Icons.search_rounded,
                                size: 20,
                              ),
                              isDense: true,
                              filled: true,
                              fillColor: cs.surfaceContainerHigh,
                              border: OutlineInputBorder(
                                borderRadius: BorderRadius.circular(
                                  ExpressiveShape.full,
                                ),
                                borderSide: BorderSide.none,
                              ),
                            ),
                          ),
                        ),
                        Padding(
                          padding: const EdgeInsets.fromLTRB(10, 0, 10, 8),
                          child: SegmentedButton<_SidebarTab>(
                            showSelectedIcon: false,
                            style: const ButtonStyle(
                              visualDensity: VisualDensity.compact,
                            ),
                            segments: [
                              ButtonSegment(
                                value: _SidebarTab.chats,
                                label: Text(
                                  '${tr.navChats} (${ctrl.filteredChats.length})',
                                  overflow: TextOverflow.ellipsis,
                                ),
                              ),
                              ButtonSegment(
                                value: _SidebarTab.business,
                                label: Text(
                                  '${tr.navBusiness} (${ctrl.businessChats.length})',
                                  overflow: TextOverflow.ellipsis,
                                ),
                              ),
                              ButtonSegment(
                                value: _SidebarTab.contacts,
                                label: Text(
                                  '${tr.navContacts} (${ctrl.contacts.length})',
                                  overflow: TextOverflow.ellipsis,
                                ),
                              ),
                            ],
                            selected: {_sidebarTab},
                            onSelectionChanged: (s) =>
                                setState(() => _sidebarTab = s.first),
                          ),
                        ),
                        Expanded(
                          child: switch (_sidebarTab) {
                            _SidebarTab.contacts =>
                              _buildContactsList(theme, cs, tr),
                            _SidebarTab.business => _buildChatList(
                                theme,
                                cs,
                                tr,
                                ctrl.filteredBusinessChats,
                                emptyMessage: tr.noBusinessChats,
                              ),
                            _SidebarTab.chats => _buildChatList(
                                theme,
                                cs,
                                tr,
                                ctrl.filteredChats,
                              ),
                          },
                        ),
                      ],
                    ),
                  ),
                ),
                // Right active conversation pane
                Expanded(child: _buildConversationPane(theme, cs, tr)),
              ],
            ),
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
    final pct = (sync.progress * 100).round();
    final label = sync.stage.isNotEmpty
        ? '${sync.stage}${pct > 0 ? ' · $pct%' : ''}'
        : '${tr.syncHistoryInProgress}${pct > 0 ? ' · $pct%' : ''}';
    return Material(
      color: cs.secondaryContainer,
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 8),
        child: Row(
          children: [
            Icon(Icons.sync_rounded, color: cs.onSecondaryContainer, size: 20),
            const SizedBox(width: 10),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    label,
                    style: theme.textTheme.titleSmall?.copyWith(
                      color: cs.onSecondaryContainer,
                    ),
                  ),
                  const SizedBox(height: 4),
                  ClipRRect(
                    borderRadius: BorderRadius.circular(4),
                    child: LinearProgressIndicator(
                      minHeight: 4,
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

  Widget _buildSidebarHeader(ThemeData theme, ColorScheme cs, AppStrings tr) {
    final acc = widget.controller.account;
    return Padding(
      padding: const EdgeInsets.fromLTRB(14, 12, 8, 10),
      child: Row(
        children: [
          Container(
            width: 34,
            height: 34,
            decoration: BoxDecoration(
              color: cs.primaryContainer,
              borderRadius: BorderRadius.circular(11),
            ),
            child: Icon(
              Icons.forum_rounded,
              size: 18,
              color: cs.onPrimaryContainer,
            ),
          ),
          const SizedBox(width: 10),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(tr.appName, style: theme.textTheme.titleMedium),
                Text(
                  acc.connected ? tr.connectedToViber : tr.connectingToViber,
                  style: theme.textTheme.labelSmall?.copyWith(
                    color: acc.connected ? cs.primary : cs.onSurfaceVariant,
                  ),
                  overflow: TextOverflow.ellipsis,
                ),
              ],
            ),
          ),
          IconButton(
            tooltip: tr.syncNow,
            onPressed: widget.controller.startHistorySync,
            icon: const Icon(Icons.sync_rounded, size: 20),
          ),
          IconButton(
            tooltip: tr.markAllRead,
            onPressed: widget.controller.markAllChatsRead,
            icon: const Icon(Icons.done_all_rounded, size: 20),
          ),
          IconButton(
            tooltip: tr.navSettings,
            onPressed: widget.onOpenSettings,
            icon: const Icon(Icons.settings_rounded, size: 20),
          ),
        ],
      ),
    );
  }

  Widget _buildContactsList(ThemeData theme, ColorScheme cs, AppStrings tr) {
    final contacts = widget.controller.filteredContacts;
    if (contacts.isEmpty) {
      return Center(
        child: Padding(
          padding: const EdgeInsets.all(24),
          child: Text(
            tr.noParticipants,
            style: theme.textTheme.bodyMedium?.copyWith(
              color: cs.onSurfaceVariant,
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
        final displayName = c.name.isNotEmpty ? c.name : c.phoneNumber;
        final initial = displayName.isNotEmpty
            ? displayName.characters.first.toUpperCase()
            : '?';
        final radius = BorderRadius.circular(ExpressiveShape.medium);
        return Padding(
          padding: const EdgeInsets.symmetric(vertical: 2),
          child: MouseRegion(
            cursor: SystemMouseCursors.click,
            child: Material(
              color: Colors.transparent,
              borderRadius: radius,
              child: InkWell(
                borderRadius: radius,
                hoverColor: cs.onSurface.withValues(alpha: 0.08),
                splashColor: cs.primary.withValues(alpha: 0.14),
                onTap: () {
                  setState(() => _sidebarTab = _SidebarTab.chats);
                  widget.controller.openContactChat(c);
                },
                child: Padding(
                  padding: const EdgeInsets.symmetric(
                    horizontal: 10,
                    vertical: 9,
                  ),
                  child: Row(
                    children: [
                      CircleAvatar(
                        backgroundColor: cs.primaryContainer,
                        foregroundColor: cs.onPrimaryContainer,
                        child: Text(initial),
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
                              style: theme.textTheme.titleSmall,
                            ),
                            if (c.phoneNumber.isNotEmpty &&
                                c.phoneNumber != displayName)
                              Text(
                                c.phoneNumber,
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                                style: theme.textTheme.bodySmall?.copyWith(
                                  color: cs.onSurfaceVariant,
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

  Widget _buildChatList(
    ThemeData theme,
    ColorScheme cs,
    AppStrings tr,
    List<ViberChat> chats, {
    String? emptyMessage,
  }) {
    if (chats.isEmpty) {
      if (emptyMessage != null) {
        return Center(
          child: Padding(
            padding: const EdgeInsets.all(24),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                Icon(Icons.storefront_rounded, size: 38, color: cs.outline),
                const SizedBox(height: 10),
                Text(
                  emptyMessage,
                  style: theme.textTheme.bodyMedium?.copyWith(
                    color: cs.onSurfaceVariant,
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
              Icon(Icons.sync_rounded, size: 40, color: cs.primary),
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
                  color: cs.onSurfaceVariant,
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
      padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 4),
      itemCount: chats.length,
      itemBuilder: (context, index) {
        final chat = chats[index];
        final selected = chat.id == widget.controller.selectedChatId;
        final typing = widget.controller.typingSenderFor(chat.id);
        final radius = BorderRadius.circular(ExpressiveShape.medium);
        return Padding(
          padding: const EdgeInsets.symmetric(vertical: 2),
          child: MouseRegion(
            cursor: SystemMouseCursors.click,
            child: Material(
              color: selected
                  ? cs.secondaryContainer.withValues(alpha: 0.85)
                  : Colors.transparent,
              borderRadius: radius,
              child: InkWell(
                borderRadius: radius,
                hoverColor: cs.onSurface.withValues(alpha: 0.08),
                highlightColor: cs.primary.withValues(alpha: 0.12),
                splashColor: cs.primary.withValues(alpha: 0.14),
                onTap: () => widget.controller.openChat(chat.id),
                child: Padding(
                  padding: const EdgeInsets.symmetric(
                    horizontal: 10,
                    vertical: 9,
                  ),
                  child: Row(
                    children: [
                      _buildAvatar(chat, cs),
                      const SizedBox(width: 12),
                      Expanded(
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Row(
                              children: [
                                if (chat.isMyNotes) ...[
                                  Icon(
                                    Icons.bookmark_rounded,
                                    size: 14,
                                    color: cs.tertiary,
                                  ),
                                  const SizedBox(width: 4),
                                ] else if (chat.isBusiness) ...[
                                  Icon(
                                    Icons.verified_rounded,
                                    size: 14,
                                    color: cs.primary,
                                  ),
                                  const SizedBox(width: 4),
                                ] else if (chat.isGroup) ...[
                                  Icon(
                                    Icons.group_rounded,
                                    size: 14,
                                    color: cs.onSurfaceVariant,
                                  ),
                                  const SizedBox(width: 4),
                                ],
                                Expanded(
                                  child: Text(
                                    chat.isMyNotes ? tr.myNotesTitle : chat.name,
                                    maxLines: 1,
                                    overflow: TextOverflow.ellipsis,
                                    style: theme.textTheme.titleSmall?.copyWith(
                                      fontWeight: chat.unreadCount > 0
                                          ? FontWeight.w700
                                          : FontWeight.w500,
                                    ),
                                  ),
                                ),
                                if (chat.timestamp.isNotEmpty) ...[
                                  const SizedBox(width: 6),
                                  Text(
                                    chat.timestamp,
                                    style: theme.textTheme.labelSmall?.copyWith(
                                      color: chat.unreadCount > 0
                                          ? cs.primary
                                          : cs.onSurfaceVariant,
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
                                Expanded(
                                  child: Text(
                                    typing != null
                                        ? tr.typingLabel(typing)
                                        : (chat.lastMessage.isNotEmpty
                                            ? chat.lastMessage
                                            : (chat.isGroup &&
                                                    chat.memberCount > 0
                                                ? tr.participantsCount(
                                                    chat.memberCount,
                                                  )
                                                : ' ')),
                                    maxLines: 1,
                                    overflow: TextOverflow.ellipsis,
                                    style: theme.textTheme.bodySmall?.copyWith(
                                      color: typing != null
                                          ? cs.primary
                                          : cs.onSurfaceVariant,
                                      fontStyle: typing != null
                                          ? FontStyle.italic
                                          : FontStyle.normal,
                                    ),
                                  ),
                                ),
                                if (chat.unreadCount > 0) ...[
                                  const SizedBox(width: 6),
                                  Container(
                                    padding: const EdgeInsets.symmetric(
                                      horizontal: 7,
                                      vertical: 2,
                                    ),
                                    decoration: BoxDecoration(
                                      color: cs.primary,
                                      borderRadius: BorderRadius.circular(12),
                                    ),
                                    child: Text(
                                      '${chat.unreadCount}',
                                      style: theme.textTheme.labelSmall
                                          ?.copyWith(
                                        color: cs.onPrimary,
                                        fontWeight: FontWeight.w600,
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
        );
      },
    );
  }

  Widget _buildAvatar(ViberChat chat, ColorScheme cs) {
    if (chat.isMyNotes) {
      return CircleAvatar(
        backgroundColor: cs.tertiaryContainer,
        foregroundColor: cs.onTertiaryContainer,
        child: const Icon(Icons.bookmark_rounded, size: 20),
      );
    }
    if (chat.avatarPath.isNotEmpty && File(chat.avatarPath).existsSync()) {
      return CircleAvatar(
        backgroundImage: FileImage(File(chat.avatarPath)),
      );
    }
    if (chat.isBusiness) {
      return CircleAvatar(
        backgroundColor: cs.secondaryContainer,
        foregroundColor: cs.onSecondaryContainer,
        child: const Icon(Icons.storefront_rounded, size: 20),
      );
    }
    final initial =
        chat.name.isNotEmpty ? chat.name.characters.first.toUpperCase() : '?';
    return CircleAvatar(
      backgroundColor: cs.primaryContainer,
      foregroundColor: cs.onPrimaryContainer,
      child: Text(initial),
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
                child: Image.file(File(imagePath), fit: BoxFit.contain),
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

  Widget _buildMediaContent(
    BuildContext context,
    ViberMessage msg,
    ThemeData theme,
    ColorScheme cs,
    AppStrings tr,
  ) {
    final hasLocal =
        msg.mediaPath.isNotEmpty && File(msg.mediaPath).existsSync();
    final hasThumb =
        msg.thumbPath.isNotEmpty && File(msg.thumbPath).existsSync();
    final isDownloading = widget.controller.isMediaDownloading(msg.downloadId);

    // Photo (1)
    if (msg.mediaType == 1) {
      final previewPath = hasLocal ? msg.mediaPath : (hasThumb ? msg.thumbPath : '');
      if (previewPath.isNotEmpty) {
        return Padding(
          padding: const EdgeInsets.only(bottom: 6),
          child: MouseRegion(
            cursor: SystemMouseCursors.click,
            child: GestureDetector(
              onTap: () => _showImageLightbox(context, previewPath),
              child: Stack(
                alignment: Alignment.bottomRight,
                children: [
                  ClipRRect(
                    borderRadius: BorderRadius.circular(12),
                    child: Image.file(
                      File(previewPath),
                      width: 280,
                      fit: BoxFit.cover,
                      errorBuilder: (_, _, _) => const SizedBox(),
                    ),
                  ),
                  if (!hasLocal && isDownloading)
                    Container(
                      margin: const EdgeInsets.all(8),
                      padding: const EdgeInsets.all(6),
                      decoration: BoxDecoration(
                        color: Colors.black54,
                        borderRadius: BorderRadius.circular(20),
                      ),
                      child: const SizedBox(
                        width: 14,
                        height: 14,
                        child: CircularProgressIndicator(
                          strokeWidth: 2,
                          color: Colors.white,
                        ),
                      ),
                    ),
                ],
              ),
            ),
          ),
        );
      }
      return Padding(
        padding: const EdgeInsets.only(bottom: 4),
        child: InkWell(
          borderRadius: BorderRadius.circular(12),
          onTap: () => widget.controller.requestMediaDownload(msg),
          child: Container(
            width: 220,
            padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
            decoration: BoxDecoration(
              color: cs.surface.withValues(alpha: 0.45),
              borderRadius: BorderRadius.circular(12),
            ),
            child: Row(
              children: [
                Icon(Icons.photo_rounded, color: cs.primary, size: 22),
                const SizedBox(width: 10),
                Expanded(
                  child: Text(
                    isDownloading ? tr.downloadingMediaLabel : tr.downloadMediaLabel,
                    style: theme.textTheme.bodySmall,
                  ),
                ),
                if (isDownloading)
                  const SizedBox(
                    width: 14,
                    height: 14,
                    child: CircularProgressIndicator(strokeWidth: 2),
                  )
                else
                  Icon(Icons.download_rounded, size: 18, color: cs.primary),
              ],
            ),
          ),
        ),
      );
    }

    // Video (3)
    if (msg.mediaType == 3) {
      return Padding(
        padding: const EdgeInsets.only(bottom: 6),
        child: MouseRegion(
          cursor: SystemMouseCursors.click,
          child: GestureDetector(
            onTap: () {
              if (hasLocal) {
                widget.controller.openLocalFile(msg.mediaPath);
              } else {
                widget.controller.requestMediaDownload(msg);
              }
            },
            child: ClipRRect(
              borderRadius: BorderRadius.circular(12),
              child: SizedBox(
                width: 260,
                height: hasThumb ? 160 : 72,
                child: Stack(
                  fit: StackFit.expand,
                  children: [
                    if (hasThumb)
                      Image.file(
                        File(msg.thumbPath),
                        fit: BoxFit.cover,
                        errorBuilder: (_, _, _) => Container(color: Colors.black26),
                      )
                    else
                      Container(color: cs.surface.withValues(alpha: 0.45)),
                    Container(color: Colors.black26),
                    Center(
                      child: Row(
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          Container(
                            width: 42,
                            height: 42,
                            decoration: BoxDecoration(
                              color: Colors.black54,
                              shape: BoxShape.circle,
                            ),
                            child: isDownloading && !hasLocal
                                ? const Padding(
                                    padding: EdgeInsets.all(10),
                                    child: CircularProgressIndicator(
                                      strokeWidth: 2.2,
                                      color: Colors.white,
                                    ),
                                  )
                                : Icon(
                                    hasLocal
                                        ? Icons.play_arrow_rounded
                                        : Icons.download_rounded,
                                    color: Colors.white,
                                    size: 24,
                                  ),
                          ),
                          if (!hasThumb) ...[
                            const SizedBox(width: 10),
                            Column(
                              mainAxisSize: MainAxisSize.min,
                              crossAxisAlignment: CrossAxisAlignment.start,
                              children: [
                                Text(
                                  tr.videoLabel,
                                  style: theme.textTheme.titleSmall?.copyWith(
                                    color: Colors.white,
                                  ),
                                ),
                                Text(
                                  hasLocal
                                      ? tr.openMediaLabel
                                      : (isDownloading
                                          ? tr.downloadingMediaLabel
                                          : tr.downloadMediaLabel),
                                  style: theme.textTheme.labelSmall?.copyWith(
                                    color: Colors.white70,
                                  ),
                                ),
                              ],
                            ),
                          ],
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
    }

    // Voice / Audio (2, 9)
    if (msg.mediaType == 2 || msg.mediaType == 9) {
      return Padding(
        padding: const EdgeInsets.only(bottom: 4),
        child: InkWell(
          borderRadius: BorderRadius.circular(12),
          onTap: () {
            if (hasLocal) {
              widget.controller.openLocalFile(msg.mediaPath);
            } else if (msg.downloadId.isNotEmpty) {
              widget.controller.requestMediaDownload(msg);
            }
          },
          child: Container(
            padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
            decoration: BoxDecoration(
              color: cs.surface.withValues(alpha: 0.4),
              borderRadius: BorderRadius.circular(12),
            ),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                Icon(
                  hasLocal ? Icons.play_circle_filled_rounded : Icons.mic_rounded,
                  color: cs.primary,
                  size: 22,
                ),
                const SizedBox(width: 8),
                Text(
                  tr.voiceLabel,
                  style: theme.textTheme.bodySmall,
                ),
              ],
            ),
          ),
        ),
      );
    }

    // File attachment (10)
    if (msg.mediaType == 10) {
      final fileName =
          (msg.text.isNotEmpty && msg.text != '[File]') ? msg.text : tr.fileLabel;
      return Padding(
        padding: const EdgeInsets.only(bottom: 4),
        child: InkWell(
          borderRadius: BorderRadius.circular(12),
          onTap: () {
            if (hasLocal) {
              widget.controller.openLocalFile(msg.mediaPath);
            } else if (msg.downloadId.isNotEmpty) {
              widget.controller.requestMediaDownload(msg);
            }
          },
          child: Container(
            padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
            decoration: BoxDecoration(
              color: cs.surface.withValues(alpha: 0.4),
              borderRadius: BorderRadius.circular(12),
            ),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                Icon(Icons.insert_drive_file_rounded, color: cs.primary, size: 22),
                const SizedBox(width: 8),
                Flexible(
                  child: Text(
                    fileName,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: theme.textTheme.bodySmall?.copyWith(
                      fontWeight: FontWeight.w500,
                    ),
                  ),
                ),
                const SizedBox(width: 8),
                Icon(
                  hasLocal ? Icons.open_in_new_rounded : Icons.download_rounded,
                  size: 16,
                  color: cs.primary,
                ),
              ],
            ),
          ),
        ),
      );
    }

    // Fallback image if any other mediaType has a local image file
    if (hasLocal) {
      return Padding(
        padding: const EdgeInsets.only(bottom: 6),
        child: ClipRRect(
          borderRadius: BorderRadius.circular(12),
          child: Image.file(
            File(msg.mediaPath),
            width: 240,
            fit: BoxFit.cover,
            errorBuilder: (_, _, _) => const SizedBox(),
          ),
        ),
      );
    }

    return const SizedBox.shrink();
  }

  void _showParticipantsDialog(
    BuildContext context,
    ViberChat chat,
    AppStrings tr,
  ) {
    final theme = Theme.of(context);
    final cs = theme.colorScheme;
    showDialog<void>(
      context: context,
      builder: (ctx) => ListenableBuilder(
        listenable: widget.controller,
        builder: (ctx, _) {
          final members = widget.controller.members;
          return AlertDialog(
            title: Row(
              children: [
                _buildAvatar(chat, cs),
                const SizedBox(width: 12),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(chat.name, style: theme.textTheme.titleMedium),
                      Text(
                        tr.participantsCount(members.length),
                        style: theme.textTheme.bodySmall?.copyWith(
                          color: cs.onSurfaceVariant,
                        ),
                      ),
                    ],
                  ),
                ),
              ],
            ),
            content: SizedBox(
              width: 400,
              height: 420,
              child: members.isEmpty
                  ? Center(
                      child: Text(
                        tr.noParticipants,
                        style: theme.textTheme.bodyMedium?.copyWith(
                          color: cs.onSurfaceVariant,
                        ),
                      ),
                    )
                  : ListView.builder(
                      itemCount: members.length,
                      itemBuilder: (_, i) {
                        final m = members[i];
                        final hasImg = m.avatarPath.isNotEmpty &&
                            File(m.avatarPath).existsSync();
                        return ListTile(
                          shape: RoundedRectangleBorder(
                            borderRadius: BorderRadius.circular(12),
                          ),
                          leading: hasImg
                              ? CircleAvatar(
                                  backgroundImage: FileImage(
                                    File(m.avatarPath),
                                  ),
                                )
                              : CircleAvatar(
                                  backgroundColor: cs.primaryContainer,
                                  foregroundColor: cs.onPrimaryContainer,
                                  child: Text(
                                    m.name.isNotEmpty
                                        ? m.name.characters.first.toUpperCase()
                                        : '?',
                                  ),
                                ),
                          title: Text(m.name),
                          subtitle: m.phone.isNotEmpty && m.phone != m.name
                              ? Text(m.phone)
                              : null,
                          trailing: m.isAdmin
                              ? Container(
                                  padding: const EdgeInsets.symmetric(
                                    horizontal: 8,
                                    vertical: 3,
                                  ),
                                  decoration: BoxDecoration(
                                    color: cs.primaryContainer,
                                    borderRadius: BorderRadius.circular(10),
                                  ),
                                  child: Text(
                                    tr.adminBadge,
                                    style: theme.textTheme.labelSmall?.copyWith(
                                      color: cs.onPrimaryContainer,
                                    ),
                                  ),
                                )
                              : null,
                        );
                      },
                    ),
            ),
            actions: [
              TextButton(
                onPressed: () => Navigator.of(ctx).pop(),
                child: const Text('OK'),
              ),
            ],
          );
        },
      ),
    );
  }

  Widget _buildConversationPane(
    ThemeData theme,
    ColorScheme cs,
    AppStrings tr,
  ) {
    final chat = widget.controller.selectedChat;
    if (chat == null) {
      return Center(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(
              Icons.chat_bubble_outline_rounded,
              size: 52,
              color: cs.outline,
            ),
            const SizedBox(height: 12),
            Text(
              tr.selectChatPrompt,
              style: theme.textTheme.bodyLarge?.copyWith(
                color: cs.onSurfaceVariant,
              ),
            ),
          ],
        ),
      );
    }

    final messages = widget.controller.messages;
    final membersCount = widget.controller.members.isNotEmpty
        ? widget.controller.members.length
        : chat.memberCount;
    final typing = widget.controller.typingSenderFor(chat.id);
    final subtitleText = typing != null
        ? tr.typingLabel(typing)
        : chat.isMyNotes
            ? tr.myNotesSubtitle
            : chat.isBusiness
                ? tr.businessChatSubtitle
                : (chat.isGroup && membersCount > 0
                    ? tr.participantsCount(membersCount)
                    : (_isReadablePhone(chat.peerNumber)
                        ? chat.peerNumber
                        : tr.directChatSubtitle));

    return Column(
      children: [
        // Conversation header (clickable to view participants)
        Container(
          padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
          decoration: BoxDecoration(
            color: cs.surface,
            border: Border(
              bottom: BorderSide(
                color: cs.outlineVariant.withValues(alpha: 0.35),
              ),
            ),
          ),
          child: Row(
            children: [
              Expanded(
                child: MouseRegion(
                  cursor: SystemMouseCursors.click,
                  child: Material(
                    color: Colors.transparent,
                    borderRadius: BorderRadius.circular(12),
                    child: InkWell(
                      borderRadius: BorderRadius.circular(12),
                      hoverColor: cs.onSurface.withValues(alpha: 0.07),
                      onTap: () => _showParticipantsDialog(context, chat, tr),
                      child: Padding(
                        padding: const EdgeInsets.symmetric(
                          horizontal: 6,
                          vertical: 4,
                        ),
                        child: Row(
                          children: [
                            _buildAvatar(chat, cs),
                            const SizedBox(width: 12),
                            Expanded(
                              child: Column(
                                crossAxisAlignment: CrossAxisAlignment.start,
                                children: [
                                  Text(
                                    chat.isMyNotes ? tr.myNotesTitle : chat.name,
                                    style: theme.textTheme.titleMedium,
                                    overflow: TextOverflow.ellipsis,
                                  ),
                                  if (subtitleText.isNotEmpty)
                                    Text(
                                      subtitleText,
                                      style:
                                          theme.textTheme.labelSmall?.copyWith(
                                        color: typing != null
                                            ? cs.primary
                                            : cs.onSurfaceVariant,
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
              ),
              IconButton(
                tooltip: tr.participants,
                onPressed: () => _showParticipantsDialog(context, chat, tr),
                icon: const Icon(Icons.group_rounded),
              ),
            ],
          ),
        ),
        // Messages list
        Expanded(
          child: messages.isEmpty
              ? Center(
                  child: Text(
                    tr.noMessagesYet,
                    style: theme.textTheme.bodyMedium?.copyWith(
                      color: cs.onSurfaceVariant,
                    ),
                  ),
                )
              : ListView.builder(
                  controller: _scrollCtrl,
                  padding: const EdgeInsets.all(16),
                  itemCount: messages.length +
                      (widget.controller.hasMoreMessages ? 1 : 0),
                  itemBuilder: (context, index) {
                    final showLoadEarlier = widget.controller.hasMoreMessages;
                    if (showLoadEarlier && index == 0) {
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
                    final msgIndex = showLoadEarlier ? index - 1 : index;
                    final msg = messages[msgIndex];
                    final prevMsg = msgIndex > 0 ? messages[msgIndex - 1] : null;
                    final curDate = _msgDate(msg.rawTimestamp);
                    final prevDate =
                        prevMsg != null ? _msgDate(prevMsg.rawTimestamp) : null;
                    final showDateDivider = curDate != null &&
                        (prevDate == null || !_isSameDay(prevDate, curDate));
                    final isPlaceholderBody = msg.text == '[Photo]' ||
                        msg.text == '[Video]' ||
                        msg.text == '[Voice message]' ||
                        msg.text == '[File]';
                    final showBodyText = msg.text.isNotEmpty &&
                        !(isPlaceholderBody &&
                            (msg.mediaType == 1 ||
                                msg.mediaType == 2 ||
                                msg.mediaType == 3 ||
                                msg.mediaType == 9 ||
                                msg.mediaType == 10));

                    return Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        if (showDateDivider)
                          Center(
                            child: Container(
                              margin: const EdgeInsets.symmetric(vertical: 10),
                              padding: const EdgeInsets.symmetric(
                                horizontal: 12,
                                vertical: 4,
                              ),
                              decoration: BoxDecoration(
                                color: cs.surfaceContainerHighest.withValues(
                                  alpha: 0.7,
                                ),
                                borderRadius: BorderRadius.circular(12),
                              ),
                              child: Text(
                                _formatDateDivider(curDate, tr),
                                style: theme.textTheme.labelSmall?.copyWith(
                                  color: cs.onSurfaceVariant,
                                ),
                              ),
                            ),
                          ),
                        Align(
                          alignment: msg.isOutgoing
                              ? Alignment.centerRight
                              : Alignment.centerLeft,
                          child: Container(
                            constraints: const BoxConstraints(maxWidth: 480),
                            margin: const EdgeInsets.symmetric(vertical: 3),
                            padding: const EdgeInsets.symmetric(
                              horizontal: 14,
                              vertical: 10,
                            ),
                            decoration: BoxDecoration(
                              color: msg.isOutgoing
                                  ? cs.primaryContainer
                                  : cs.surfaceContainerHigh,
                              borderRadius: BorderRadius.circular(18),
                            ),
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.start,
                              children: [
                                if (chat.isGroup &&
                                    !chat.isMyNotes &&
                                    !msg.isOutgoing &&
                                    msg.senderName.isNotEmpty)
                                  Padding(
                                    padding: const EdgeInsets.only(bottom: 4),
                                    child: Text(
                                      msg.senderName,
                                      style: theme.textTheme.labelSmall?.copyWith(
                                        color: cs.primary,
                                        fontWeight: FontWeight.w600,
                                      ),
                                    ),
                                  ),
                                _buildMediaContent(
                                  context,
                                  msg,
                                  theme,
                                  cs,
                                  tr,
                                ),
                                if (showBodyText)
                                  SelectableText(
                                    msg.text,
                                    style: theme.textTheme.bodyMedium?.copyWith(
                                      color: msg.isOutgoing
                                          ? cs.onPrimaryContainer
                                          : cs.onSurface,
                                    ),
                                  ),
                                if (msg.timestamp.isNotEmpty || msg.isOutgoing)
                                  Padding(
                                    padding: const EdgeInsets.only(top: 4),
                                    child: Row(
                                      mainAxisSize: MainAxisSize.min,
                                      children: [
                                        if (msg.timestamp.isNotEmpty)
                                          Text(
                                            msg.timestamp,
                                            style: theme.textTheme.labelSmall
                                                ?.copyWith(
                                              color: cs.onSurfaceVariant,
                                              fontFeatures: const [
                                                FontFeature.tabularFigures(),
                                              ],
                                            ),
                                          ),
                                        if (msg.isOutgoing) ...[
                                          const SizedBox(width: 4),
                                          Icon(
                                            msg.status >= 2
                                                ? Icons.done_all_rounded
                                                : Icons.done_rounded,
                                            size: 14,
                                            color: msg.status >= 3
                                                ? cs.primary
                                                : cs.onSurfaceVariant,
                                          ),
                                        ],
                                      ],
                                    ),
                                  ),
                              ],
                            ),
                          ),
                        ),
                      ],
                    );
                  },
                ),
        ),
        // Composer
        Container(
          padding: const EdgeInsets.fromLTRB(12, 8, 12, 12),
          decoration: BoxDecoration(
            color: cs.surface,
            border: Border(
              top: BorderSide(color: cs.outlineVariant.withValues(alpha: 0.35)),
            ),
          ),
          child: Row(
            children: [
              Expanded(
                child: TextField(
                  controller: _msgCtrl,
                  onChanged: (_) => widget.controller.notifyTyping(),
                  onSubmitted: (_) => _send(),
                  decoration: InputDecoration(
                    hintText: tr.messageHint,
                    filled: true,
                    fillColor: cs.surfaceContainerHigh,
                    contentPadding: const EdgeInsets.symmetric(
                      horizontal: 16,
                      vertical: 12,
                    ),
                    border: OutlineInputBorder(
                      borderRadius: BorderRadius.circular(ExpressiveShape.full),
                      borderSide: BorderSide.none,
                    ),
                  ),
                ),
              ),
              const SizedBox(width: 8),
              FilledButton(
                onPressed: _send,
                style: FilledButton.styleFrom(
                  shape: const CircleBorder(),
                  padding: const EdgeInsets.all(14),
                ),
                child: const Icon(Icons.send_rounded, size: 20),
              ),
            ],
          ),
        ),
      ],
    );
  }
}
