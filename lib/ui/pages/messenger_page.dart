import 'dart:io';

import 'package:file_picker/file_picker.dart';
import 'package:kequi/kequi.dart';
import 'package:material_ui/material_ui.dart';

import '../../core/app_strings.dart';
import '../../core/viber_models.dart';
import '../../core/vitter_controller.dart';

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

  @override
  void dispose() {
    _searchCtrl.dispose();
    _msgCtrl.dispose();
    super.dispose();
  }

  Future<void> _send() async {
    final text = _msgCtrl.text.trim();
    if (text.isEmpty) return;
    _msgCtrl.clear();
    await widget.controller.sendMessage(text);
  }

  Future<void> _pickAndSendFile() async {
    final files = await FilePicker.pickFiles();
    if (files.isEmpty) return;
    final path = files.first.path;
    if (path == null || path.isEmpty) return;
    await widget.controller.sendMessage(path);
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final cs = theme.colorScheme;
    final tr = AppStrings.of(context);
    final ctrl = widget.controller;
    final call = ctrl.callState;
    final sync = ctrl.syncState;

    return Scaffold(
      body: Column(
        children: [
          if (call.isActive) _buildCallBanner(theme, cs, tr, call),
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
                              prefixIcon: const Icon(Icons.search_rounded, size: 20),
                              isDense: true,
                              filled: true,
                              fillColor: cs.surfaceContainerHigh,
                              border: OutlineInputBorder(
                                borderRadius: BorderRadius.circular(ExpressiveShape.full),
                                borderSide: BorderSide.none,
                              ),
                            ),
                          ),
                        ),
                        Expanded(child: _buildChatList(theme, cs, tr)),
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
                    '${tr.syncHistoryInProgress}${pct > 0 ? ' · $pct%' : ''}',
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
            const SizedBox(width: 12),
            TextButton(
              onPressed: widget.controller.cancelHistorySync,
              child: Text(tr.syncHistoryCancel),
            ),
          ],
        ),
      ),
    );
  }

  Widget _buildCallBanner(
    ThemeData theme,
    ColorScheme cs,
    AppStrings tr,
    ViberCallState call,
  ) {
    return Material(
      color: cs.primaryContainer,
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 8),
        child: Row(
          children: [
            Icon(
              call.isVideo ? Icons.videocam_rounded : Icons.call_rounded,
              color: cs.onPrimaryContainer,
              size: 20,
            ),
            const SizedBox(width: 10),
            Expanded(
              child: Text(
                call.isEstablished ? tr.audioCall : '${tr.audioCall}…',
                style: theme.textTheme.titleSmall?.copyWith(
                  color: cs.onPrimaryContainer,
                ),
              ),
            ),
            IconButton(
              onPressed: widget.controller.toggleCallMute,
              icon: Icon(
                call.isMuted ? Icons.mic_off_rounded : Icons.mic_rounded,
                color: cs.onPrimaryContainer,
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
            child: Icon(Icons.forum_rounded, size: 18, color: cs.onPrimaryContainer),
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

  Widget _buildChatList(ThemeData theme, ColorScheme cs, AppStrings tr) {
    final chats = widget.controller.chats;
    if (chats.isEmpty) {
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
                style: theme.textTheme.bodySmall?.copyWith(color: cs.onSurfaceVariant),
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
        final radius = BorderRadius.circular(ExpressiveShape.medium);
        return Padding(
          padding: const EdgeInsets.symmetric(vertical: 2),
          child: Material(
            color: selected
                ? cs.secondaryContainer.withValues(alpha: 0.75)
                : Colors.transparent,
            borderRadius: radius,
            child: InkWell(
              borderRadius: radius,
              hoverColor: cs.onSurface.withValues(alpha: 0.07),
              splashColor: cs.primary.withValues(alpha: 0.12),
              onTap: () => widget.controller.openChat(chat.id),
              child: Padding(
                padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 9),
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
                              Expanded(
                                child: Text(
                                  chat.name,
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
                                    fontFeatures: const [FontFeature.tabularFigures()],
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
                                  chat.lastMessage.isNotEmpty
                                      ? chat.lastMessage
                                      : ' ',
                                  maxLines: 1,
                                  overflow: TextOverflow.ellipsis,
                                  style: theme.textTheme.bodySmall?.copyWith(
                                    color: cs.onSurfaceVariant,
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
                                    style: theme.textTheme.labelSmall?.copyWith(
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
        );
      },
    );
  }

  Widget _buildAvatar(ViberChat chat, ColorScheme cs) {
    if (chat.avatarPath.isNotEmpty && File(chat.avatarPath).existsSync()) {
      return CircleAvatar(
        backgroundImage: FileImage(File(chat.avatarPath)),
      );
    }
    final initial = chat.name.isNotEmpty ? chat.name.characters.first.toUpperCase() : '?';
    return CircleAvatar(
      backgroundColor: cs.primaryContainer,
      foregroundColor: cs.onPrimaryContainer,
      child: Text(initial),
    );
  }

  void _showParticipantsDialog(
    BuildContext context,
    ViberChat chat,
    AppStrings tr,
  ) {
    final members = widget.controller.members;
    final theme = Theme.of(context);
    final cs = theme.colorScheme;
    showDialog<void>(
      context: context,
      builder: (ctx) => AlertDialog(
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
                              backgroundImage: FileImage(File(m.avatarPath)),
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
      ),
    );
  }

  Widget _buildConversationPane(ThemeData theme, ColorScheme cs, AppStrings tr) {
    final chat = widget.controller.selectedChat;
    if (chat == null) {
      return Center(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(Icons.chat_bubble_outline_rounded, size: 52, color: cs.outline),
            const SizedBox(height: 12),
            Text(
              tr.selectChatPrompt,
              style: theme.textTheme.bodyLarge?.copyWith(color: cs.onSurfaceVariant),
            ),
          ],
        ),
      );
    }

    final messages = widget.controller.messages;
    final membersCount = widget.controller.members.length;

    return Column(
      children: [
        // Conversation header (clickable to view participants)
        Container(
          padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
          decoration: BoxDecoration(
            color: cs.surface,
            border: Border(
              bottom: BorderSide(color: cs.outlineVariant.withValues(alpha: 0.35)),
            ),
          ),
          child: Row(
            children: [
              Expanded(
                child: Material(
                  color: Colors.transparent,
                  borderRadius: BorderRadius.circular(12),
                  child: InkWell(
                    borderRadius: BorderRadius.circular(12),
                    hoverColor: cs.onSurface.withValues(alpha: 0.06),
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
                                Text(chat.name, style: theme.textTheme.titleMedium),
                                if (membersCount > 0)
                                  Text(
                                    tr.participantsCount(membersCount),
                                    style: theme.textTheme.labelSmall?.copyWith(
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
              IconButton(
                tooltip: tr.participants,
                onPressed: () => _showParticipantsDialog(context, chat, tr),
                icon: const Icon(Icons.group_rounded),
              ),
              IconButton(
                tooltip: tr.audioCall,
                onPressed: () =>
                    widget.controller.startCall(chatId: chat.id, video: false),
                icon: const Icon(Icons.call_rounded),
              ),
              IconButton(
                tooltip: tr.videoCall,
                onPressed: () =>
                    widget.controller.startCall(chatId: chat.id, video: true),
                icon: const Icon(Icons.videocam_rounded),
              ),
              IconButton(
                tooltip: chat.isMuted ? tr.unmuteChat : tr.muteChat,
                onPressed: widget.controller.toggleMuteCurrentChat,
                icon: Icon(
                  chat.isMuted
                      ? Icons.notifications_off_rounded
                      : Icons.notifications_rounded,
                ),
              ),
              PopupMenuButton<String>(
                onSelected: (v) {
                  if (v == 'leave') widget.controller.leaveCurrentChat();
                },
                itemBuilder: (_) => [
                  PopupMenuItem(value: 'leave', child: Text(tr.leaveChat)),
                ],
              ),
            ],
          ),
        ),
        // Messages list
        Expanded(
          child: ListView.builder(
            padding: const EdgeInsets.all(16),
            itemCount: messages.length + 1,
            itemBuilder: (context, index) {
              if (index == 0) {
                return Center(
                  child: Padding(
                    padding: const EdgeInsets.only(bottom: 12),
                    child: TextButton.icon(
                      onPressed: widget.controller.loadMoreMessages,
                      icon: const Icon(Icons.history_rounded, size: 18),
                      label: Text(tr.loadEarlier),
                    ),
                  ),
                );
              }
              final msg = messages[index - 1];
              return Align(
                alignment:
                    msg.isOutgoing ? Alignment.centerRight : Alignment.centerLeft,
                child: Container(
                  constraints: const BoxConstraints(maxWidth: 480),
                  margin: const EdgeInsets.symmetric(vertical: 4),
                  padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
                  decoration: BoxDecoration(
                    color: msg.isOutgoing
                        ? cs.primaryContainer
                        : cs.surfaceContainerHigh,
                    borderRadius: BorderRadius.circular(18),
                  ),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      if (!msg.isOutgoing && msg.senderName.isNotEmpty)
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
                      SelectableText(
                        msg.text,
                        style: theme.textTheme.bodyMedium?.copyWith(
                          color: msg.isOutgoing
                              ? cs.onPrimaryContainer
                              : cs.onSurface,
                        ),
                      ),
                      if (msg.timestamp.isNotEmpty)
                        Padding(
                          padding: const EdgeInsets.only(top: 4),
                          child: Text(
                            msg.timestamp,
                            style: theme.textTheme.labelSmall?.copyWith(
                              color: cs.onSurfaceVariant,
                            ),
                          ),
                        ),
                    ],
                  ),
                ),
              );
            },
          ),
        ),
        // Composer
        if (!chat.isReadOnly)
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
                IconButton(
                  tooltip: tr.attachFile,
                  onPressed: _pickAndSendFile,
                  icon: const Icon(Icons.attach_file_rounded),
                ),
                const SizedBox(width: 4),
                Expanded(
                  child: TextField(
                    controller: _msgCtrl,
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
