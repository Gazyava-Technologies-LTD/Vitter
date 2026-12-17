import 'dart:io';

import 'package:kequi/kequi.dart';
import 'package:material_ui/material_ui.dart';

import '../../core/app_strings.dart';
import '../../core/viber_models.dart';
import '../../core/vitter_controller.dart';
import '../widgets/profile_panel.dart';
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
  final _scrollCtrl = ScrollController();

  String? _lastChatId;
  int _lastMsgCount = 0;
  _SidebarTab _sidebarTab = _SidebarTab.chats;

  // Right-side 1:1 Viber Profile / Chat Info panel state
  ProfilePanelMode? _profileMode;
  ViberMember? _profileMember;

  // Inline in-chat search state
  bool _chatSearchOpen = false;
  List<ViberMessage> _chatSearchResults = const [];
  bool _dismissedResyncBanner = false;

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
    _chatSearchCtrl.dispose();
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
      if (_profileMode == ProfilePanelMode.memberProfile) {
        _profileMode = ProfilePanelMode.chatInfo;
        _profileMember = null;
      }
    }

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
    final tr = AppStrings.of(context);
    final ctrl = widget.controller;
    final sync = ctrl.syncState;
    final selectedChat = ctrl.selectedChat;
    final showRightPanel = _profileMode != null &&
        (_profileMode == ProfilePanelMode.myProfile ||
            selectedChat != null ||
            _profileMember != null);

    return Scaffold(
      body: Column(
        children: [
          if (sync.active)
            _buildSyncBanner(theme, cs, tr, sync)
          else if (ctrl.needsMetadataResync && !_dismissedResyncBanner)
            _buildMetadataResyncBanner(theme, cs, tr, ctrl),
          Expanded(
            child: Row(
              children: [
                // Left sidebar pane (340px on 4px grid)
                SizedBox(
                  width: 340,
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
                          padding: const EdgeInsets.fromLTRB(12, 0, 12, 8),
                          child: Row(
                            children: [
                              Expanded(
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
                                    contentPadding: const EdgeInsets.symmetric(
                                      horizontal: 12,
                                      vertical: 10,
                                    ),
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
                              const SizedBox(width: 6),
                              IconButton(
                                tooltip: tr.unreadFilterTooltip,
                                isSelected: ctrl.unreadOnly,
                                onPressed: () =>
                                    ctrl.setUnreadOnly(!ctrl.unreadOnly),
                                style: IconButton.styleFrom(
                                  backgroundColor: ctrl.unreadOnly
                                      ? cs.primaryContainer
                                      : cs.surfaceContainerHigh,
                                  foregroundColor: ctrl.unreadOnly
                                      ? cs.onPrimaryContainer
                                      : cs.onSurfaceVariant,
                                ),
                                icon: Icon(
                                  ctrl.unreadOnly
                                      ? Icons.mark_chat_unread_rounded
                                      : Icons.mark_chat_unread_outlined,
                                  size: 19,
                                ),
                              ),
                            ],
                          ),
                        ),
                        _buildSidebarTabs(theme, cs, tr, ctrl),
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
                // Center active conversation pane
                Expanded(child: _buildConversationPane(theme, cs, tr)),
                // Right 1:1 Viber Profile / Chat Info pane
                if (showRightPanel)
                  ViberProfilePanel(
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
              ],
            ),
          ),
        ],
      ),
    );
  }

  Widget _buildSidebarTabs(
    ThemeData theme,
    ColorScheme cs,
    AppStrings tr,
    VitterController ctrl,
  ) {
    final items = [
      (_SidebarTab.chats, tr.navChats, ctrl.filteredChats.length),
      (_SidebarTab.business, tr.navBusiness, ctrl.businessChats.length),
      (_SidebarTab.contacts, tr.navContacts, ctrl.contacts.length),
    ];

    return Padding(
      padding: const EdgeInsets.fromLTRB(12, 0, 12, 8),
      child: Container(
        height: 36,
        padding: const EdgeInsets.all(3),
        decoration: BoxDecoration(
          color: cs.surfaceContainerHigh,
          borderRadius: BorderRadius.circular(12),
        ),
        child: Row(
          children: [
            for (final (tab, label, count) in items)
              Expanded(
                child: MouseRegion(
                  cursor: SystemMouseCursors.click,
                  child: GestureDetector(
                    onTap: () => setState(() => _sidebarTab = tab),
                    child: AnimatedContainer(
                      duration: const Duration(milliseconds: 140),
                      alignment: Alignment.center,
                      padding: const EdgeInsets.symmetric(horizontal: 6),
                      decoration: BoxDecoration(
                        color: _sidebarTab == tab
                            ? cs.secondaryContainer
                            : Colors.transparent,
                        borderRadius: BorderRadius.circular(9),
                      ),
                      child: Row(
                        mainAxisAlignment: MainAxisAlignment.center,
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          Flexible(
                            child: Text(
                              label,
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: theme.textTheme.labelMedium?.copyWith(
                                color: _sidebarTab == tab
                                    ? cs.onSecondaryContainer
                                    : cs.onSurfaceVariant,
                                fontWeight: _sidebarTab == tab
                                    ? FontWeight.w600
                                    : FontWeight.w500,
                              ),
                            ),
                          ),
                          const SizedBox(width: 4),
                          Text(
                            '$count',
                            style: theme.textTheme.labelSmall?.copyWith(
                              color: _sidebarTab == tab
                                  ? cs.onSecondaryContainer
                                      .withValues(alpha: 0.78)
                                  : cs.onSurfaceVariant.withValues(alpha: 0.7),
                              fontFeatures: const [
                                FontFeature.tabularFigures(),
                              ],
                            ),
                          ),
                        ],
                      ),
                    ),
                  ),
                ),
              ),
          ],
        ),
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
            Icon(Icons.sync_rounded, color: cs.onSecondaryContainer, size: 18),
            const SizedBox(width: 10),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    label,
                    style: theme.textTheme.labelLarge?.copyWith(
                      color: cs.onSecondaryContainer,
                    ),
                  ),
                  const SizedBox(height: 4),
                  ClipRRect(
                    borderRadius: BorderRadius.circular(4),
                    child: LinearProgressIndicator(
                      minHeight: 3,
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

  Widget _buildSidebarHeader(ThemeData theme, ColorScheme cs, AppStrings tr) {
    final acc = widget.controller.account;
    final initial = acc.displayName.isNotEmpty
        ? acc.displayName.characters.first.toUpperCase()
        : 'V';

    return Padding(
      padding: const EdgeInsets.fromLTRB(10, 10, 8, 8),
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
                  hoverColor: cs.onSurface.withValues(alpha: 0.06),
                  onTap: _openMyProfile,
                  child: Padding(
                    padding: const EdgeInsets.symmetric(
                      horizontal: 4,
                      vertical: 4,
                    ),
                    child: Row(
                      children: [
                        Stack(
                          children: [
                            CircleAvatar(
                              radius: 17,
                              backgroundColor: cs.primaryContainer,
                              foregroundColor: cs.onPrimaryContainer,
                              child: Text(
                                initial,
                                style: theme.textTheme.titleSmall?.copyWith(
                                  color: cs.onPrimaryContainer,
                                ),
                              ),
                            ),
                            Positioned(
                              right: 0,
                              bottom: 0,
                              child: Container(
                                width: 10,
                                height: 10,
                                decoration: BoxDecoration(
                                  color: acc.connected
                                      ? const Color(0xFF4CAF50)
                                      : cs.outline,
                                  shape: BoxShape.circle,
                                  border: Border.all(
                                    color: cs.surfaceContainerLow,
                                    width: 1.5,
                                  ),
                                ),
                              ),
                            ),
                          ],
                        ),
                        const SizedBox(width: 10),
                        Expanded(
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Text(
                                acc.displayName.isNotEmpty &&
                                        !(widget.controller.hideOwnPhone &&
                                            acc.displayName == acc.phone)
                                    ? acc.displayName
                                    : tr.appName,
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                                style: theme.textTheme.titleSmall,
                              ),
                              Text(
                                acc.connected
                                    ? tr.connectedToViber
                                    : tr.connectingToViber,
                                style: theme.textTheme.labelSmall?.copyWith(
                                  color: acc.connected
                                      ? cs.primary
                                      : cs.onSurfaceVariant,
                                ),
                                overflow: TextOverflow.ellipsis,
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
            tooltip: tr.syncNow,
            onPressed: widget.controller.startHistorySync,
            icon: const Icon(Icons.sync_rounded, size: 19),
          ),
          IconButton(
            tooltip: tr.markAllRead,
            onPressed: widget.controller.markAllChatsRead,
            icon: const Icon(Icons.done_all_rounded, size: 19),
          ),
          IconButton(
            tooltip: tr.navSettings,
            onPressed: widget.onOpenSettings,
            icon: const Icon(Icons.settings_rounded, size: 19),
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
        final displayName = c.name.isNotEmpty
            ? c.name
            : (widget.controller.hideOthersPhones
                ? tr.phoneHiddenLabel
                : c.phoneNumber);
        final initial = displayName.isNotEmpty
            ? displayName.characters.first.toUpperCase()
            : '?';
        final hasAvatar =
            c.avatarPath.isNotEmpty && File(c.avatarPath).existsSync();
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
                    vertical: 8,
                  ),
                  child: Row(
                    children: [
                      hasAvatar
                          ? CircleAvatar(
                              backgroundImage: FileImage(File(c.avatarPath)),
                            )
                          : CircleAvatar(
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
                            if (!widget.controller.hideOthersPhones &&
                                _isReadablePhone(c.phoneNumber) &&
                                c.phoneNumber != displayName)
                              Text(
                                c.phoneNumber.startsWith('+')
                                    ? c.phoneNumber
                                    : '+${c.phoneNumber}',
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                                style: theme.textTheme.bodySmall?.copyWith(
                                  color: cs.onSurfaceVariant,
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
                Icon(Icons.storefront_rounded, size: 36, color: cs.outline),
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
              Icon(Icons.sync_rounded, size: 36, color: cs.primary),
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
                    vertical: 8,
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
                                    chat.isMyNotes
                                        ? tr.myNotesTitle
                                        : chat.name,
                                    maxLines: 1,
                                    overflow: TextOverflow.ellipsis,
                                    style: theme.textTheme.titleSmall?.copyWith(
                                      fontWeight: chat.unreadCount > 0
                                          ? FontWeight.w700
                                          : FontWeight.w500,
                                    ),
                                  ),
                                ),
                                if (chat.isMuted) ...[
                                  const SizedBox(width: 4),
                                  Icon(
                                    Icons.volume_off_rounded,
                                    size: 13,
                                    color: cs.onSurfaceVariant
                                        .withValues(alpha: 0.7),
                                  ),
                                ],
                                if (chat.isPinned) ...[
                                  const SizedBox(width: 4),
                                  Icon(
                                    Icons.push_pin_rounded,
                                    size: 13,
                                    color: cs.onSurfaceVariant
                                        .withValues(alpha: 0.7),
                                  ),
                                ],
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
                            const SizedBox(height: 2),
                            Row(
                              children: [
                                Expanded(
                                  child: Builder(
                                    builder: (_) {
                                      final draft =
                                          widget.controller.draftFor(chat.id);
                                      final hasDraft = draft.trim().isNotEmpty;
                                      final previewText = typing != null
                                          ? tr.typingLabel(typing)
                                          : hasDraft
                                              ? '${tr.draftPrefix}${draft.trim()}'
                                              : (chat.lastMessage.isNotEmpty
                                                  ? chat.lastMessage
                                                  : (chat.isGroup &&
                                                          chat.memberCount > 0
                                                      ? tr.participantsCount(
                                                          chat.memberCount,
                                                        )
                                                      : ' '));
                                      return Text(
                                        previewText,
                                        maxLines: 1,
                                        overflow: TextOverflow.ellipsis,
                                        style: theme.textTheme.bodySmall
                                            ?.copyWith(
                                          color: typing != null
                                              ? cs.primary
                                              : (hasDraft
                                                  ? cs.error
                                                  : cs.onSurfaceVariant),
                                          fontStyle: typing != null
                                              ? FontStyle.italic
                                              : FontStyle.normal,
                                        ),
                                      );
                                    },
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
                                      color: chat.isMuted
                                          ? cs.outline
                                          : cs.primary,
                                      borderRadius: BorderRadius.circular(12),
                                    ),
                                    child: Text(
                                      '${chat.unreadCount}',
                                      style: theme.textTheme.labelSmall
                                          ?.copyWith(
                                        color: cs.onPrimary,
                                        fontWeight: FontWeight.w600,
                                        fontFeatures: const [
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
              size: 48,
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

    final isSearching =
        _chatSearchOpen && _chatSearchCtrl.text.trim().isNotEmpty;
    final messages =
        isSearching ? _chatSearchResults : widget.controller.messages;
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
    final subtitleText = typing != null
        ? tr.typingLabel(typing)
        : chat.isMyNotes
            ? tr.myNotesSubtitle
            : chat.isBusiness
                ? tr.businessChatSubtitle
                : (chat.isGroup && membersCount > 0
                    ? tr.participantsCount(membersCount)
                    : (showPeerPhone
                        ? (readablePhone.startsWith('+')
                            ? readablePhone
                            : '+$readablePhone')
                        : tr.directChatSubtitle));

    return Column(
      children: [
        // Conversation header (56px height matching right panel header)
        Container(
          height: 56,
          padding: const EdgeInsets.symmetric(horizontal: 12),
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
                    borderRadius: BorderRadius.circular(10),
                    child: InkWell(
                      borderRadius: BorderRadius.circular(10),
                      hoverColor: cs.onSurface.withValues(alpha: 0.06),
                      onTap: _openChatInfo,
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
                                mainAxisAlignment: MainAxisAlignment.center,
                                crossAxisAlignment: CrossAxisAlignment.start,
                                children: [
                                  Text(
                                    chat.isMyNotes
                                        ? tr.myNotesTitle
                                        : chat.name,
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
                  _chatSearchOpen ? Icons.search_off_rounded : Icons.search_rounded,
                  size: 20,
                  color: _chatSearchOpen ? cs.primary : null,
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
                      ? cs.primary
                      : null,
                ),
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
        // Messages list
        Expanded(
          child: messages.isEmpty
              ? Center(
                  child: Text(
                    isSearching ? tr.noSearchMatches : tr.noMessagesYet,
                    style: theme.textTheme.bodyMedium?.copyWith(
                      color: cs.onSurfaceVariant,
                    ),
                  ),
                )
              : ListView.builder(
                  controller: _scrollCtrl,
                  padding: const EdgeInsets.all(16),
                  itemCount: messages.length +
                      (!isSearching && widget.controller.hasMoreMessages
                          ? 1
                          : 0),
                  itemBuilder: (context, index) {
                    final showLoadEarlier =
                        !isSearching && widget.controller.hasMoreMessages;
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
                              borderRadius: BorderRadius.circular(16),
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
                                    child: MouseRegion(
                                      cursor: SystemMouseCursors.click,
                                      child: GestureDetector(
                                        onTap: () => _openSenderProfile(msg),
                                        child: Text(
                                          msg.senderName,
                                          style: theme.textTheme.labelSmall
                                              ?.copyWith(
                                            color: cs.primary,
                                            fontWeight: FontWeight.w600,
                                          ),
                                        ),
                                      ),
                                    ),
                                  ),
                                ViberMessageContent(
                                  message: msg,
                                  controller: widget.controller,
                                  onOpenImage: (p) =>
                                      _showImageLightbox(context, p),
                                  onOpenContact: (phone) =>
                                      widget.controller.openChat('peer:$phone'),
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
                  onChanged: (v) {
                    final cid = widget.controller.selectedChatId;
                    if (cid != null) {
                      widget.controller.setDraft(cid, v);
                    }
                    widget.controller.notifyTyping();
                  },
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
