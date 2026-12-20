import 'dart:io';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../core/app_strings.dart';
import '../../core/file_cache.dart';
import '../../core/viber_models.dart';
import '../../core/vitter_controller.dart';
import '../theme.dart';
import 'compose_dialogs.dart';
import 'viber_doodle_background.dart';
import 'viber_message_content.dart';

enum ProfilePanelMode { chatInfo, memberProfile, myProfile }

/// 1:1 Rakuten Viber Desktop right-side Info & Profile panel (312px pane).
/// Features a full-bleed 210px Hero Header and crisp hairline-separated rows:
/// Media preview strip + Show all, GIFs/Links/Files counters, Participants,
/// Encrypted lock row, Hide completed notes / Mute toggles, Set background,
/// Clear chat, and Delete / Leave group.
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
  String? _expandedSection; // 'media' | 'gifs' | 'links' | 'files' | null
  String? _cachedChatId;
  int _cachedMsgLen = -1;
  List<ViberMessage> _cachedMedia = const [];
  List<ViberMessage> _cachedGifs = const [];
  List<ViberMessage> _cachedFiles = const [];
  List<ViberMessage> _cachedLinks = const [];

  void _ensureSharedMediaLoaded(String chatId) {
    final msgLen = widget.controller.messages.length;
    if (_cachedChatId == chatId && _cachedMsgLen == msgLen) return;
    _cachedChatId = chatId;
    _cachedMsgLen = msgLen;
    _cachedMedia = widget.controller.loadChatMedia(chatId, kind: 'media');
    _cachedGifs = _cachedMedia.where((m) => m.mediaType == 6).toList();
    _cachedFiles = widget.controller.loadChatMedia(chatId, kind: 'files');
    _cachedLinks = widget.controller
        .loadChatMedia(chatId, kind: 'links')
        .where((m) =>
            (ViberMessageContent.extractRichUrl(m) ?? '').isNotEmpty ||
            !ViberMessageContent.isSyntheticPlaceholder(m))
        .toList();
  }

  @override
  void didUpdateWidget(covariant ViberProfilePanel oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.chat?.id != widget.chat?.id ||
        oldWidget.mode != widget.mode) {
      _expandedSection = null;
      _cachedChatId = null;
      _cachedMsgLen = -1;
    }
  }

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

  void _showEncryptedDialog(BuildContext context, AppStrings tr) {
    showDialog<void>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Row(
          children: [
            const Icon(Icons.lock_outline_rounded, size: 20),
            const SizedBox(width: 8),
            Text(tr.encryptedLabel),
          ],
        ),
        content: Text(tr.encryptedInfoDesc),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(),
            child: const Text('OK'),
          ),
        ],
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final cs = theme.colorScheme;
    final viber = ViberColors.of(context);
    final tr = AppStrings.of(context);

    return Container(
      width: 312,
      decoration: BoxDecoration(
        color: viber.rightPanelBg,
        border: Border(left: BorderSide(color: viber.hairline, width: 1)),
      ),
      child: switch (widget.mode) {
        ProfilePanelMode.myProfile => _buildMyProfileBody(theme, cs, viber, tr),
        ProfilePanelMode.memberProfile =>
          _buildMemberProfileBody(theme, cs, viber, tr),
        ProfilePanelMode.chatInfo => _buildChatInfoBody(theme, cs, viber, tr),
      },
    );
  }

  /// Full-bleed 210px Rakuten Viber Hero Header with top controls, bottom gradient scrim,
  /// bottom-left title/subtitle, and bottom-right quick action icons.
  Widget _buildHeroHeader({
    required String title,
    String subtitle = '',
    Color? subtitleColor,
    required String imagePath,
    required ViberColors viber,
    bool isMyNotes = false,
    bool isBusiness = false,
    bool showPlusBadge = false,
    bool showBack = false,
    List<Widget> trailingActions = const [],
  }) {
    final hasFile = FileMediaCache.exists(imagePath);
    final initial =
        title.isNotEmpty ? title.characters.first.toUpperCase() : '?';

    Widget bg;
    if (isMyNotes) {
      bg = Container(
        decoration: const BoxDecoration(
          gradient: LinearGradient(
            begin: Alignment.topLeft,
            end: Alignment.bottomRight,
            colors: [Color(0xFF8370FF), Color(0xFF5643D6)],
          ),
        ),
        child: const Center(
          child: Icon(
            Icons.checklist_rounded,
            size: 62,
            color: Colors.white,
          ),
        ),
      );
    } else if (hasFile) {
      bg = MouseRegion(
        cursor: SystemMouseCursors.click,
        child: GestureDetector(
          onTap: () => widget.onOpenImage(imagePath),
          child: Image.file(
            File(imagePath),
            cacheWidth: 640,
            gaplessPlayback: true,
            fit: BoxFit.cover,
            width: double.infinity,
            height: double.infinity,
          ),
        ),
      );
    } else {
      bg = Container(
        decoration: BoxDecoration(
          gradient: LinearGradient(
            begin: Alignment.topLeft,
            end: Alignment.bottomRight,
            colors: isBusiness
                ? const [Color(0xFF283A5E), Color(0xFF141B2B)]
                : const [Color(0xFF3E3572), Color(0xFF191726)],
          ),
        ),
        child: Center(
          child: isBusiness
              ? const Icon(
                  Icons.storefront_rounded,
                  size: 56,
                  color: Colors.white70,
                )
              : Text(
                  initial,
                  style: const TextStyle(
                    fontSize: 56,
                    fontWeight: FontWeight.w600,
                    color: Colors.white70,
                  ),
                ),
        ),
      );
    }

    return SizedBox(
      height: 210,
      width: double.infinity,
      child: Stack(
        fit: StackFit.expand,
        children: [
          bg,
          // Subtle top scrim for close/back buttons
          Positioned(
            top: 0,
            left: 0,
            right: 0,
            height: 54,
            child: IgnorePointer(
              child: DecoratedBox(
                decoration: BoxDecoration(
                  gradient: LinearGradient(
                    begin: Alignment.topCenter,
                    end: Alignment.bottomCenter,
                    colors: [
                      Colors.black.withValues(alpha: 0.45),
                      Colors.transparent,
                    ],
                  ),
                ),
              ),
            ),
          ),
          // Bottom gradient scrim for readable white title & actions
          Positioned(
            bottom: 0,
            left: 0,
            right: 0,
            height: 88,
            child: IgnorePointer(
              child: DecoratedBox(
                decoration: BoxDecoration(
                  gradient: LinearGradient(
                    begin: Alignment.topCenter,
                    end: Alignment.bottomCenter,
                    colors: [
                      Colors.transparent,
                      Colors.black.withValues(alpha: 0.78),
                    ],
                  ),
                ),
              ),
            ),
          ),
          // Top-left back button (member drill-down)
          if (showBack && widget.onBackToGroup != null)
            Positioned(
              top: 6,
              left: 6,
              child: IconButton(
                onPressed: widget.onBackToGroup,
                icon: const Icon(
                  Icons.arrow_back_rounded,
                  size: 20,
                  color: Colors.white,
                ),
              ),
            ),
          // Top-right close button
          Positioned(
            top: 6,
            right: 6,
            child: IconButton(
              onPressed: widget.onClose,
              icon: const Icon(
                Icons.close_rounded,
                size: 20,
                color: Colors.white,
              ),
            ),
          ),
          // Bottom-left title/subtitle + bottom-right action icons
          Positioned(
            left: 16,
            right: 10,
            bottom: 12,
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.end,
              children: [
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Row(
                        children: [
                          if (isBusiness) ...[
                            Icon(
                              Icons.verified_rounded,
                              size: 16,
                              color: viber.verifiedBlue,
                            ),
                            const SizedBox(width: 5),
                          ],
                          Flexible(
                            child: Text(
                              title,
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: const TextStyle(
                                color: Colors.white,
                                fontSize: 16,
                                fontWeight: FontWeight.w600,
                                shadows: [
                                  Shadow(
                                    color: Colors.black54,
                                    blurRadius: 4,
                                  ),
                                ],
                              ),
                            ),
                          ),
                          if (showPlusBadge) ...[
                            const SizedBox(width: 6),
                            Container(
                              padding: const EdgeInsets.symmetric(
                                horizontal: 5.5,
                                vertical: 1.5,
                              ),
                              decoration: BoxDecoration(
                                gradient: const LinearGradient(
                                  colors: [
                                    Color(0xFF9C7CF8),
                                    Color(0xFF6B59E8),
                                  ],
                                ),
                                borderRadius: BorderRadius.circular(5),
                              ),
                              child: const Text(
                                'PLUS',
                                style: TextStyle(
                                  color: Colors.white,
                                  fontSize: 9.5,
                                  fontWeight: FontWeight.w800,
                                  letterSpacing: 0.5,
                                ),
                              ),
                            ),
                          ],
                        ],
                      ),
                      if (subtitle.isNotEmpty) ...[
                        const SizedBox(height: 2),
                        Text(
                          subtitle,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: TextStyle(
                            color: subtitleColor ??
                                Colors.white.withValues(alpha: 0.78),
                            fontSize: 12,
                          ),
                        ),
                      ],
                    ],
                  ),
                ),
                if (trailingActions.isNotEmpty)
                  Row(
                    mainAxisSize: MainAxisSize.min,
                    children: trailingActions,
                  ),
              ],
            ),
          ),
        ],
      ),
    );
  }

  Widget _heroIconBtn({
    required IconData icon,
    required String tooltip,
    required VoidCallback onPressed,
    Color color = Colors.white,
  }) {
    return IconButton(
      tooltip: tooltip,
      visualDensity: VisualDensity.compact,
      padding: const EdgeInsets.all(6),
      constraints: const BoxConstraints(minWidth: 32, minHeight: 32),
      onPressed: onPressed,
      icon: Icon(icon, size: 19, color: color),
    );
  }

  Widget _hairline(ViberColors viber) =>
      Divider(height: 1, thickness: 1, color: viber.hairline);

  Widget _sectionGap(ViberColors viber) => Container(
        height: 6,
        color: viber.hairline.withValues(alpha: 0.45),
      );

  Widget _flatRow({
    required String label,
    required ViberColors viber,
    Widget? leading,
    Widget? trailing,
    Color? labelColor,
    VoidCallback? onTap,
    double height = 46,
  }) {
    final row = Container(
      height: height,
      padding: const EdgeInsets.symmetric(horizontal: 16),
      child: Row(
        children: [
          if (leading != null) ...[
            leading,
            const SizedBox(width: 10),
          ],
          Expanded(
            child: Text(
              label,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: TextStyle(
                color: labelColor ?? viber.incomingText,
                fontSize: 13.5,
                fontWeight: FontWeight.w400,
              ),
            ),
          ),
          ?trailing,
        ],
      ),
    );
    if (onTap == null) return row;
    return InkWell(
      onTap: onTap,
      hoverColor: viber.hoverChatBg,
      child: row,
    );
  }

  Widget _countText(int count, ViberColors viber) => Text(
        '$count',
        style: TextStyle(
          color: viber.incomingText.withValues(alpha: 0.85),
          fontSize: 13.5,
          fontFeatures: const [FontFeature.tabularFigures()],
        ),
      );

  Widget _buildMyProfileBody(
    ThemeData theme,
    ColorScheme cs,
    ViberColors viber,
    AppStrings tr,
  ) {
    final acc = widget.controller.account;
    final notes = widget.controller.myNotesChat;
    final ownTitle = acc.displayName.isNotEmpty &&
            !(widget.controller.hideOwnPhone && acc.displayName == acc.phone)
        ? acc.displayName
        : tr.appName;

    return ListView(
      padding: EdgeInsets.zero,
      children: [
        _buildHeroHeader(
          title: ownTitle,
          subtitle: acc.connected ? tr.connectedToViber : tr.connectingToViber,
          subtitleColor:
              acc.connected ? viber.onlineGreen : Colors.white70,
          imagePath: acc.avatarPath,
          viber: viber,
          showPlusBadge: widget.controller.showPlusBadge,
          trailingActions: [
            _heroIconBtn(
              icon: Icons.settings_outlined,
              tooltip: tr.navSettings,
              onPressed: widget.onOpenSettings,
            ),
          ],
        ),
        _hairline(viber),
        if (_isReadablePhone(acc.phone)) ...[
          _flatRow(
            label: widget.controller.hideOwnPhone
                ? tr.phoneHiddenLabel
                : _formatPhone(acc.phone),
            viber: viber,
            leading: Icon(
              Icons.phone_outlined,
              size: 18,
              color: viber.incomingMuted,
            ),
            trailing: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                IconButton(
                  tooltip: widget.controller.hideOwnPhone
                      ? tr.showPhoneTooltip
                      : tr.hidePhoneTooltip,
                  visualDensity: VisualDensity.compact,
                  onPressed: () => widget.controller
                      .setHideOwnPhone(!widget.controller.hideOwnPhone),
                  icon: Icon(
                    widget.controller.hideOwnPhone
                        ? Icons.visibility_rounded
                        : Icons.visibility_off_rounded,
                    size: 17,
                    color: viber.incomingMuted,
                  ),
                ),
                if (!widget.controller.hideOwnPhone)
                  IconButton(
                    tooltip: tr.copyPhone,
                    visualDensity: VisualDensity.compact,
                    onPressed: () =>
                        _copyText(context, _formatPhone(acc.phone), tr),
                    icon: Icon(
                      Icons.copy_rounded,
                      size: 16,
                      color: viber.incomingMuted,
                    ),
                  ),
              ],
            ),
          ),
          _hairline(viber),
        ],
        if (notes != null) ...[
          _flatRow(
            label: tr.openMyNotes,
            viber: viber,
            leading: Icon(
              Icons.checklist_rounded,
              size: 18,
              color: viber.viberPurpleLight,
            ),
            onTap: () {
              widget.controller.openChat(notes.id);
              widget.onClose();
            },
          ),
          _hairline(viber),
        ],
        _flatRow(
          label: tr.setBackgroundLabel,
          viber: viber,
          trailing: ViberDoodleThumbnail(
            enabled: widget.controller.showChatWallpaper,
          ),
          onTap: () => widget.controller
              .setShowChatWallpaper(!widget.controller.showChatWallpaper),
        ),
        _hairline(viber),
        _flatRow(
          label: tr.navSettings,
          viber: viber,
          leading: Icon(
            Icons.settings_outlined,
            size: 18,
            color: viber.incomingMuted,
          ),
          onTap: widget.onOpenSettings,
        ),
        _hairline(viber),
      ],
    );
  }

  Widget _buildMemberProfileBody(
    ThemeData theme,
    ColorScheme cs,
    ViberColors viber,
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
    final onlineStatus = widget.controller.onlineStatusFor(directPeer);
    final onlineText =
        onlineStatus != null ? _formatOnlineSubtitle(onlineStatus, tr) : '';
    final memberSubtitle = [
      if (onlineText.isNotEmpty) onlineText,
      if (m.isAdmin) tr.adminBadge,
    ].join(' · ');

    return ListView(
      padding: EdgeInsets.zero,
      children: [
        _buildHeroHeader(
          title: m.name,
          subtitle: memberSubtitle,
          subtitleColor: onlineStatus?.isOnline == true
              ? viber.onlineGreen
              : Colors.white70,
          imagePath: avatarPath,
          viber: viber,
          showBack: true,
          trailingActions: [
            if (directPeer.isNotEmpty) ...[
              _heroIconBtn(
                icon: Icons.chat_bubble_outline_rounded,
                tooltip: tr.writeMessage,
                onPressed: () {
                  widget.controller.openChat('peer:$directPeer');
                  widget.onClose();
                },
              ),
              _heroIconBtn(
                icon: Icons.edit_outlined,
                tooltip: tr.renameContactTitle,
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
              ),
            ],
          ],
        ),
        _hairline(viber),
        if (directPeer.isNotEmpty) ...[
          _flatRow(
            label: tr.writeMessage,
            viber: viber,
            leading: Icon(
              Icons.chat_bubble_outline_rounded,
              size: 18,
              color: viber.viberPurpleLight,
            ),
            onTap: () {
              widget.controller.openChat('peer:$directPeer');
              widget.onClose();
            },
          ),
          _hairline(viber),
        ],
        if (displayPhone.isNotEmpty && !widget.controller.hideOthersPhones) ...[
          _flatRow(
            label: _formatPhone(displayPhone),
            viber: viber,
            leading: Icon(
              Icons.phone_outlined,
              size: 18,
              color: viber.incomingMuted,
            ),
            trailing: IconButton(
              tooltip: tr.copyPhone,
              visualDensity: VisualDensity.compact,
              onPressed: () =>
                  _copyText(context, _formatPhone(displayPhone), tr),
              icon: Icon(
                Icons.copy_rounded,
                size: 16,
                color: viber.incomingMuted,
              ),
            ),
          ),
          _hairline(viber),
        ],
        _flatRow(
          label: tr.encryptedLabel,
          viber: viber,
          trailing: Icon(
            Icons.lock_outline_rounded,
            size: 17,
            color: viber.incomingMuted,
          ),
          onTap: () => _showEncryptedDialog(context, tr),
        ),
        _hairline(viber),
        if (directPeer.isNotEmpty) ...[
          _sectionGap(viber),
          _flatRow(
            label: contact?.isBlocked == true
                ? tr.unblockContactAction
                : tr.blockContactAction,
            viber: viber,
            labelColor: contact?.isBlocked == true
                ? viber.viberPurpleLight
                : viber.dangerRed,
            onTap: () {
              final blocked = contact?.isBlocked == true;
              widget.controller.setContactBlocked(directPeer, !blocked);
            },
          ),
          _hairline(viber),
        ],
      ],
    );
  }

  Widget _buildChatInfoBody(
    ThemeData theme,
    ColorScheme cs,
    ViberColors viber,
    AppStrings tr,
  ) {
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
    final heroSubtitle = chat.isMyNotes
        ? ''
        : chat.isBusiness
            ? tr.businessChatSubtitle
            : chat.isGroup
                ? tr.participantsCount(
                    members.isNotEmpty ? members.length : chat.memberCount,
                  )
                : onlineStr;

    _ensureSharedMediaLoaded(chat.id);
    final allMedia = _cachedMedia;
    final gifs = _cachedGifs;
    final files = _cachedFiles;
    final links = _cachedLinks;

    return ListView(
      padding: EdgeInsets.zero,
      children: [
        _buildHeroHeader(
          title: chat.isMyNotes ? tr.myNotesTitle : chat.name,
          subtitle: heroSubtitle,
          subtitleColor: onlineStatus?.isOnline == true
              ? viber.onlineGreen
              : Colors.white70,
          imagePath: chat.avatarPath,
          viber: viber,
          isMyNotes: chat.isMyNotes,
          isBusiness: chat.isBusiness,
          trailingActions: [
            _heroIconBtn(
              icon: Icons.search_rounded,
              tooltip: tr.searchInChat,
              onPressed: widget.onTriggerSearch,
            ),
            if (!chat.isMyNotes)
              _heroIconBtn(
                icon: Icons.edit_outlined,
                tooltip: chat.isGroup
                    ? tr.renameGroupTitle
                    : tr.renameContactTitle,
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
              ),
            _heroIconBtn(
              icon: chat.isPinned
                  ? Icons.star_rounded
                  : Icons.star_border_rounded,
              tooltip: chat.isPinned ? tr.unpinChat : tr.pinChat,
              color: chat.isPinned ? const Color(0xFFFFD54F) : Colors.white,
              onPressed: () => widget.controller.toggleChatPinned(chat),
            ),
          ],
        ),
        _hairline(viber),

        // Media header + horizontal strip (or expanded 3-column grid)
        _flatRow(
          label: tr.sharedMediaTab,
          viber: viber,
          trailing: GestureDetector(
            onTap: () => setState(() {
              _expandedSection = _expandedSection == 'media' ? null : 'media';
            }),
            child: Text(
              _expandedSection == 'media' ? tr.hideAllLabel : tr.showAllLabel,
              style: TextStyle(
                color: viber.viberPurpleLight,
                fontSize: 13,
                fontWeight: FontWeight.w500,
              ),
            ),
          ),
          onTap: () => setState(() {
            _expandedSection = _expandedSection == 'media' ? null : 'media';
          }),
        ),
        if (allMedia.isNotEmpty)
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 0, 16, 12),
            child: _expandedSection == 'media'
                ? _buildMediaGrid(allMedia, theme, cs, viber, maxItems: 24)
                : _buildMediaPreviewStrip(allMedia, viber),
          ),
        _hairline(viber),

        // GIFs count row
        _flatRow(
          label: tr.gifsLabel,
          viber: viber,
          trailing: _countText(gifs.length, viber),
          onTap: gifs.isEmpty
              ? null
              : () => setState(() {
                    _expandedSection =
                        _expandedSection == 'gifs' ? null : 'gifs';
                  }),
        ),
        if (_expandedSection == 'gifs' && gifs.isNotEmpty)
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 0, 16, 12),
            child: _buildMediaGrid(gifs, theme, cs, viber, maxItems: 12),
          ),
        _hairline(viber),

        // Links count row
        _flatRow(
          label: tr.sharedLinksTab,
          viber: viber,
          trailing: _countText(links.length, viber),
          onTap: links.isEmpty
              ? null
              : () => setState(() {
                    _expandedSection =
                        _expandedSection == 'links' ? null : 'links';
                  }),
        ),
        if (_expandedSection == 'links' && links.isNotEmpty)
          _buildLinksList(links, theme, viber),
        _hairline(viber),

        // Files count row
        _flatRow(
          label: tr.sharedFilesTab,
          viber: viber,
          trailing: _countText(files.length, viber),
          onTap: files.isEmpty
              ? null
              : () => setState(() {
                    _expandedSection =
                        _expandedSection == 'files' ? null : 'files';
                  }),
        ),
        if (_expandedSection == 'files' && files.isNotEmpty)
          _buildFilesList(files, theme, viber, tr),
        _sectionGap(viber),

        // Phone number row (when visible)
        if (showPhone) ...[
          _flatRow(
            label: _formatPhone(resolvedPhone),
            viber: viber,
            leading: Icon(
              Icons.phone_outlined,
              size: 17,
              color: viber.incomingMuted,
            ),
            trailing: IconButton(
              tooltip: tr.copyPhone,
              visualDensity: VisualDensity.compact,
              onPressed: () =>
                  _copyText(context, _formatPhone(resolvedPhone), tr),
              icon: Icon(
                Icons.copy_rounded,
                size: 16,
                color: viber.incomingMuted,
              ),
            ),
          ),
          _hairline(viber),
        ],

        // Participants section (groups)
        if (chat.isGroup && !chat.isMyNotes) ...[
          _flatRow(
            label: '${tr.participants} (${members.length})',
            viber: viber,
            trailing: chat.groupId > 0
                ? MouseRegion(
                    cursor: SystemMouseCursors.click,
                    child: GestureDetector(
                      onTap: () => _showAddMembersToGroup(context, chat),
                      child: Text(
                        tr.addShortLabel,
                        style: TextStyle(
                          color: viber.viberPurpleLight,
                          fontSize: 13,
                          fontWeight: FontWeight.w500,
                        ),
                      ),
                    ),
                  )
                : null,
          ),
          if (members.isNotEmpty)
            Padding(
              padding: const EdgeInsets.only(bottom: 6),
              child: Column(
                children: [
                  for (final m in members)
                    _buildMemberRow(m, theme, cs, viber, tr, chat: chat),
                ],
              ),
            ),
          _sectionGap(viber),
        ],

        // Encrypted (i) row (matches Screenshot 3)
        if (!chat.isMyNotes) ...[
          _flatRow(
            label: tr.encryptedLabel,
            viber: viber,
            trailing: Icon(
              Icons.lock_outline_rounded,
              size: 17,
              color: viber.incomingMuted,
            ),
            onTap: () => _showEncryptedDialog(context, tr),
          ),
          _hairline(viber),
        ],

        // My Notes: "Hide completed notes" switch (matches Screenshot 2)
        if (chat.isMyNotes) ...[
          _flatRow(
            label: tr.hideCompletedNotesLabel,
            viber: viber,
            trailing: Transform.scale(
              scale: 0.78,
              child: Switch(
                value: widget.controller.hideCompletedNotes,
                activeThumbColor: Colors.white,
                activeTrackColor: viber.viberPurple,
                onChanged: widget.controller.setHideCompletedNotes,
              ),
            ),
            onTap: () => widget.controller
                .setHideCompletedNotes(!widget.controller.hideCompletedNotes),
          ),
          _hairline(viber),
        ] else ...[
          // Mute notifications switch
          _flatRow(
            label: tr.muteNotifications,
            viber: viber,
            trailing: Transform.scale(
              scale: 0.78,
              child: Switch(
                value: chat.isMuted,
                activeThumbColor: Colors.white,
                activeTrackColor: viber.viberPurple,
                onChanged: (_) => widget.controller.toggleChatMuted(chat),
              ),
            ),
            onTap: () => widget.controller.toggleChatMuted(chat),
          ),
          _hairline(viber),
        ],

        // Set background row with mini doodle preview square (matches Screenshots 2 & 3)
        _flatRow(
          label: tr.setBackgroundLabel,
          viber: viber,
          trailing: ViberDoodleThumbnail(
            enabled: widget.controller.showChatWallpaper,
          ),
          onTap: () => widget.controller
              .setShowChatWallpaper(!widget.controller.showChatWallpaper),
        ),
        _sectionGap(viber),

        // Archive / Unarchive
        _flatRow(
          label: chat.isArchived ? tr.actionUnarchive : tr.actionArchive,
          viber: viber,
          onTap: () =>
              widget.controller.setChatArchived(chat, !chat.isArchived),
        ),
        _hairline(viber),

        // Clear chat
        _flatRow(
          label: tr.actionClearHistory,
          viber: viber,
          onTap: () async {
            final ok = await _confirmDialog(
              context,
              tr.actionClearHistory,
              chat.isMyNotes ? tr.myNotesTitle : chat.name,
              tr.actionClearHistory,
            );
            if (ok) widget.controller.clearChatHistory(chat);
          },
        ),
        _hairline(viber),

        // Block contact (direct chats)
        if (!chat.isGroup && !chat.isMyNotes && chat.peerNumber.isNotEmpty) ...[
          _flatRow(
            label: contact?.isBlocked == true
                ? tr.unblockContactAction
                : tr.blockContactAction,
            viber: viber,
            labelColor: contact?.isBlocked == true
                ? viber.viberPurpleLight
                : viber.dangerRed,
            onTap: () {
              final blocked = contact?.isBlocked == true;
              widget.controller.setContactBlocked(chat.peerNumber, !blocked);
            },
          ),
          _hairline(viber),
        ],

        // Leave group / Delete chat (muted red like Screenshot 2)
        if (chat.isGroup && !chat.isMyNotes && chat.groupId > 0)
          _flatRow(
            label: tr.leaveGroupAction,
            viber: viber,
            labelColor: viber.dangerRed,
            onTap: () async {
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
          )
        else if (!chat.isMyNotes)
          _flatRow(
            label: tr.actionDeleteChat,
            viber: viber,
            labelColor: viber.dangerRed,
            onTap: () async {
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
          ),
        const SizedBox(height: 16),
      ],
    );
  }

  /// Compact 5-column single-row preview strip matching Screenshot 2 ("Media" -> thumbs).
  Widget _buildMediaPreviewStrip(List<ViberMessage> items, ViberColors viber) {
    final ordered = _sortAvailableMediaFirst(items);
    _autoQueueMissingMedia(ordered.take(8));
    final preview = ordered.take(5).toList();
    return SizedBox(
      height: 52,
      child: Row(
        children: [
          for (var i = 0; i < preview.length; i++) ...[
            if (i > 0) const SizedBox(width: 5),
            Expanded(child: _buildMediaThumbTile(preview[i], viber)),
          ],
          for (var i = preview.length; i < 5; i++) ...[
            if (i > 0) const SizedBox(width: 5),
            const Expanded(child: SizedBox.shrink()),
          ],
        ],
      ),
    );
  }

  Widget _buildMediaGrid(
    List<ViberMessage> items,
    ThemeData theme,
    ColorScheme cs,
    ViberColors viber, {
    int maxItems = 24,
  }) {
    final ordered = _sortAvailableMediaFirst(items);
    _autoQueueMissingMedia(ordered.take(12));
    final shown = ordered.take(maxItems).toList();
    return GridView.builder(
      shrinkWrap: true,
      physics: const NeverScrollableScrollPhysics(),
      gridDelegate: const SliverGridDelegateWithFixedCrossAxisCount(
        crossAxisCount: 3,
        crossAxisSpacing: 4,
        mainAxisSpacing: 4,
      ),
      itemCount: shown.length,
      itemBuilder: (_, i) => _buildMediaThumbTile(shown[i], viber),
    );
  }

  List<ViberMessage> _sortAvailableMediaFirst(List<ViberMessage> items) {
    return [...items]..sort((a, b) {
        final aHas = FileMediaCache.exists(a.mediaPath) ||
            FileMediaCache.exists(a.thumbPath);
        final bHas = FileMediaCache.exists(b.mediaPath) ||
            FileMediaCache.exists(b.thumbPath);
        if (aHas != bHas) return aHas ? -1 : 1;
        return b.rawTimestamp.compareTo(a.rawTimestamp);
      });
  }

  void _autoQueueMissingMedia(Iterable<ViberMessage> items) {
    var queued = 0;
    for (final m in items) {
      if (queued >= 8) break;
      final hasImg = FileMediaCache.exists(m.mediaPath) ||
          FileMediaCache.exists(m.thumbPath);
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
  }

  Widget _buildMediaThumbTile(ViberMessage m, ViberColors viber) {
    final hasLocal = FileMediaCache.exists(m.mediaPath);
    final hasThumb = FileMediaCache.exists(m.thumbPath);
    final img = hasLocal ? m.mediaPath : (hasThumb ? m.thumbPath : '');
    final isVideo = m.mediaType == 3 || m.mediaType == 14;
    final isDownloading = widget.controller.isMediaDownloading(m.downloadId);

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
          borderRadius: BorderRadius.circular(6),
          child: Stack(
            fit: StackFit.expand,
            children: [
              if (img.isNotEmpty)
                Image.file(
                  File(img),
                  cacheWidth: 160,
                  gaplessPlayback: true,
                  filterQuality: FilterQuality.low,
                  fit: BoxFit.cover,
                )
              else
                Container(
                  color: viber.searchFill,
                  alignment: Alignment.center,
                  child: isDownloading
                      ? const SizedBox(
                          width: 14,
                          height: 14,
                          child: CircularProgressIndicator(strokeWidth: 1.8),
                        )
                      : Icon(
                          isVideo
                              ? Icons.videocam_outlined
                              : Icons.image_outlined,
                          size: 18,
                          color: viber.incomingMuted,
                        ),
                ),
              if (isVideo && img.isNotEmpty)
                Container(
                  color: Colors.black26,
                  alignment: Alignment.center,
                  child: const Icon(
                    Icons.play_arrow_rounded,
                    color: Colors.white,
                    size: 20,
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }

  Widget _buildLinksList(
    List<ViberMessage> links,
    ThemeData theme,
    ViberColors viber,
  ) {
    return Padding(
      padding: const EdgeInsets.fromLTRB(12, 0, 12, 8),
      child: Column(
        children: [
          for (final m in links.take(15))
            Builder(
              builder: (_) {
                final url = ViberMessageContent.extractRichUrl(m) ?? '';
                final display = url.isNotEmpty
                    ? (Uri.tryParse(url)?.host ?? url)
                    : m.text;
                return InkWell(
                  borderRadius: BorderRadius.circular(8),
                  hoverColor: viber.hoverChatBg,
                  onTap: url.isNotEmpty
                      ? () => widget.controller.openExternalUrl(url)
                      : null,
                  child: Padding(
                    padding:
                        const EdgeInsets.symmetric(horizontal: 6, vertical: 6),
                    child: Row(
                      children: [
                        Icon(
                          Icons.link_rounded,
                          size: 16,
                          color: viber.viberPurpleLight,
                        ),
                        const SizedBox(width: 8),
                        Expanded(
                          child: Text(
                            display,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: TextStyle(
                              color: viber.viberPurpleLight,
                              fontSize: 12.5,
                            ),
                          ),
                        ),
                      ],
                    ),
                  ),
                );
              },
            ),
        ],
      ),
    );
  }

  Widget _buildFilesList(
    List<ViberMessage> files,
    ThemeData theme,
    ViberColors viber,
    AppStrings tr,
  ) {
    return Padding(
      padding: const EdgeInsets.fromLTRB(12, 0, 12, 8),
      child: Column(
        children: [
          for (final m in files.take(15))
            Builder(
              builder: (_) {
                final fname = ViberMessageContent.extractFileName(m);
                return InkWell(
                  borderRadius: BorderRadius.circular(8),
                  hoverColor: viber.hoverChatBg,
                  onTap: () {
                    if (m.mediaPath.isNotEmpty &&
                        File(m.mediaPath).existsSync()) {
                      widget.controller.openLocalFile(m.mediaPath);
                    } else if (m.downloadId.isNotEmpty) {
                      widget.controller.requestMediaDownload(m);
                    }
                  },
                  child: Padding(
                    padding:
                        const EdgeInsets.symmetric(horizontal: 6, vertical: 6),
                    child: Row(
                      children: [
                        Icon(
                          Icons.insert_drive_file_outlined,
                          size: 16,
                          color: viber.viberPurpleLight,
                        ),
                        const SizedBox(width: 8),
                        Expanded(
                          child: Text(
                            fname.isNotEmpty ? fname : tr.fileLabel,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: TextStyle(
                              color: viber.incomingText,
                              fontSize: 12.5,
                            ),
                          ),
                        ),
                        Icon(
                          m.mediaPath.isNotEmpty
                              ? Icons.open_in_new_rounded
                              : Icons.download_rounded,
                          size: 15,
                          color: viber.incomingMuted,
                        ),
                      ],
                    ),
                  ),
                );
              },
            ),
        ],
      ),
    );
  }

  Widget _buildMemberRow(
    ViberMember m,
    ThemeData theme,
    ColorScheme cs,
    ViberColors viber,
    AppStrings tr, {
    ViberChat? chat,
  }) {
    final hasImg = FileMediaCache.exists(m.avatarPath);
    return InkWell(
      hoverColor: viber.hoverChatBg,
      onTap: () => widget.onSelectMember?.call(m),
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 6),
        child: Row(
          children: [
            hasImg
                ? CircleAvatar(
                    radius: 17,
                    backgroundImage: FileMediaCache.resizedFileImage(
                      m.avatarPath,
                      cacheWidth: 96,
                    ),
                  )
                : CircleAvatar(
                    radius: 17,
                    backgroundColor: viber.searchFill,
                    foregroundColor: viber.incomingText,
                    child: Text(
                      m.name.isNotEmpty
                          ? m.name.characters.first.toUpperCase()
                          : '?',
                      style: const TextStyle(
                        fontSize: 13,
                        fontWeight: FontWeight.w600,
                      ),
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
                    style: TextStyle(
                      color: viber.incomingText,
                      fontSize: 13,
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
                      style: TextStyle(
                        color: viber.incomingMuted,
                        fontSize: 11,
                        fontFeatures: const [FontFeature.tabularFigures()],
                      ),
                    ),
                ],
              ),
            ),
            if (m.isAdmin)
              Padding(
                padding: const EdgeInsets.only(right: 4),
                child: Text(
                  tr.adminBadge,
                  style: TextStyle(
                    color: viber.viberPurpleLight,
                    fontSize: 11,
                    fontWeight: FontWeight.w500,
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
                  Icons.person_remove_outlined,
                  size: 16,
                  color: viber.incomingMuted,
                ),
              ),
          ],
        ),
      ),
    );
  }
}
