import 'dart:io';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../core/app_strings.dart';
import '../../core/viber_models.dart';
import '../../core/vitter_controller.dart';
import 'compose_dialogs.dart';
import 'viber_message_content.dart';

enum ProfilePanelMode { chatInfo, memberProfile, myProfile }

/// 1:1 Viber Desktop right-side Info & Profile panel (340px pane).
/// Shows chat/group/business/notes profile, mute/pin/search quick actions,
/// real SQLite-backed Shared Media / Files / Links tabs, clickable group members,
/// individual user profile drill-down, and own account profile.
class ViberProfilePanel extends StatefulWidget {
  const ViberProfilePanel({
    super.key,
    required this.controller,
    required this.mode,
    required this.onClose,
    required this.onOpenImage,
    required this.onTriggerSearch,
    required this.onOpenSettings,
    this.chat,
    this.member,
    this.onBackToGroup,
    this.onSelectMember,
  });

  final VitterController controller;
  final ProfilePanelMode mode;
  final VoidCallback onClose;
  final ValueChanged<String> onOpenImage;
  final VoidCallback onTriggerSearch;
  final VoidCallback onOpenSettings;
  final ViberChat? chat;
  final ViberMember? member;
  final VoidCallback? onBackToGroup;
  final ValueChanged<ViberMember>? onSelectMember;

  @override
  State<ViberProfilePanel> createState() => _ViberProfilePanelState();
}

class _ViberProfilePanelState extends State<ViberProfilePanel> {
  int _sharedTab = 0; // 0 = Media, 1 = Files, 2 = Links

  static bool _isReadablePhone(String s) {
    final bare = s.startsWith('+') ? s.substring(1) : s;
    return bare.length >= 6 &&
        bare.length <= 16 &&
        RegExp(r'^\d+$').hasMatch(bare);
  }

  String _formatPhone(String raw) {
    final trimmed = raw.trim();
    if (trimmed.isEmpty) return '';
    return trimmed.startsWith('+') ? trimmed : '+$trimmed';
  }

  void _copyText(BuildContext context, String value, AppStrings tr) {
    Clipboard.setData(ClipboardData(text: value));
    ScaffoldMessenger.of(context).showSnackBar(
      SnackBar(
        content: Text(tr.copiedToast),
        duration: const Duration(seconds: 2),
      ),
    );
  }

