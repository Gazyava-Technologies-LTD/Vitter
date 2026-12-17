import 'package:file_picker/file_picker.dart';
import 'package:material_ui/material_ui.dart';

import '../../core/app_strings.dart';

/// Quick reaction emoji palette used in message context menus and hover bars.
const List<String> kQuickReactions = ['👍', '❤️', '😂', '😮', '😢', '🙏'];

/// Official free Viber sticker packs hosted on `content.cdn.viber.com`.
class _StickerPack {
  const _StickerPack({
    required this.name,
    required this.packId,
    required this.stickerIds,
  });

  final String name;
  final int packId;
  final List<int> stickerIds;

  String urlFor(int stickerId) =>
      'https://content.cdn.viber.com/stickers/160/$packId/${stickerId.toString().padLeft(8, '0')}.png';
}

const List<_StickerPack> _kFreeViberPacks = [
  _StickerPack(
    name: 'Legcat',
    packId: 40100,
    stickerIds: [
      40100, 40101, 40102, 40103, 40104, 40105, 40106, 40107,
      40108, 40109, 40110, 40111, 40112, 40113, 40114, 40115,
    ],
  ),
  _StickerPack(
    name: 'Freddie',
    packId: 40000,
    stickerIds: [
      40000, 40001, 40002, 40003, 40004, 40005, 40006, 40007,
      40008, 40009, 40010, 40011, 40012, 40013, 40014, 40015,
    ],
  ),
  _StickerPack(
    name: 'Violet',
    packId: 40200,
    stickerIds: [
      40200, 40201, 40202, 40203, 40204, 40205, 40206, 40207,
      40208, 40209, 40210, 40211, 40212, 40213, 40214, 40215,
    ],
  ),
];

const Map<String, List<String>> _kEmojiCategories = {
  '😀': [
    '😀', '😃', '😄', '😁', '😆', '😅', '🤣', '😂',
    '🙂', '😉', '😊', '😇', '🥰', '😍', '🤩', '😘',
    '😋', '😛', '😜', '🤪', '😝', '🤑', '🤗', '🤭',
    '🤔', '🤐', '🤨', '😐', '😑', '😶', '😏', '😒',
    '🙄', '😬', '😌', '😔', '😪', '😴', '😷', '🤒',
    '🥵', '🥶', '😵', '🤯', '🤠', '🥳', '😎', '🤓',
    '😕', '😟', '🙁', '😮', '😯', '😲', '😳', '🥺',
    '😢', '😭', '😤', '😠', '😡', '🤬', '😱', '😨',
  ],
  '👍': [
    '👍', '👎', '👌', '🤌', '✌️', '🤞', '🤟', '🤘',
    '🤙', '👈', '👉', '👆', '👇', '☝️', '👋', '🤚',
    '🖐️', '✋', '👏', '🙌', '👐', '🤲', '🤝', '🙏',
    '💪', '🫶', '🫡', '✍️', '👀', '🧠', '🎉', '🎊',
  ],
  '❤️': [
    '❤️', '🧡', '💛', '💚', '💙', '💜', '🖤', '🤍',
    '💔', '❤️‍🔥', '💕', '💞', '💓', '💗', '💖', '💘',
    '🔥', '✨', '⭐', '🌟', '⚡', '💥', '💯', '✅',
    '❌', '⚠️', '❓', '❗', '💬', '📌', '🔔', '🎵',
  ],
  '☕': [
    '☕', '🍵', '🍺', '🍻', '🥂', '🍷', '🍕', '🍔',
    '🍟', '🌭', '🌮', '🍣', '🍜', '🍰', '🎂', '🍩',
    '🍎', '🍌', '🍓', '🥑', '🌸', '🌻', '🌲', '☀️',
    '🌙', '⛅', '🌧️', '❄️', '🐶', '🐱', '🦊', '🐻',
  ],
  '💻': [
    '💻', '🖥️', '📱', '⌨️', '🖱️', '📷', '🎥', '🎧',
    '🎮', '🚗', '✈️', '🚀', '🏠', '🏢', '📍', '🗺️',
    '📅', '⏰', '📎', '📁', '📝', '🔒', '🔑', '💡',
    '🛠️', '⚙️', '📦', '🎁', '💰', '💳', '📈', '🏆',
  ],
};