  String _formatOnlineSubtitle(ViberOnlineStatus st, AppStrings tr) {
    if (st.isOnline) return tr.onlineNowLabel;
    if (st.lastOnlineMs <= 0) return '';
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

  Future<bool> _confirmDialog(
    BuildContext context,
    String title,
    String message,
    String confirmLabel,
  ) async {
    final tr = AppStrings.of(context);
    final res = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text(title),
        content: Text(message),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(false),
            child: Text(tr.cancelLabel),
          ),
          FilledButton(
            onPressed: () => Navigator.of(ctx).pop(true),
            child: Text(confirmLabel),
          ),
        ],
      ),
    );
    return res == true;
  }

  Future<void> _showAddMembersToGroup(BuildContext context, ViberChat chat) async {
    final tr = AppStrings.of(context);
    final existing = widget.controller.members
        .map((m) => m.phone.isNotEmpty ? m.phone : m.contactId)
        .toSet();
    final candidates = widget.controller.contacts
        .where((c) => c.phoneNumber.isNotEmpty && !existing.contains(c.phoneNumber))
        .toList();
    final chosen = <String>{};
    final ok = await showDialog<bool>(
      context: context,
      builder: (ctx) => StatefulBuilder(
        builder: (ctx, setState) => AlertDialog(
          title: Text(tr.addMembersTitle),
          content: SizedBox(
            width: 360,
            height: 320,
            child: ListView.builder(
              itemCount: candidates.length,
              itemBuilder: (_, idx) {
                final c = candidates[idx];
                return CheckboxListTile(
                  dense: true,
                  value: chosen.contains(c.phoneNumber),
                  title: Text(c.name.isNotEmpty ? c.name : c.phoneNumber),
                  subtitle: Text(c.phoneNumber),
                  onChanged: (v) => setState(() {
                    if (v == true) {
                      chosen.add(c.phoneNumber);
                    } else {
                      chosen.remove(c.phoneNumber);
                    }
                  }),
                );
              },
            ),
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.of(ctx).pop(false),
              child: Text(tr.cancelLabel),
            ),
            FilledButton(
              onPressed: () => Navigator.of(ctx).pop(chosen.isNotEmpty),
              child: Text(tr.saveLabel),
            ),
          ],
        ),
      ),
    );
    if (ok == true && chosen.isNotEmpty) {
      widget.controller.groupAddMembers(chat.groupId, chosen.toList());
    }
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final cs = theme.colorScheme;
    final tr = AppStrings.of(context);

    return Container(
      width: 340,
      decoration: BoxDecoration(
        color: cs.surfaceContainerLow,
        border: Border(
          left: BorderSide(color: cs.outlineVariant.withValues(alpha: 0.35)),
        ),
      ),
      child: Column(
        children: [
          _buildPanelHeader(theme, cs, tr),
          Expanded(
            child: switch (widget.mode) {
              ProfilePanelMode.myProfile => _buildMyProfileBody(theme, cs, tr),
              ProfilePanelMode.memberProfile =>
                _buildMemberProfileBody(theme, cs, tr),
              ProfilePanelMode.chatInfo => _buildChatInfoBody(theme, cs, tr),
            },
          ),
        ],
      ),
    );
  }

  Widget _buildPanelHeader(ThemeData theme, ColorScheme cs, AppStrings tr) {
    final title = switch (widget.mode) {
      ProfilePanelMode.myProfile => tr.myProfileTitle,
      ProfilePanelMode.memberProfile => tr.profileTitle,
      ProfilePanelMode.chatInfo => tr.chatInfoTitle,
    };

    return Container(
      height: 56,
      padding: const EdgeInsets.symmetric(horizontal: 12),
      decoration: BoxDecoration(
        color: cs.surface,
        border: Border(
          bottom: BorderSide(color: cs.outlineVariant.withValues(alpha: 0.35)),
        ),
      ),
      child: Row(
        children: [
          if (widget.mode == ProfilePanelMode.memberProfile &&
              widget.onBackToGroup != null)
            IconButton(
              onPressed: widget.onBackToGroup,
              icon: const Icon(Icons.arrow_back_rounded, size: 20),
            ),
          const SizedBox(width: 4),
          Expanded(
            child: Text(
              title,
              style: theme.textTheme.titleMedium,
              overflow: TextOverflow.ellipsis,
            ),
          ),
          IconButton(
            onPressed: widget.onClose,
            icon: const Icon(Icons.close_rounded, size: 20),
          ),
        ],
      ),
    );
  }

  Widget _buildLargeAvatar({
    required String imagePath,
    required String fallbackName,
    required ColorScheme cs,
    bool isMyNotes = false,
    bool isBusiness = false,
  }) {
    final hasFile = imagePath.isNotEmpty && File(imagePath).existsSync();
    final initial = fallbackName.isNotEmpty
        ? fallbackName.characters.first.toUpperCase()
        : '?';

    final avatar = isMyNotes
        ? CircleAvatar(
            radius: 42,
            backgroundColor: cs.tertiaryContainer,
            foregroundColor: cs.onTertiaryContainer,
            child: const Icon(Icons.bookmark_rounded, size: 36),
          )
        : hasFile
            ? CircleAvatar(
                radius: 42,
                backgroundImage: FileImage(File(imagePath)),
              )
            : CircleAvatar(
                radius: 42,
                backgroundColor:
                    isBusiness ? cs.secondaryContainer : cs.primaryContainer,
                foregroundColor: isBusiness
                    ? cs.onSecondaryContainer
                    : cs.onPrimaryContainer,
                child: isBusiness
                    ? const Icon(Icons.storefront_rounded, size: 34)
                    : Text(
                        initial,
                        style: const TextStyle(
                          fontSize: 30,
                          fontWeight: FontWeight.w600,
                        ),
                      ),
              );

    if (!hasFile) return avatar;
    return MouseRegion(
      cursor: SystemMouseCursors.click,
      child: GestureDetector(
        onTap: () => widget.onOpenImage(imagePath),
        child: avatar,
      ),
    );
  }

  Widget _buildActionButton({
    required IconData icon,
    required String label,
    required VoidCallback onTap,
    required ThemeData theme,
    required ColorScheme cs,
    bool active = false,
  }) {
    return Expanded(
      child: InkWell(
        borderRadius: BorderRadius.circular(12),
        onTap: onTap,
        child: Padding(
          padding: const EdgeInsets.symmetric(vertical: 8, horizontal: 4),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              Container(
                width: 40,
                height: 40,
                decoration: BoxDecoration(
                  color: active
                      ? cs.primaryContainer
                      : cs.surfaceContainerHighest,
                  shape: BoxShape.circle,
                ),
                child: Icon(
                  icon,
                  size: 20,
                  color: active ? cs.onPrimaryContainer : cs.onSurface,
                ),
              ),
              const SizedBox(height: 6),
              Text(
                label,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: theme.textTheme.labelSmall?.copyWith(
                  color: active ? cs.primary : cs.onSurfaceVariant,
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }

  Widget _buildMyProfileBody(ThemeData theme, ColorScheme cs, AppStrings tr) {
    final acc = widget.controller.account;
    final notes = widget.controller.myNotesChat;
    final ownTitle = acc.displayName.isNotEmpty &&
            !(widget.controller.hideOwnPhone && acc.displayName == acc.phone)
        ? acc.displayName
        : tr.appName;
    return ListView(
      padding: const EdgeInsets.all(20),
      children: [
        Center(
          child: _buildLargeAvatar(
            imagePath: acc.avatarPath,
            fallbackName: ownTitle,
            cs: cs,
          ),
        ),
        const SizedBox(height: 16),
        Text(
          ownTitle,
          textAlign: TextAlign.center,
          style: theme.textTheme.titleLarge,
        ),
        const SizedBox(height: 4),
        Text(
          acc.connected ? tr.connectedToViber : tr.connectingToViber,
          textAlign: TextAlign.center,
          style: theme.textTheme.bodySmall?.copyWith(
            color: acc.connected ? cs.primary : cs.onSurfaceVariant,
          ),
        ),
        const SizedBox(height: 20),
        if (_isReadablePhone(acc.phone))
          _buildInfoTile(
            icon: Icons.phone_rounded,
            label: tr.phoneNumberLabel,
            value: widget.controller.hideOwnPhone
                ? tr.phoneHiddenLabel
                : _formatPhone(acc.phone),
            trailing: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                IconButton(
                  tooltip: widget.controller.hideOwnPhone
                      ? tr.showPhoneTooltip
                      : tr.hidePhoneTooltip,
                  onPressed: () => widget.controller
                      .setHideOwnPhone(!widget.controller.hideOwnPhone),
                  icon: Icon(
                    widget.controller.hideOwnPhone
                        ? Icons.visibility_rounded
                        : Icons.visibility_off_rounded,
                    size: 18,
                  ),
                ),
                if (!widget.controller.hideOwnPhone)
                  IconButton(
                    tooltip: tr.copyPhone,
                    onPressed: () =>
                        _copyText(context, _formatPhone(acc.phone), tr),
                    icon: const Icon(Icons.copy_rounded, size: 18),
                  ),
              ],
            ),
            theme: theme,
            cs: cs,
          ),
        const SizedBox(height: 12),
        if (notes != null)
          FilledButton.tonalIcon(
            onPressed: () {
              widget.controller.openChat(notes.id);
              widget.onClose();
            },
            icon: const Icon(Icons.bookmark_rounded, size: 18),
            label: Text(tr.openMyNotes),
          ),
        const SizedBox(height: 8),
        OutlinedButton.icon(
          onPressed: widget.onOpenSettings,
          icon: const Icon(Icons.settings_rounded, size: 18),
          label: Text(tr.navSettings),
        ),
      ],
    );
  }

  Widget _buildMemberProfileBody(
    ThemeData theme,
    ColorScheme cs,
    AppStrings tr,
  ) {
    final m = widget.member;
    if (m == null) return const SizedBox.shrink();
    final contact = widget.controller.lookupContact(m.contactId) ??
        widget.controller.lookupContact(m.phone);
    final displayPhone = _isReadablePhone(m.phone)
        ? m.phone
        : (contact != null && _isReadablePhone(contact.phoneNumber)
            ? contact.phoneNumber
            : '');
    final avatarPath =
        m.avatarPath.isNotEmpty ? m.avatarPath : (contact?.avatarPath ?? '');
    final directPeer = displayPhone.isNotEmpty ? displayPhone : m.contactId;

    return ListView(
      padding: const EdgeInsets.all(20),
      children: [
        Center(
          child: _buildLargeAvatar(
            imagePath: avatarPath,
            fallbackName: m.name,
            cs: cs,
          ),
        ),
        const SizedBox(height: 16),
        Text(
          m.name,
          textAlign: TextAlign.center,
          style: theme.textTheme.titleLarge,
        ),
        if (m.isAdmin) ...[
          const SizedBox(height: 6),
          Center(
            child: Container(
              padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 3),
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
            ),
          ),
        ],
        const SizedBox(height: 20),
        if (directPeer.isNotEmpty) ...[
          FilledButton.icon(
            onPressed: () {
              widget.controller.openChat('peer:$directPeer');
              widget.onClose();
            },
            icon: const Icon(Icons.chat_rounded, size: 18),
            label: Text(tr.writeMessage),
          ),
          const SizedBox(height: 8),
          Row(
            children: [
              Expanded(
                child: OutlinedButton.icon(
                  onPressed: () async {
                    final next = await showTextInputDialog(
                      context,
                      title: tr.renameContactTitle,
                      hint: tr.contactNameHint,
                      initialValue: m.name,
                    );
                    if (next != null && next.isNotEmpty) {
                      widget.controller.renameContact(directPeer, next);
                    }
                  },
                  icon: const Icon(Icons.edit_rounded, size: 16),
                  label: Text(tr.actionEdit),
                ),
              ),
              const SizedBox(width: 8),
              Expanded(
                child: OutlinedButton.icon(
                  onPressed: () {
                    final blocked = contact?.isBlocked == true;
                    widget.controller.setContactBlocked(directPeer, !blocked);
                  },
                  icon: Icon(
                    contact?.isBlocked == true
                        ? Icons.lock_open_rounded
                        : Icons.block_rounded,
                    size: 16,
                    color: contact?.isBlocked == true ? cs.primary : cs.error,
                  ),
                  label: Text(
                    contact?.isBlocked == true
                        ? tr.unblockContactAction
                        : tr.blockContactAction,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                  ),
                ),
              ),
            ],
          ),
        ],
        if (displayPhone.isNotEmpty && !widget.controller.hideOthersPhones) ...[
          const SizedBox(height: 16),
          _buildInfoTile(
            icon: Icons.phone_rounded,
            label: tr.phoneNumberLabel,
            value: _formatPhone(displayPhone),
            trailing: IconButton(
              tooltip: tr.copyPhone,
              onPressed: () =>
                  _copyText(context, _formatPhone(displayPhone), tr),
              icon: const Icon(Icons.copy_rounded, size: 18),
            ),
            theme: theme,
            cs: cs,
          ),
        ],
      ],
    );
  }

  Widget _buildChatInfoBody(ThemeData theme, ColorScheme cs, AppStrings tr) {
    final chat = widget.chat;
    if (chat == null) return const SizedBox.shrink();

    final members = widget.controller.members;
    final contact =
        !chat.isGroup ? widget.controller.lookupContact(chat.peerNumber) : null;
    final resolvedPhone = _isReadablePhone(chat.peerNumber)
        ? chat.peerNumber
        : (contact != null && _isReadablePhone(contact.phoneNumber)
            ? contact.phoneNumber
            : '');
    final showPhone = !chat.isMyNotes &&
        resolvedPhone.isNotEmpty &&
        !widget.controller.hideOthersPhones;
    final onlineStatus = !chat.isGroup && !chat.isBusiness && !chat.isMyNotes
        ? widget.controller.onlineStatusFor(
            resolvedPhone.isNotEmpty ? resolvedPhone : chat.peerNumber,
          )
        : null;
    final onlineStr = onlineStatus != null
        ? _formatOnlineSubtitle(onlineStatus, tr)
        : '';
    final subtitle = chat.isMyNotes
        ? tr.myNotesSubtitle
        : chat.isBusiness
            ? tr.businessChatSubtitle
            : chat.isGroup
                ? tr.participantsCount(
                    members.isNotEmpty ? members.length : chat.memberCount,
                  )
                : (onlineStr.isNotEmpty
                    ? onlineStr
                    : (showPhone
                        ? _formatPhone(resolvedPhone)
                        : tr.directChatSubtitle));

    final sharedKind = switch (_sharedTab) {
      1 => 'files',
      2 => 'links',
      _ => 'media',
    };
    final sharedItems =
        widget.controller.loadChatMedia(chat.id, kind: sharedKind);

    return ListView(
      padding: const EdgeInsets.fromLTRB(16, 20, 16, 24),
      children: [
        Center(
          child: _buildLargeAvatar(
            imagePath: chat.avatarPath,
            fallbackName: chat.isMyNotes ? tr.myNotesTitle : chat.name,
            cs: cs,
            isMyNotes: chat.isMyNotes,
            isBusiness: chat.isBusiness,
          ),
        ),
        const SizedBox(height: 14),
        Row(
          mainAxisAlignment: MainAxisAlignment.center,
          children: [
            if (chat.isBusiness) ...[
              Icon(Icons.verified_rounded, size: 18, color: cs.primary),
              const SizedBox(width: 6),
            ],
            Flexible(
              child: Text(
                chat.isMyNotes ? tr.myNotesTitle : chat.name,
                textAlign: TextAlign.center,
                maxLines: 2,
                overflow: TextOverflow.ellipsis,
                style: theme.textTheme.titleLarge,
              ),
            ),
            if (!chat.isMyNotes)
              IconButton(
                tooltip: chat.isGroup
                    ? tr.renameGroupTitle
                    : tr.renameContactTitle,
                visualDensity: VisualDensity.compact,
                onPressed: () async {
                  final next = await showTextInputDialog(
                    context,
                    title: chat.isGroup
                        ? tr.renameGroupTitle
                        : tr.renameContactTitle,
                    hint: chat.isGroup ? tr.groupNameHint : tr.contactNameHint,
                    initialValue: chat.name,
                  );
                  if (next == null || next.isEmpty) return;
                  if (chat.isGroup && chat.groupId > 0) {
                    widget.controller.groupRename(chat.groupId, next);
                  } else if (chat.peerNumber.isNotEmpty) {
                    widget.controller.renameContact(chat.peerNumber, next);
                  }
                },
                icon: const Icon(Icons.edit_rounded, size: 17),
              ),
          ],
        ),
        const SizedBox(height: 4),
        Text(
          subtitle,
          textAlign: TextAlign.center,
          style: theme.textTheme.bodySmall?.copyWith(
            color: onlineStatus?.isOnline == true
                ? const Color(0xFF4CAF50)
                : cs.onSurfaceVariant,
          ),
        ),
        const SizedBox(height: 16),
        // 1:1 Viber quick action row
        Row(
          children: [
            _buildActionButton(
              icon: chat.isMuted
                  ? Icons.notifications_off_rounded
                  : Icons.notifications_rounded,
              label: chat.isMuted
                  ? tr.unmuteNotifications
                  : tr.muteNotifications,
              active: chat.isMuted,
              onTap: () => widget.controller.toggleChatMuted(chat),
              theme: theme,
              cs: cs,
            ),
            _buildActionButton(
              icon: chat.isPinned
                  ? Icons.push_pin_rounded
                  : Icons.push_pin_outlined,
              label: chat.isPinned ? tr.unpinChat : tr.pinChat,
              active: chat.isPinned,
              onTap: () => widget.controller.toggleChatPinned(chat),
              theme: theme,
              cs: cs,
            ),
            _buildActionButton(
              icon: Icons.search_rounded,
              label: tr.searchInChat,
              onTap: widget.onTriggerSearch,
              theme: theme,
              cs: cs,
            ),
          ],
        ),
        if (showPhone) ...[
          const SizedBox(height: 12),
          _buildInfoTile(
            icon: Icons.phone_rounded,
            label: tr.phoneNumberLabel,
            value: _formatPhone(resolvedPhone),
            trailing: IconButton(
              tooltip: tr.copyPhone,
              onPressed: () =>
                  _copyText(context, _formatPhone(resolvedPhone), tr),
              icon: const Icon(Icons.copy_rounded, size: 18),
            ),
            theme: theme,
            cs: cs,
          ),
        ],
        const SizedBox(height: 16),
        Divider(height: 1, color: cs.outlineVariant.withValues(alpha: 0.35)),
        const SizedBox(height: 12),
        // Shared Media / Files / Links switcher
        _buildSharedTabBar(theme, cs, tr),
        const SizedBox(height: 12),
        _buildSharedContent(sharedItems, theme, cs, tr),
        // Participants section for groups & communities
        if (chat.isGroup && !chat.isMyNotes) ...[
          const SizedBox(height: 20),
          Divider(height: 1, color: cs.outlineVariant.withValues(alpha: 0.35)),
          const SizedBox(height: 12),
          Row(
            children: [
              Text(tr.participants, style: theme.textTheme.titleSmall),
              const SizedBox(width: 8),
              Container(
                padding:
                    const EdgeInsets.symmetric(horizontal: 7, vertical: 2),
                decoration: BoxDecoration(
                  color: cs.surfaceContainerHighest,
                  borderRadius: BorderRadius.circular(10),
                ),
                child: Text(
                  '${members.length}',
                  style: theme.textTheme.labelSmall?.copyWith(
                    fontFeatures: const [FontFeature.tabularFigures()],
                  ),
                ),
              ),
              const Spacer(),
              if (chat.groupId > 0)
                IconButton(
                  tooltip: tr.addMembersTitle,
                  visualDensity: VisualDensity.compact,
                  onPressed: () => _showAddMembersToGroup(context, chat),
                  icon: const Icon(Icons.person_add_rounded, size: 18),
                ),
            ],
          ),
          const SizedBox(height: 8),
          if (members.isEmpty)
            Padding(
              padding: const EdgeInsets.symmetric(vertical: 12),
              child: Text(
                tr.noParticipants,
                style: theme.textTheme.bodySmall?.copyWith(
                  color: cs.onSurfaceVariant,
                ),
              ),
            )
          else
            for (final m in members) _buildMemberRow(m, theme, cs, tr, chat: chat),
        ],
        const SizedBox(height: 20),
        Divider(height: 1, color: cs.outlineVariant.withValues(alpha: 0.35)),
        const SizedBox(height: 12),
        if (!chat.isGroup && !chat.isMyNotes && chat.peerNumber.isNotEmpty) ...[
          OutlinedButton.icon(
            onPressed: () {
              final blocked = contact?.isBlocked == true;
              widget.controller.setContactBlocked(chat.peerNumber, !blocked);
            },
            icon: Icon(
              contact?.isBlocked == true
                  ? Icons.lock_open_rounded
                  : Icons.block_rounded,
              size: 18,
              color: contact?.isBlocked == true ? cs.primary : cs.error,
            ),
            label: Text(
              contact?.isBlocked == true
                  ? tr.unblockContactAction
                  : tr.blockContactAction,
            ),
          ),
          const SizedBox(height: 8),
        ],
        OutlinedButton.icon(
          onPressed: () {
            widget.controller.setChatArchived(chat, !chat.isArchived);
          },
          icon: Icon(
            chat.isArchived
                ? Icons.unarchive_rounded
                : Icons.archive_outlined,
            size: 18,
          ),
          label: Text(chat.isArchived ? tr.actionUnarchive : tr.actionArchive),
        ),
        const SizedBox(height: 8),
        OutlinedButton.icon(
          onPressed: () async {
            final ok = await _confirmDialog(
              context,
              tr.actionClearHistory,
              chat.name,
              tr.actionClearHistory,
            );
            if (ok) widget.controller.clearChatHistory(chat);
          },
          icon: const Icon(Icons.cleaning_services_rounded, size: 18),
          label: Text(tr.actionClearHistory),
        ),
        const SizedBox(height: 8),
        if (chat.isGroup && !chat.isMyNotes && chat.groupId > 0)
          OutlinedButton.icon(
            style: OutlinedButton.styleFrom(foregroundColor: cs.error),
            onPressed: () async {
              final ok = await _confirmDialog(
                context,
                tr.leaveGroupAction,
                tr.leaveGroupConfirm,
                tr.leaveGroupAction,
              );
              if (ok) {
                widget.controller.groupLeave(chat.groupId);
                widget.onClose();
              }
            },
            icon: const Icon(Icons.exit_to_app_rounded, size: 18),
            label: Text(tr.leaveGroupAction),
          )
        else if (!chat.isMyNotes)
          OutlinedButton.icon(
            style: OutlinedButton.styleFrom(foregroundColor: cs.error),
            onPressed: () async {
              final ok = await _confirmDialog(
                context,
                tr.actionDeleteChat,
                chat.name,
                tr.actionDeleteChat,
              );
              if (ok) {
                widget.controller.deleteChat(chat);
                widget.onClose();
              }
            },
            icon: const Icon(Icons.delete_outline_rounded, size: 18),
            label: Text(tr.actionDeleteChat),
          ),
      ],
    );
  }

  Widget _buildInfoTile({
    required IconData icon,
    required String label,
    required String value,
    required ThemeData theme,
    required ColorScheme cs,
    Widget? trailing,
  }) {
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
      decoration: BoxDecoration(
        color: cs.surfaceContainerHigh,
        borderRadius: BorderRadius.circular(12),
      ),
      child: Row(
        children: [
          Icon(icon, size: 18, color: cs.onSurfaceVariant),
          const SizedBox(width: 12),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  label,
                  style: theme.textTheme.labelSmall?.copyWith(
                    color: cs.onSurfaceVariant,
                  ),
                ),
                Text(
                  value,
                  style: theme.textTheme.bodyMedium?.copyWith(
                    fontFeatures: const [FontFeature.tabularFigures()],
                  ),
                ),
              ],
            ),
          ),
          ?trailing,
        ],
      ),
    );
  }

  Widget _buildSharedTabBar(ThemeData theme, ColorScheme cs, AppStrings tr) {
    final labels = [tr.sharedMediaTab, tr.sharedFilesTab, tr.sharedLinksTab];
    return Container(
      height: 36,
      padding: const EdgeInsets.all(3),
      decoration: BoxDecoration(
        color: cs.surfaceContainerHigh,
        borderRadius: BorderRadius.circular(10),
      ),
      child: Row(
        children: [
          for (var i = 0; i < labels.length; i++)
            Expanded(
              child: InkWell(
                borderRadius: BorderRadius.circular(8),
                onTap: () => setState(() => _sharedTab = i),
                child: Container(
                  alignment: Alignment.center,
                  decoration: BoxDecoration(
                    color: _sharedTab == i
                        ? cs.secondaryContainer
                        : Colors.transparent,
                    borderRadius: BorderRadius.circular(8),
                  ),
                  child: Text(
                    labels[i],
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: theme.textTheme.labelMedium?.copyWith(
                      color: _sharedTab == i
                          ? cs.onSecondaryContainer
                          : cs.onSurfaceVariant,
                      fontWeight:
                          _sharedTab == i ? FontWeight.w600 : FontWeight.w500,
                    ),
                  ),
                ),
              ),
            ),
        ],
      ),
    );
  }

  Widget _buildSharedContent(
    List<ViberMessage> items,
    ThemeData theme,
    ColorScheme cs,
    AppStrings tr,
  ) {
    if (items.isEmpty) {
      final emptyMsg = switch (_sharedTab) {
        1 => tr.noSharedFiles,
        2 => tr.noSharedLinks,
        _ => tr.noSharedMedia,
      };
      return Padding(
        padding: const EdgeInsets.symmetric(vertical: 16),
        child: Center(
          child: Text(
            emptyMsg,
            style: theme.textTheme.bodySmall?.copyWith(
              color: cs.onSurfaceVariant,
            ),
          ),
        ),
      );
    }

    // 0: 3-column media grid (photos/videos/GIFs)
    if (_sharedTab == 0) {
      // Automatically queue download for the newest downloadable items (up to 12)
      var queued = 0;
      for (final m in items.take(24)) {
        if (queued >= 12) break;
        final hasImg =
            (m.mediaPath.isNotEmpty && File(m.mediaPath).existsSync()) ||
                (m.thumbPath.isNotEmpty && File(m.thumbPath).existsSync());
        if (!hasImg &&
            m.downloadId.isNotEmpty &&
            !widget.controller.isMediaDownloading(m.downloadId) &&
            !widget.controller.isMediaFailed(m.downloadId)) {
          queued++;
          WidgetsBinding.instance.addPostFrameCallback((_) {
            if (mounted) widget.controller.ensureMediaDownloaded(m);
          });
        }
      }

      // Show available (downloaded/thumbnail) items first so the grid is never filled with dead boxes
      final ordered = [...items]..sort((a, b) {
          final aHas =
              (a.mediaPath.isNotEmpty && File(a.mediaPath).existsSync()) ||
                  (a.thumbPath.isNotEmpty && File(a.thumbPath).existsSync());
          final bHas =
              (b.mediaPath.isNotEmpty && File(b.mediaPath).existsSync()) ||
                  (b.thumbPath.isNotEmpty && File(b.thumbPath).existsSync());
          if (aHas != bHas) return aHas ? -1 : 1;
          return b.rawTimestamp.compareTo(a.rawTimestamp);
        });

      return GridView.builder(
        shrinkWrap: true,
        physics: const NeverScrollableScrollPhysics(),
        gridDelegate: const SliverGridDelegateWithFixedCrossAxisCount(
          crossAxisCount: 3,
          crossAxisSpacing: 4,
          mainAxisSpacing: 4,
        ),
        itemCount: ordered.length > 24 ? 24 : ordered.length,
        itemBuilder: (_, i) {
          final m = ordered[i];
          final hasLocal =
              m.mediaPath.isNotEmpty && File(m.mediaPath).existsSync();
          final hasThumb =
              m.thumbPath.isNotEmpty && File(m.thumbPath).existsSync();
          final img = hasLocal ? m.mediaPath : (hasThumb ? m.thumbPath : '');
          final isVideo = m.mediaType == 3 || m.mediaType == 14;
          final isDownloading =
              widget.controller.isMediaDownloading(m.downloadId);
          final isFailed = widget.controller.isMediaFailed(m.downloadId);
          final shortDate = _shortMediaDate(m.rawTimestamp);
          return MouseRegion(
            cursor: SystemMouseCursors.click,
            child: GestureDetector(
              onTap: () {
                if (isVideo) {
                  if (hasLocal) {
                    widget.controller.openLocalFile(m.mediaPath);
                  } else if (m.downloadId.isNotEmpty) {
                    widget.controller.requestMediaDownload(m);
                  }
                } else if (img.isNotEmpty) {
                  widget.onOpenImage(img);
                } else if (m.downloadId.isNotEmpty) {
                  widget.controller.requestMediaDownload(m);
                }
              },
              child: ClipRRect(
                borderRadius: BorderRadius.circular(8),
                child: Stack(
                  fit: StackFit.expand,
                  children: [
                    if (img.isNotEmpty)
                      Image.file(File(img), fit: BoxFit.cover)
                    else
                      Container(
                        color: cs.surfaceContainerHigh,
                        child: Column(
                          mainAxisAlignment: MainAxisAlignment.center,
                          children: [
                            if (isDownloading)
                              const SizedBox(
                                width: 18,
                                height: 18,
                                child: CircularProgressIndicator(strokeWidth: 2),
                              )
                            else
                              Icon(
                                isFailed
                                    ? (isVideo
                                        ? Icons.videocam_off_rounded
                                        : Icons.image_not_supported_rounded)
                                    : (isVideo
                                        ? Icons.videocam_rounded
                                        : Icons.photo_rounded),
                                color: isFailed
                                    ? cs.onSurfaceVariant.withValues(alpha: 0.55)
                                    : cs.onSurfaceVariant,
                                size: 22,
                              ),
                            if (shortDate.isNotEmpty) ...[
                              const SizedBox(height: 4),
                              Text(
                                shortDate,
                                style: theme.textTheme.labelSmall?.copyWith(
                                  color: cs.onSurfaceVariant
                                      .withValues(alpha: 0.7),
                                  fontFeatures: const [
                                    FontFeature.tabularFigures(),
                                  ],
                                ),
                              ),
                            ],
                          ],
                        ),
                      ),
                    if (isVideo && img.isNotEmpty)
                      Container(
                        color: Colors.black26,
                        alignment: Alignment.center,
                        child: const Icon(
                          Icons.play_circle_fill_rounded,
                          color: Colors.white,
                          size: 26,
                        ),
                      ),
                  ],
                ),
              ),
            ),
          );
        },
      );
    }

    // 1: Shared Files list
    if (_sharedTab == 1) {
      return Column(
        children: [
          for (final m in items.take(20))
            Builder(
              builder: (_) {
                final fname = ViberMessageContent.extractFileName(m);
                final isFailed =
                    widget.controller.isMediaFailed(m.downloadId);
                return ListTile(
                  dense: true,
                  contentPadding: const EdgeInsets.symmetric(horizontal: 6),
                  shape: RoundedRectangleBorder(
                    borderRadius: BorderRadius.circular(10),
                  ),
                  leading: Icon(
                    Icons.insert_drive_file_rounded,
                    size: 20,
                    color: isFailed ? cs.onSurfaceVariant : cs.primary,
                  ),
                  title: Text(
                    fname.isNotEmpty ? fname : tr.fileLabel,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: theme.textTheme.bodySmall,
                  ),
                  trailing: Icon(
                    m.mediaPath.isNotEmpty
                        ? Icons.open_in_new_rounded
                        : (isFailed
                            ? Icons.refresh_rounded
                            : Icons.download_rounded),
                    size: 16,
                    color: cs.onSurfaceVariant,
                  ),
                  onTap: () {
                    if (m.mediaPath.isNotEmpty &&
                        File(m.mediaPath).existsSync()) {
                      widget.controller.openLocalFile(m.mediaPath);
                    } else if (m.downloadId.isNotEmpty) {
                      widget.controller.requestMediaDownload(m);
                    }
                  },
                );
              },
            ),
        ],
      );
    }

    // 2: Shared Links list
    final validLinks = items
        .map((m) => (m, ViberMessageContent.extractRichUrl(m) ?? ''))
        .where((pair) =>
            pair.$2.isNotEmpty ||
            !ViberMessageContent.isSyntheticPlaceholder(pair.$1))
        .take(20)
        .toList();
    if (validLinks.isEmpty) {
      return Padding(
        padding: const EdgeInsets.symmetric(vertical: 16),
        child: Center(
          child: Text(
            tr.noSharedLinks,
            style: theme.textTheme.bodySmall?.copyWith(
              color: cs.onSurfaceVariant,
            ),
          ),
        ),
      );
    }
    return Column(
      children: [
        for (final entry in validLinks)
          Builder(
            builder: (_) {
              final m = entry.$1;
              final url = entry.$2;
              final display = url.isNotEmpty
                  ? (Uri.tryParse(url)?.host ?? url)
                  : m.text;
              return ListTile(
                dense: true,
                contentPadding: const EdgeInsets.symmetric(horizontal: 6),
                shape: RoundedRectangleBorder(
                  borderRadius: BorderRadius.circular(10),
                ),
                leading: Icon(Icons.link_rounded, size: 18, color: cs.primary),
                title: Text(
                  display,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: theme.textTheme.bodySmall?.copyWith(color: cs.primary),
                ),
                subtitle: m.text != display &&
                        !ViberMessageContent.isSyntheticPlaceholder(m)
                    ? Text(
                        m.text,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: theme.textTheme.labelSmall?.copyWith(
                          color: cs.onSurfaceVariant,
                        ),
                      )
                    : null,
                onTap: url.isNotEmpty
                    ? () => widget.controller.openExternalUrl(url)
                    : null,
              );
            },
          ),
      ],
    );
  }

  static String _shortMediaDate(int rawTs) {
    if (rawTs <= 0) return '';
    final ms = rawTs > 100000000000 ? rawTs : rawTs * 1000;
    final dt = DateTime.fromMillisecondsSinceEpoch(ms).toLocal();
    return '${dt.day.toString().padLeft(2, '0')}.${dt.month.toString().padLeft(2, '0')}';
  }

  Widget _buildMemberRow(
    ViberMember m,
    ThemeData theme,
    ColorScheme cs,
    AppStrings tr, {
    ViberChat? chat,
  }) {
    final hasImg = m.avatarPath.isNotEmpty && File(m.avatarPath).existsSync();
    return InkWell(
      borderRadius: BorderRadius.circular(10),
      onTap: () => widget.onSelectMember?.call(m),
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 6),
        child: Row(
          children: [
            hasImg
                ? CircleAvatar(
                    radius: 18,
                    backgroundImage: FileImage(File(m.avatarPath)),
                  )
                : CircleAvatar(
                    radius: 18,
                    backgroundColor: cs.primaryContainer,
                    foregroundColor: cs.onPrimaryContainer,
                    child: Text(
                      m.name.isNotEmpty
                          ? m.name.characters.first.toUpperCase()
                          : '?',
                      style: theme.textTheme.labelMedium,
                    ),
                  ),
            const SizedBox(width: 10),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    m.name,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: theme.textTheme.bodySmall?.copyWith(
                      fontWeight: FontWeight.w500,
                    ),
                  ),
                  if (!widget.controller.hideOthersPhones &&
                      _isReadablePhone(m.phone) &&
                      m.phone != m.name)
                    Text(
                      _formatPhone(m.phone),
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: theme.textTheme.labelSmall?.copyWith(
                        color: cs.onSurfaceVariant,
                        fontFeatures: const [FontFeature.tabularFigures()],
                      ),
                    ),
                ],
              ),
            ),
            if (m.isAdmin)
              Container(
                padding: const EdgeInsets.symmetric(horizontal: 7, vertical: 2),
                decoration: BoxDecoration(
                  color: cs.primaryContainer,
                  borderRadius: BorderRadius.circular(8),
                ),
                child: Text(
                  tr.adminBadge,
                  style: theme.textTheme.labelSmall?.copyWith(
                    color: cs.onPrimaryContainer,
                  ),
                ),
              ),
            if (chat != null &&
                chat.isGroup &&
                chat.groupId > 0 &&
                !m.isAdmin &&
                (m.phone.isNotEmpty || m.contactId.isNotEmpty))
              IconButton(
                tooltip: tr.removeMemberTooltip,
                visualDensity: VisualDensity.compact,
                onPressed: () {
                  final key = m.phone.isNotEmpty ? m.phone : m.contactId;
                  widget.controller.groupRemoveMembers(chat.groupId, [key]);
                },
                icon: Icon(
                  Icons.person_remove_rounded,
                  size: 16,
                  color: cs.onSurfaceVariant,
                ),
              ),
          ],
        ),
      ),
    );
  }
}