class ComposerPickerPanel extends StatefulWidget {
  const ComposerPickerPanel({
    super.key,
    required this.onPickEmoji,
    required this.onPickSticker,
    required this.onPickGifFile,
    required this.onPickGifUrl,
    required this.onClose,
  });

  final ValueChanged<String> onPickEmoji;
  final void Function(int stickerId, String imageUrl) onPickSticker;
  final ValueChanged<String> onPickGifFile;
  final ValueChanged<String> onPickGifUrl;
  final VoidCallback onClose;

  @override
  State<ComposerPickerPanel> createState() => _ComposerPickerPanelState();
}

class _ComposerPickerPanelState extends State<ComposerPickerPanel> {
  int _tabIndex = 0; // 0=Emoji, 1=Stickers, 2=GIF
  String _emojiCat = _kEmojiCategories.keys.first;
  int _stickerPackIdx = 0;
  final _gifUrlCtrl = TextEditingController();

  @override
  void dispose() {
    _gifUrlCtrl.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final cs = theme.colorScheme;
    final tr = AppStrings.of(context);

    return Container(
      height: 296,
      decoration: BoxDecoration(
        color: cs.surfaceContainerLow,
        border: Border(
          top: BorderSide(color: cs.outlineVariant.withValues(alpha: 0.35)),
        ),
      ),
      child: Column(
        children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(12, 8, 8, 6),
            child: Row(
              children: [
                _tabPill(0, tr.tabEmoji, theme, cs),
                const SizedBox(width: 6),
                _tabPill(1, tr.tabStickers, theme, cs),
                const SizedBox(width: 6),
                _tabPill(2, tr.tabGif, theme, cs),
                const Spacer(),
                IconButton(
                  onPressed: widget.onClose,
                  icon: const Icon(Icons.close_rounded, size: 18),
                  visualDensity: VisualDensity.compact,
                ),
              ],
            ),
          ),
          Expanded(
            child: switch (_tabIndex) {
              0 => _buildEmojiTab(cs),
              1 => _buildStickersTab(theme, cs),
              _ => _buildGifTab(theme, cs, tr),
            },
          ),
        ],
      ),
    );
  }

  Widget _tabPill(int idx, String label, ThemeData theme, ColorScheme cs) {
    final active = _tabIndex == idx;
    return InkWell(
      borderRadius: BorderRadius.circular(8),
      onTap: () => setState(() => _tabIndex = idx),
      child: Container(
        padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 6),
        decoration: BoxDecoration(
          color: active ? cs.secondaryContainer : Colors.transparent,
          borderRadius: BorderRadius.circular(8),
        ),
        child: Text(
          label,
          style: theme.textTheme.labelMedium?.copyWith(
            color: active ? cs.onSecondaryContainer : cs.onSurfaceVariant,
            fontWeight: active ? FontWeight.w600 : FontWeight.w500,
          ),
        ),
      ),
    );
  }

  Widget _buildEmojiTab(ColorScheme cs) {
    final list = _kEmojiCategories[_emojiCat] ?? const [];
    return Column(
      children: [
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 2),
          child: Row(
            children: [
              for (final cat in _kEmojiCategories.keys)
                Padding(
                  padding: const EdgeInsets.only(right: 6),
                  child: InkWell(
                    borderRadius: BorderRadius.circular(8),
                    onTap: () => setState(() => _emojiCat = cat),
                    child: Container(
                      padding: const EdgeInsets.symmetric(
                        horizontal: 8,
                        vertical: 4,
                      ),
                      decoration: BoxDecoration(
                        color: _emojiCat == cat
                            ? cs.surfaceContainerHighest
                            : Colors.transparent,
                        borderRadius: BorderRadius.circular(8),
                      ),
                      child: Text(cat, style: const TextStyle(fontSize: 16)),
                    ),
                  ),
                ),
            ],
          ),
        ),
        Expanded(
          child: GridView.builder(
            padding: const EdgeInsets.fromLTRB(12, 6, 12, 10),
            gridDelegate: const SliverGridDelegateWithMaxCrossAxisExtent(
              maxCrossAxisExtent: 42,
              mainAxisSpacing: 4,
              crossAxisSpacing: 4,
            ),
            itemCount: list.length,
            itemBuilder: (context, i) {
              final e = list[i];
              return InkWell(
                borderRadius: BorderRadius.circular(8),
                onTap: () => widget.onPickEmoji(e),
                child: Center(
                  child: Text(e, style: const TextStyle(fontSize: 22)),
                ),
              );
            },
          ),
        ),
      ],
    );
  }

  Widget _buildStickersTab(ThemeData theme, ColorScheme cs) {
    final pack = _kFreeViberPacks[_stickerPackIdx];
    return Column(
      children: [
        SizedBox(
          height: 34,
          child: ListView.separated(
            scrollDirection: Axis.horizontal,
            padding: const EdgeInsets.symmetric(horizontal: 12),
            itemCount: _kFreeViberPacks.length,
            separatorBuilder: (_, _) => const SizedBox(width: 6),
            itemBuilder: (context, idx) {
              final p = _kFreeViberPacks[idx];
              final sel = idx == _stickerPackIdx;
              return ChoiceChip(
                label: Text(p.name),
                selected: sel,
                onSelected: (_) => setState(() => _stickerPackIdx = idx),
                visualDensity: VisualDensity.compact,
              );
            },
          ),
        ),
        const SizedBox(height: 6),
        Expanded(
          child: GridView.builder(
            padding: const EdgeInsets.fromLTRB(12, 4, 12, 12),
            gridDelegate: const SliverGridDelegateWithMaxCrossAxisExtent(
              maxCrossAxisExtent: 86,
              mainAxisSpacing: 8,
              crossAxisSpacing: 8,
            ),
            itemCount: pack.stickerIds.length,
            itemBuilder: (context, idx) {
              final sid = pack.stickerIds[idx];
              final url = pack.urlFor(sid);
              return InkWell(
                borderRadius: BorderRadius.circular(10),
                onTap: () => widget.onPickSticker(sid, url),
                child: Container(
                  padding: const EdgeInsets.all(6),
                  decoration: BoxDecoration(
                    color: cs.surfaceContainerHigh,
                    borderRadius: BorderRadius.circular(10),
                  ),
                  child: Image.network(
                    url,
                    fit: BoxFit.contain,
                    errorBuilder: (_, _, _) => Center(
                      child: Column(
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          Icon(
                            Icons.sticky_note_2_rounded,
                            size: 22,
                            color: cs.primary,
                          ),
                          const SizedBox(height: 2),
                          Text(
                            '#$sid',
                            style: theme.textTheme.labelSmall?.copyWith(
                              color: cs.onSurfaceVariant,
                            ),
                          ),
                        ],
                      ),
                    ),
                  ),
                ),
              );
            },
          ),
        ),
      ],
    );
  }

  Widget _buildGifTab(ThemeData theme, ColorScheme cs, AppStrings tr) {
    return Padding(
      padding: const EdgeInsets.all(16),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Expanded(
                child: TextField(
                  controller: _gifUrlCtrl,
                  decoration: InputDecoration(
                    hintText: tr.sendGifUrlHint,
                    isDense: true,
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
              FilledButton(
                onPressed: () {
                  final u = _gifUrlCtrl.text.trim();
                  if (u.startsWith('http://') || u.startsWith('https://')) {
                    widget.onPickGifUrl(u);
                    _gifUrlCtrl.clear();
                  }
                },
                child: Text(tr.sendLabel),
              ),
            ],
          ),
          const SizedBox(height: 12),
          FilledButton.tonalIcon(
            onPressed: () async {
              final files = await FilePicker.pickFiles(
                type: FileType.custom,
                allowedExtensions: ['gif'],
              );
              final path = files.isNotEmpty ? files.first.path : null;
              if (path != null && path.isNotEmpty) {
                widget.onPickGifFile(path);
              }
            },
            icon: const Icon(Icons.gif_box_rounded, size: 18),
            label: Text(tr.chooseGifFile),
          ),
        ],
      ),
    );
  }
}
