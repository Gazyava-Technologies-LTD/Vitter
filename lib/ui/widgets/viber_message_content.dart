import 'dart:convert';
import 'dart:io';

import 'package:flutter/gestures.dart';
import 'package:material_ui/material_ui.dart';

import '../../core/app_strings.dart';
import '../../core/file_cache.dart';
import '../../core/inline_audio_player.dart';
import '../../core/viber_models.dart';
import '../../core/vitter_controller.dart';
import '../theme.dart';

/// Renders all 15 official Viber `MediaType` formats (`0..14`) plus quoted reply bars
/// and `MsgInfo` rich payloads (Polls, Locations, Contacts, RichMedia/Business cards,
/// Video Notes, Voice, Files, GIFs, Stickers, Photos, Videos).
class ViberMessageContent extends StatelessWidget {
  const ViberMessageContent({
    super.key,
    required this.message,
    required this.controller,
    required this.onOpenImage,
    required this.onOpenContact,
    this.isMyNotes = false,
    this.mediaTimestampOverlay,
  });

  final ViberMessage message;
  final VitterController controller;
  final ValueChanged<String> onOpenImage;
  final void Function(String phoneOrId) onOpenContact;
  final bool isMyNotes;
  final Widget? mediaTimestampOverlay;

  /// True when the message renders a pure photo/GIF without caption or quote,
  /// matching Rakuten Viber's full-bleed framed photo bubble with overlaid time pill.
  static bool isFullBleedPhoto(ViberMessage msg) {
    if (msg.mediaType != 1 && msg.mediaType != 6 && msg.mediaType != 11) {
      return false;
    }
    final hasImg = FileMediaCache.exists(msg.mediaPath) ||
        FileMediaCache.exists(msg.thumbPath);
    if (!hasImg) return false;
    if (msg.reactions.isNotEmpty) return false;
    final info = parseMsgInfoRaw(msg.msgInfo);
    if (info != null &&
        (info['quotedMessage'] != null ||
            info['QuotedMessage'] != null ||
            info['reply'] != null)) {
      return false;
    }
    final t = msg.text.trim();
    if (t.isEmpty || isSyntheticPlaceholder(msg)) return true;
    if (t == extractFileName(msg) || RegExp(r'^[0-9a-fA-F]{32}$').hasMatch(t)) {
      return true;
    }
    return false;
  }

  static String formatDuration(int raw) {
    if (raw <= 0) return '';
    final secs = raw > 10000 ? (raw / 1000).round() : raw;
    final m = secs ~/ 60;
    final s = secs % 60;
    return '$m:${s.toString().padLeft(2, '0')}';
  }

  static String formatFileSize(num? bytes) {
    if (bytes == null || bytes <= 0) return '';
    final b = bytes.toDouble();
    if (b < 1024) return '${b.toInt()} B';
    if (b < 1024 * 1024) return '${(b / 1024).toStringAsFixed(1)} KB';
    return '${(b / (1024 * 1024)).toStringAsFixed(1)} MB';
  }

  static double _scaleCoord(int raw) {
    if (raw == 0) return 0;
    if (raw.abs() > 1000000) return raw / 1e7;
    if (raw.abs() > 1000) return raw / 1e6;
    return raw.toDouble();
  }

  static String? extractFirstUrl(String text) {
    final m = RegExp(r'https?://[^\s<>"]+').firstMatch(text);
    return m?.group(0);
  }

  static final Map<String, Map<String, dynamic>?> _msgInfoCache = {};
  static final Map<String, List<Map<String, dynamic>>?> _formattedArrayCache = {};

  static Map<String, dynamic>? parseMsgInfoRaw(String raw) {
    if (raw.trim().isEmpty) return null;
    if (_msgInfoCache.containsKey(raw)) return _msgInfoCache[raw];
    Map<String, dynamic>? parsed;
    try {
      final decoded = jsonDecode(raw);
      parsed = decoded is Map<String, dynamic> ? decoded : null;
    } catch (_) {
      parsed = null;
    }
    if (_msgInfoCache.length > 512) {
      _msgInfoCache.clear();
    }
    _msgInfoCache[raw] = parsed;
    return parsed;
  }

  /// Parses Viber `MEDIA_TYPE_FORMATTED_MESSAGE` (`mediaType == 7`) JSON arrays
  /// such as `[{"Type":"txt","Text":"..."}, {"Type":"img",...}, {"Type":"btn",...}, {"Type":"carousel",...}]`.
  static List<Map<String, dynamic>>? parseFormattedBlocks(String raw) {
    final trimmed = raw.trim();
    if (!trimmed.startsWith('[')) return null;
    if (_formattedArrayCache.containsKey(trimmed)) {
      return _formattedArrayCache[trimmed];
    }
    List<Map<String, dynamic>>? out;
    try {
      final decoded = jsonDecode(trimmed);
      if (decoded is List) {
        final items = <Map<String, dynamic>>[];
        for (final el in decoded) {
          if (el is Map) {
            final map = Map<String, dynamic>.from(el);
            final type = (map['Type'] ?? map['type'] ?? '').toString().trim();
            if (type.isNotEmpty) {
              items.add(map);
            }
          }
        }
        if (items.isNotEmpty) {
          out = items;
        }
      }
    } catch (_) {
      out = null;
    }
    if (_formattedArrayCache.length > 512) {
      _formattedArrayCache.clear();
    }
    _formattedArrayCache[trimmed] = out;
    return out;
  }

  /// Extracts a clean human-readable preview line from a formatted JSON array (if any).
  static String? extractFormattedPreviewText(String raw) {
    final blocks = parseFormattedBlocks(raw);
    if (blocks == null) return null;
    for (final b in blocks) {
      final type = (b['Type'] ?? b['type'] ?? '').toString().toLowerCase();
      if (type == 'txt') {
        final t = (b['Text'] ?? b['text'] ?? '').toString().trim();
        if (t.isNotEmpty && !t.startsWith('#')) {
          return t
              .replaceAll(RegExp(r'[\r\n\t]+'), ' ')
              .replaceAll(RegExp(r'[*~`]+'), '')
              .replaceAll(RegExp(r'\s{2,}'), ' ')
              .trim();
        }
      }
    }
    return null;
  }

  static final RegExp _urlAndCodePattern = RegExp(
    r'```([\s\S]+?)```|(https?://[^\s<>"]+|(?:www\.)[^\s<>"]+)',
  );

  static final RegExp _inlineFormatPattern = RegExp(
    r'(\*[^\s\n*](?:[^\n*]*?[^\s\n*])?\*|(?<![\p{L}\p{N}_])_[^\s\n_](?:[^\n_]*?[^\s\n_])?_(?![\p{L}\p{N}_])|~[^\s\n~](?:[^\n~]*?[^\s\n~])?~)',
    unicode: true,
  );

  /// Parses Viber inline formatting (`*bold*`, `_italic_`, `~strike~`, ```` ```mono``` ````)
  /// and auto-links `http(s)://` / `www.` URLs while never mangling `_`/`*` inside URLs.
  static List<InlineSpan> buildFormattedSpans(
    String text, {
    required TextStyle baseStyle,
    required Color linkColor,
    required Color codeBgColor,
    ValueChanged<String>? onOpenUrl,
    List<GestureRecognizer>? ownedRecognizers,
  }) {
    final spans = <InlineSpan>[];
    int cursor = 0;

    void addStyledPlain(String segment) {
      if (segment.isEmpty) return;
      int segPos = 0;
      for (final m in _inlineFormatPattern.allMatches(segment)) {
        if (m.start > segPos) {
          spans.add(
            TextSpan(text: segment.substring(segPos, m.start), style: baseStyle),
          );
        }
        final token = m.group(0)!;
        final marker = token[0];
        final inner = token.substring(1, token.length - 1);
        final TextStyle styled = switch (marker) {
          '*' => baseStyle.copyWith(fontWeight: FontWeight.w700),
          '_' => baseStyle.copyWith(fontStyle: FontStyle.italic),
          '~' => baseStyle.copyWith(
              decoration: TextDecoration.combine([
                if (baseStyle.decoration != null) baseStyle.decoration!,
                TextDecoration.lineThrough,
              ]),
            ),
          _ => baseStyle,
        };
        spans.add(TextSpan(text: inner, style: styled));
        segPos = m.end;
      }
      if (segPos < segment.length) {
        spans.add(TextSpan(text: segment.substring(segPos), style: baseStyle));
      }
    }

    for (final m in _urlAndCodePattern.allMatches(text)) {
      if (m.start > cursor) {
        addStyledPlain(text.substring(cursor, m.start));
      }
      final codeGroup = m.group(1);
      final urlGroup = m.group(2);
      if (codeGroup != null) {
        spans.add(
          TextSpan(
            text: codeGroup,
            style: baseStyle.copyWith(
              fontFamily: 'Consolas',
              fontFamilyFallback: const ['monospace'],
              backgroundColor: codeBgColor,
            ),
          ),
        );
      } else if (urlGroup != null) {
        // Trim trailing sentence punctuation (`.`, `,`, `;`, `)`, `!`) from link target
        var cleanUrl = urlGroup;
        var trailing = '';
        while (cleanUrl.isNotEmpty &&
            '.,;:!?)]»'.contains(cleanUrl[cleanUrl.length - 1])) {
          trailing = cleanUrl[cleanUrl.length - 1] + trailing;
          cleanUrl = cleanUrl.substring(0, cleanUrl.length - 1);
        }
        if (cleanUrl.isNotEmpty) {
          final launchTarget = cleanUrl.startsWith('http://') ||
                  cleanUrl.startsWith('https://')
              ? cleanUrl
              : 'https://$cleanUrl';
          TapGestureRecognizer? recognizer;
          if (onOpenUrl != null) {
            recognizer = TapGestureRecognizer()
              ..onTap = () => onOpenUrl(launchTarget);
            ownedRecognizers?.add(recognizer);
          }
          spans.add(
            TextSpan(
              text: cleanUrl,
              style: baseStyle.copyWith(
                color: linkColor,
                decoration: TextDecoration.underline,
                decorationColor: linkColor,
              ),
              recognizer: recognizer,
            ),
          );
        }
        if (trailing.isNotEmpty) {
          spans.add(TextSpan(text: trailing, style: baseStyle));
        }
      }
      cursor = m.end;
    }

    if (cursor < text.length) {
      addStyledPlain(text.substring(cursor));
    }
    return spans;
  }

  static String extractFileName(ViberMessage msg) {
    final info = parseMsgInfoRaw(msg.msgInfo);
    final fi = (info?['fileInfo'] ?? info?['FileInfo']);
    final fiMap = fi is Map ? fi : null;
    final fromInfo = (fiMap?['FileName'] ??
            fiMap?['fileName'] ??
            fiMap?['file_name'] ??
            info?['FileName'] ??
            info?['fileName'] ??
            info?['file_name'] ??
            '')
        .toString()
        .trim();
    if (fromInfo.isNotEmpty) return fromInfo;
    if (!isSyntheticPlaceholder(msg) && msg.text.trim().isNotEmpty) {
      return msg.text.trim();
    }
    if (msg.mediaPath.isNotEmpty) {
      final parts = msg.mediaPath.split(Platform.pathSeparator);
      if (parts.isNotEmpty && parts.last.isNotEmpty) {
        return parts.last;
      }
    }
    return '';
  }

  static bool isCustomStickerUrlText(String text) {
    final lower = text.toLowerCase();
    return lower.contains('custom-sticker-pack.cdn.viber.com/') ||
        lower.contains('/custom-stickers/');
  }

  static String? _firstHttpUrl(Iterable<Object?> candidates) {
    for (final raw in candidates) {
      if (raw == null) continue;
      final s = raw.toString().trim();
      if (s.isEmpty) continue;
      if (s.startsWith('http://') || s.startsWith('https://')) {
        return s;
      }
      final extracted = extractFirstUrl(s);
      if (extracted != null) return extracted;
    }
    return null;
  }

  /// Extracts the direct image URL when a message is a Viber custom sticker
  /// (typically delivered as `mediaType == 8` with `custom_sticker_info` or
  /// `ContentType: image/*` and a `custom-sticker-pack.cdn.viber.com` URL).
  static String? extractCustomStickerUrl(ViberMessage msg) {
    final info = parseMsgInfoRaw(msg.msgInfo);
    final hasCustomStickerInfo = info != null &&
        (info['custom_sticker_info'] != null ||
            info['customStickerInfo'] != null);
    final contentType = (info?['ContentType'] ?? info?['contentType'] ?? '')
        .toString()
        .trim()
        .toLowerCase();
    final isDirectImageMedia =
        msg.mediaType == 8 && contentType.startsWith('image/');

    final candidate = _firstHttpUrl([
      info?['ThumbnailURL'],
      info?['thumbnailUrl'],
      info?['thumbnail_url'],
      info?['URL'],
      info?['Url'],
      info?['url'],
      info?['Text'],
      info?['text'],
      msg.text,
    ]);
    if (candidate == null) return null;

    if (hasCustomStickerInfo ||
        isDirectImageMedia ||
        isCustomStickerUrlText(candidate)) {
      return candidate;
    }
    return null;
  }

  static String? extractRichUrl(ViberMessage msg) {
    final info = parseMsgInfoRaw(msg.msgInfo);
    if (info != null) {
      for (final key in const [
        'url',
        'URL',
        'Url',
        'ActionBody',
        'inviteLink',
        'generalInviteLink',
      ]) {
        final v = info[key]?.toString().trim() ?? '';
        if (v.startsWith('http://') || v.startsWith('https://')) {
          return v;
        }
      }
      final fromJson = extractFirstUrl(msg.msgInfo);
      if (fromJson != null) return fromJson;
    }
    return extractFirstUrl(msg.text);
  }

  static bool isSyntheticPlaceholder(ViberMessage msg) {
    final t = msg.text.trim();
    if (t.isEmpty) return true;
    const placeholders = {
      '[Photo]',
      '[Video]',
      '[Voice message]',
      '[File]',
      '[Sticker]',
      '[Location]',
      '[GIF]',
      '[Formatted message]',
      '[URL]',
      '[Contact]',
      '[Secret media]',
      '[Business message]',
      '[Viber Pay]',
      '[Video note]',
      '[Attachment]',
      '[Media]',
    };
    return placeholders.contains(t);
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final cs = theme.colorScheme;
    final tr = AppStrings.of(context);
    final viber = ViberColors.of(context);
    final info = parseMsgInfoRaw(message.msgInfo);
    final formattedBlocks = parseFormattedBlocks(message.msgInfo) ??
        parseFormattedBlocks(message.text);
    final customStickerUrl = extractCustomStickerUrl(message);
    var renderedFormattedBlocks = false;

    final hasLocal = FileMediaCache.exists(message.mediaPath);
    final hasThumb = FileMediaCache.exists(message.thumbPath);
    final isDownloading = controller.isMediaDownloading(message.downloadId);
    final isFailed = controller.isMediaFailed(message.downloadId);

    final children = <Widget>[];

    // Quoted reply bar (when MsgInfo carries Reply/Quoted message metadata)
    final quoted = _extractQuote(info);
    if (quoted != null) {
      children.add(_buildQuoteBar(quoted.$1, quoted.$2, theme, cs));
    }

    // Specific format card by official Viber MediaType (0..14)
    switch (message.mediaType) {
      case 1: // MEDIA_TYPE_PICTURE
      case 6: // MEDIA_TYPE_ANIMATED_MESSAGE (GIF)
      case 11: // MEDIA_TYPE_SECRET_MEDIA
        children.add(
          _buildPhotoOrGifCard(
            theme,
            cs,
            tr,
            hasLocal: hasLocal,
            hasThumb: hasThumb,
            isDownloading: isDownloading,
            isFailed: isFailed,
            badge: message.mediaType == 6
                ? tr.gifLabel
                : (message.mediaType == 11 ? tr.secretMediaLabel : null),
          ),
        );
        break;

      case 2: // MEDIA_TYPE_AUDIO (Voice)
        children.add(
          _buildVoiceCard(
            theme,
            cs,
            tr,
            hasLocal: hasLocal,
            isDownloading: isDownloading,
            isFailed: isFailed,
          ),
        );
        break;

      case 3: // MEDIA_TYPE_VIDEO
        children.add(
          _buildVideoCard(
            theme,
            cs,
            tr,
            hasLocal: hasLocal,
            hasThumb: hasThumb,
            isDownloading: isDownloading,
            isFailed: isFailed,
          ),
        );
        break;

      case 4: // MEDIA_TYPE_STICKER
        if (!hasLocal && !hasThumb && customStickerUrl != null) {
          children.add(
            _buildCustomStickerCard(customStickerUrl, theme, cs, tr, info),
          );
        } else {
          children.add(
            _buildStickerCard(
              theme,
              cs,
              tr,
              info,
              hasLocal: hasLocal,
              hasThumb: hasThumb,
            ),
          );
        }
        break;

      case 5: // MEDIA_TYPE_LOCATION (or Poll/Location inside MsgInfo)
        children.add(_buildLocationOrEventCard(theme, cs, tr, info));
        break;

      case 7: // MEDIA_TYPE_FORMATTED_MESSAGE (Polls / Formatted / Business Rich Blocks)
        final poll = _extractPoll(info);
        if (poll != null) {
          children.add(_buildPollCard(poll.$1, poll.$2, theme, cs, tr));
        } else if (formattedBlocks != null) {
          final widgets = _buildFormattedBlocks(
            formattedBlocks,
            theme,
            cs,
            viber,
            tr,
          );
          if (widgets.isNotEmpty) {
            children.addAll(widgets);
            renderedFormattedBlocks = true;
          }
        } else if (info != null) {
          final rich = _buildRichMediaCard(theme, cs, tr, info);
          if (rich != null) children.add(rich);
        }
        break;

      case 8: // MEDIA_TYPE_URL
      case 12: // MEDIA_TYPE_PA (Public Account / Business rich card)
        if (customStickerUrl != null) {
          children.add(
            _buildCustomStickerCard(customStickerUrl, theme, cs, tr, info),
          );
        } else {
          final rich = _buildRichMediaCard(theme, cs, tr, info);
          if (rich != null) {
            children.add(rich);
          } else {
            final url = extractRichUrl(message);
            if (url != null) {
              children.add(_buildSimpleLinkChip(url, theme, cs, tr));
            } else if (isSyntheticPlaceholder(message)) {
              children.add(_buildCompactFallbackChip(
                icon: Icons.link_rounded,
                label: tr.linkLabel,
                hint:
                    controller.needsMetadataResync ? tr.syncToLoadDetails : null,
                onTap: controller.needsMetadataResync
                    ? controller.startHistorySync
                    : null,
                theme: theme,
                cs: cs,
              ));
            }
          }
        }
        break;

      case 9: // MEDIA_TYPE_CONTACT (vCard)
        children.add(_buildContactCard(theme, cs, tr, info));
        break;

      case 10: // MEDIA_TYPE_FILE
        children.add(
          _buildFileCard(
            theme,
            cs,
            tr,
            info,
            hasLocal: hasLocal,
            isDownloading: isDownloading,
            isFailed: isFailed,
          ),
        );
        break;

      case 13: // MEDIA_TYPE_WALLET
        children.add(_buildWalletCard(theme, cs, tr, info));
        break;

      case 14: // MEDIA_TYPE_VIDEO_PTT (Round Video Note)
        children.add(
          _buildVideoNoteCard(
            theme,
            cs,
            tr,
            hasLocal: hasLocal,
            hasThumb: hasThumb,
            isDownloading: isDownloading,
            isFailed: isFailed,
          ),
        );
        break;

      default:
        if (customStickerUrl != null) {
          children.add(
            _buildCustomStickerCard(customStickerUrl, theme, cs, tr, info),
          );
        } else if (hasLocal) {
          children.add(
            _buildPhotoOrGifCard(
              theme,
              cs,
              tr,
              hasLocal: true,
              hasThumb: hasThumb,
              isDownloading: false,
              isFailed: false,
            ),
          );
        }
        break;
    }

    // Body text (suppress synthetic placeholders, custom sticker URLs/filenames,
    // and internal photo/video filenames or 32-char hex hashes)
    final hasDedicatedCard = message.mediaType != 0 || customStickerUrl != null;
    final isMediaKind = const {1, 3, 6, 11, 14}.contains(message.mediaType);
    final trimmedText = message.text.trim();
    final isInternalMediaName = isMediaKind &&
        trimmedText.isNotEmpty &&
        (trimmedText == extractFileName(message) ||
            RegExp(r'^[0-9a-fA-F]{32}$').hasMatch(trimmedText));
    final isCustomStickerBody = customStickerUrl != null &&
        trimmedText.isNotEmpty &&
        (trimmedText == customStickerUrl ||
            trimmedText == extractFileName(message) ||
            ((trimmedText.startsWith('http://') ||
                    trimmedText.startsWith('https://')) &&
                !trimmedText.contains(RegExp(r'\s')) &&
                isCustomStickerUrlText(trimmedText)) ||
            RegExp(r'^[\w\-\.\s]+\.(png|webp|gif|jpe?g)$', caseSensitive: false)
                .hasMatch(trimmedText));
    final isRawFormattedJson =
        trimmedText.startsWith('[') && parseFormattedBlocks(trimmedText) != null;
    final showText = trimmedText.isNotEmpty &&
        !renderedFormattedBlocks &&
        !isRawFormattedJson &&
        !(hasDedicatedCard && isSyntheticPlaceholder(message)) &&
        !isInternalMediaName &&
        !isCustomStickerBody;

    if (showText) {
      final isTaskNote = isMyNotes ||
          message.msgInfo.contains('checkedToken') ||
          message.noteChecked;
      final baseStyle = (theme.textTheme.bodyMedium ?? const TextStyle()).copyWith(
        color: message.isOutgoing ? viber.outgoingText : viber.incomingText,
        fontSize: 14,
        height: 1.35,
        decoration:
            isTaskNote && message.noteChecked ? TextDecoration.lineThrough : null,
        decorationColor:
            message.isOutgoing ? viber.outgoingMuted : viber.incomingMuted,
      );
      final linkColor = message.isOutgoing
          ? viber.outgoingText.withValues(alpha: 0.95)
          : cs.primary;
      children.add(
        _ViberRichText(
          text: message.text,
          baseStyle: baseStyle,
          linkColor: linkColor,
          codeBgColor: cs.surface.withValues(alpha: 0.35),
          onOpenUrl: controller.openExternalUrl,
        ),
      );
      if (message.mediaType == 0) {
        final inlineUrl = extractFirstUrl(message.text);
        if (inlineUrl != null) {
          children.add(
            Padding(
              padding: const EdgeInsets.only(top: 6),
              child: _buildSimpleLinkChip(inlineUrl, theme, cs, tr),
            ),
          );
        }
      }
    }

    // Interactive reactions chips
    if (message.reactions.isNotEmpty) {
      children.add(
        Padding(
          padding: const EdgeInsets.only(top: 6),
          child: Wrap(
            spacing: 4,
            runSpacing: 4,
            children: [
              for (final entry in message.reactions.entries)
                InkWell(
                  borderRadius: BorderRadius.circular(12),
                  onTap: () => controller.toggleReaction(message, entry.key),
                  child: Container(
                    padding: const EdgeInsets.symmetric(
                      horizontal: 7,
                      vertical: 2,
                    ),
                    decoration: BoxDecoration(
                      color: cs.surface.withValues(alpha: 0.55),
                      borderRadius: BorderRadius.circular(12),
                      border: Border.all(
                        color: cs.outlineVariant.withValues(alpha: 0.4),
                      ),
                    ),
                    child: Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        Text(entry.key, style: const TextStyle(fontSize: 13)),
                        if (entry.value.length > 1) ...[
                          const SizedBox(width: 3),
                          Text(
                            '${entry.value.length}',
                            style: theme.textTheme.labelSmall?.copyWith(
                              color: cs.onSurfaceVariant,
                              fontFeatures: const [
                                FontFeature.tabularFigures(),
                              ],
                            ),
                          ),
                        ],
                      ],
                    ),
                  ),
                ),
            ],
          ),
        ),
      );
    }

    if (children.isEmpty) {
      return const SizedBox.shrink();
    }

    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: children,
    );
  }

  (String, String)? _extractQuote(Map<String, dynamic>? info) {
    if (info == null) return null;
    final q = info['quotedMessage'] ?? info['QuotedMessage'] ?? info['reply'];
    if (q is Map<String, dynamic>) {
      final sender =
          (q['senderName'] ?? q['SenderName'] ?? q['sender'] ?? '').toString().trim();
      final text = (q['text'] ?? q['Text'] ?? q['body'] ?? '').toString().trim();
      if (text.isNotEmpty) return (sender, text);
    }
    return null;
  }

  (String, List<(String text, int votes, bool voted)>)? _extractPoll(
    Map<String, dynamic>? info,
  ) {
    if (info == null) return null;
    final poll = info['poll'] ?? info['Poll'] ?? info['survey'];
    final myKey = controller.account.phone.isNotEmpty
        ? controller.account.phone
        : 'You';
    if (poll is Map<String, dynamic>) {
      final q = (poll['question'] ??
              poll['Question'] ??
              poll['title'] ??
              poll['Title'] ??
              info['quiz_text'] ??
              '')
          .toString()
          .trim();
      final optsRaw = poll['options'] ?? poll['Options'];
      final opts = <(String, int, bool)>[];
      if (optsRaw is List) {
        for (final item in optsRaw) {
          if (item is String && item.trim().isNotEmpty) {
            opts.add((item.trim(), 0, false));
          } else if (item is Map) {
            final t = (item['text'] ??
                    item['Text'] ??
                    item['title'] ??
                    item['name'] ??
                    '')
                .toString()
                .trim();
            final votes = (item['votes'] as num?)?.toInt() ??
                (item['count'] as num?)?.toInt() ??
                0;
            final voters = item['voters'];
            final voted = voters is List &&
                (voters.contains(myKey) || voters.contains('You'));
            if (t.isNotEmpty) opts.add((t, votes, voted));
          }
        }
      }
      if (q.isNotEmpty || opts.isNotEmpty) {
        return (q, opts);
      }
    }
    final quiz = info['quiz_text']?.toString().trim() ?? '';
    if (quiz.isNotEmpty) {
      return (quiz, const []);
    }
    return null;
  }

  Widget _buildCompactFallbackChip({
    required IconData icon,
    required String label,
    required ThemeData theme,
    required ColorScheme cs,
    String? hint,
    VoidCallback? onTap,
  }) {
    final content = Padding(
      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 7),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Icon(icon, size: 17, color: onTap != null ? cs.primary : cs.onSurfaceVariant),
          const SizedBox(width: 8),
          Flexible(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              mainAxisSize: MainAxisSize.min,
              children: [
                Text(
                  label,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: theme.textTheme.bodySmall?.copyWith(
                    color: cs.onSurface,
                    fontWeight: FontWeight.w500,
                  ),
                ),
                if (hint != null && hint.isNotEmpty)
                  Text(
                    hint,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: theme.textTheme.labelSmall?.copyWith(
                      color: onTap != null ? cs.primary : cs.onSurfaceVariant,
                    ),
                  ),
              ],
            ),
          ),
        ],
      ),
    );
    return Padding(
      padding: const EdgeInsets.only(bottom: 4),
      child: Container(
        decoration: BoxDecoration(
          color: cs.surface.withValues(alpha: 0.35),
          borderRadius: BorderRadius.circular(10),
        ),
        child: onTap != null
            ? InkWell(
                borderRadius: BorderRadius.circular(10),
                onTap: onTap,
                child: content,
              )
            : content,
      ),
    );
  }

  Widget _buildQuoteBar(
    String sender,
    String text,
    ThemeData theme,
    ColorScheme cs,
  ) {
    final isOut = message.isOutgoing;
    final bg = isOut
        ? Colors.black.withValues(alpha: 0.22)
        : const Color(0xFF18181D);
    final accent = isOut ? Colors.white.withValues(alpha: 0.85) : cs.primary;
    return Container(
      margin: const EdgeInsets.only(bottom: 7),
      padding: const EdgeInsets.fromLTRB(10, 6, 10, 6),
      decoration: BoxDecoration(
        color: bg,
        border: Border(left: BorderSide(color: accent, width: 3)),
        borderRadius: BorderRadius.circular(6),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          if (sender.isNotEmpty)
            Text(
              sender,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: theme.textTheme.labelSmall?.copyWith(
                color: isOut ? Colors.white : Colors.white.withValues(alpha: 0.92),
                fontWeight: FontWeight.w600,
              ),
            ),
          Text(
            text,
            maxLines: 3,
            overflow: TextOverflow.ellipsis,
            style: theme.textTheme.bodySmall?.copyWith(
              color: isOut
                  ? Colors.white.withValues(alpha: 0.82)
                  : cs.onSurfaceVariant,
              height: 1.3,
            ),
          ),
        ],
      ),
    );
  }

  Widget _buildPhotoOrGifCard(
    ThemeData theme,
    ColorScheme cs,
    AppStrings tr, {
    required bool hasLocal,
    required bool hasThumb,
    required bool isDownloading,
    required bool isFailed,
    String? badge,
  }) {
    final previewPath =
        hasLocal ? message.mediaPath : (hasThumb ? message.thumbPath : '');
    if (previewPath.isNotEmpty) {
      final overlayTime = mediaTimestampOverlay;
      return Padding(
        padding: EdgeInsets.only(bottom: overlayTime != null ? 0 : 6),
        child: MouseRegion(
          cursor: SystemMouseCursors.click,
          child: GestureDetector(
            onTap: () => onOpenImage(previewPath),
            child: Stack(
              children: [
                ClipRRect(
                  borderRadius: BorderRadius.circular(overlayTime != null ? 13 : 12),
                  child: ConstrainedBox(
                    constraints: const BoxConstraints(
                      maxWidth: 300,
                      maxHeight: 340,
                    ),
                    child: Image.file(
                      File(previewPath),
                      cacheWidth: 600,
                      gaplessPlayback: true,
                      filterQuality: FilterQuality.medium,
                      fit: BoxFit.cover,
                      errorBuilder: (_, _, _) => const SizedBox(),
                    ),
                  ),
                ),
                if (badge != null)
                  Positioned(
                    top: 8,
                    left: 8,
                    child: Container(
                      padding: const EdgeInsets.symmetric(
                        horizontal: 8,
                        vertical: 3,
                      ),
                      decoration: BoxDecoration(
                        color: Colors.black54,
                        borderRadius: BorderRadius.circular(6),
                      ),
                      child: Text(
                        badge,
                        style: theme.textTheme.labelSmall?.copyWith(
                          color: Colors.white,
                          fontWeight: FontWeight.w600,
                        ),
                      ),
                    ),
                  ),
                if (overlayTime != null)
                  Positioned(
                    right: 8,
                    bottom: 8,
                    child: Container(
                      padding: const EdgeInsets.symmetric(
                        horizontal: 7,
                        vertical: 3,
                      ),
                      decoration: BoxDecoration(
                        color: Colors.black.withValues(alpha: 0.56),
                        borderRadius: BorderRadius.circular(10),
                      ),
                      child: overlayTime,
                    ),
                  ),
                if (!hasLocal && isDownloading)
                  Positioned(
                    left: 8,
                    bottom: 8,
                    child: Container(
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
                  ),
              ],
            ),
          ),
        ),
      );
    }

    if (isFailed && !isDownloading) {
      return _buildCompactFallbackChip(
        icon: Icons.image_not_supported_rounded,
        label: badge ?? tr.mediaExpiredLabel,
        hint: badge != null ? tr.mediaExpiredLabel : null,
        theme: theme,
        cs: cs,
      );
    }

    return Padding(
      padding: const EdgeInsets.only(bottom: 4),
      child: InkWell(
        borderRadius: BorderRadius.circular(12),
        onTap: message.downloadId.isNotEmpty
            ? () => controller.requestMediaDownload(message)
            : null,
        child: Container(
          width: 224,
          padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
          decoration: BoxDecoration(
            color: cs.surface.withValues(alpha: 0.45),
            borderRadius: BorderRadius.circular(12),
          ),
          child: Row(
            children: [
              Icon(
                message.mediaType == 6
                    ? Icons.gif_box_rounded
                    : (message.mediaType == 11
                        ? Icons.lock_clock_rounded
                        : Icons.photo_rounded),
                color: cs.primary,
                size: 22,
              ),
              const SizedBox(width: 10),
              Expanded(
                child: Text(
                  isDownloading
                      ? tr.downloadingMediaLabel
                      : (badge ?? tr.downloadMediaLabel),
                  style: theme.textTheme.bodySmall,
                ),
              ),
              if (isDownloading)
                const SizedBox(
                  width: 14,
                  height: 14,
                  child: CircularProgressIndicator(strokeWidth: 2),
                )
              else if (message.downloadId.isNotEmpty)
                Icon(Icons.download_rounded, size: 18, color: cs.primary),
            ],
          ),
        ),
      ),
    );
  }

  Widget _buildVideoCard(
    ThemeData theme,
    ColorScheme cs,
    AppStrings tr, {
    required bool hasLocal,
    required bool hasThumb,
    required bool isDownloading,
    required bool isFailed,
  }) {
    final dur = formatDuration(message.duration);
    if (!hasLocal && !hasThumb && isFailed && !isDownloading) {
      return _buildCompactFallbackChip(
        icon: Icons.videocam_off_rounded,
        label: dur.isNotEmpty ? '${tr.videoLabel} · $dur' : tr.videoLabel,
        hint: tr.mediaExpiredLabel,
        theme: theme,
        cs: cs,
      );
    }
    return Padding(
      padding: const EdgeInsets.only(bottom: 6),
      child: MouseRegion(
        cursor: SystemMouseCursors.click,
        child: GestureDetector(
          onTap: () {
            if (hasLocal) {
              controller.openLocalFile(message.mediaPath);
            } else if (message.downloadId.isNotEmpty) {
              controller.requestMediaDownload(message);
            }
          },
          child: ClipRRect(
            borderRadius: BorderRadius.circular(12),
            child: SizedBox(
              width: 264,
              height: hasThumb ? 160 : 72,
              child: Stack(
                fit: StackFit.expand,
                children: [
                  if (hasThumb)
                    Image.file(
                      File(message.thumbPath),
                      cacheWidth: 520,
                      gaplessPlayback: true,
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
                          width: 44,
                          height: 44,
                          decoration: const BoxDecoration(
                            color: Colors.black54,
                            shape: BoxShape.circle,
                          ),
                          child: isDownloading && !hasLocal
                              ? const Padding(
                                  padding: EdgeInsets.all(11),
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
                          const SizedBox(width: 12),
                          Column(
                            mainAxisSize: MainAxisSize.min,
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Text(
                                dur.isNotEmpty
                                    ? '${tr.videoLabel} · $dur'
                                    : tr.videoLabel,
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
                  if (hasThumb && dur.isNotEmpty)
                    Positioned(
                      left: 8,
                      bottom: 8,
                      child: Container(
                        padding: const EdgeInsets.symmetric(
                          horizontal: 6,
                          vertical: 2,
                        ),
                        decoration: BoxDecoration(
                          color: Colors.black54,
                          borderRadius: BorderRadius.circular(6),
                        ),
                        child: Text(
                          dur,
                          style: theme.textTheme.labelSmall?.copyWith(
                            color: Colors.white,
                            fontFeatures: const [FontFeature.tabularFigures()],
                          ),
                        ),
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

  Widget _buildVideoNoteCard(
    ThemeData theme,
    ColorScheme cs,
    AppStrings tr, {
    required bool hasLocal,
    required bool hasThumb,
    required bool isDownloading,
    required bool isFailed,
  }) {
    final dur = formatDuration(message.duration);
    if (!hasLocal && !hasThumb && isFailed && !isDownloading) {
      return _buildCompactFallbackChip(
        icon: Icons.videocam_off_rounded,
        label: dur.isNotEmpty ? '${tr.videoNoteLabel} · $dur' : tr.videoNoteLabel,
        hint: tr.mediaExpiredLabel,
        theme: theme,
        cs: cs,
      );
    }
    return Padding(
      padding: const EdgeInsets.only(bottom: 6),
      child: MouseRegion(
        cursor: SystemMouseCursors.click,
        child: GestureDetector(
          onTap: () {
            if (hasLocal) {
              controller.openLocalFile(message.mediaPath);
            } else if (message.downloadId.isNotEmpty) {
              controller.requestMediaDownload(message);
            }
          },
          child: SizedBox(
            width: 168,
            height: 168,
            child: Stack(
              alignment: Alignment.center,
              children: [
                ClipOval(
                  child: SizedBox(
                    width: 168,
                    height: 168,
                    child: hasThumb
                        ? Image.file(File(message.thumbPath), fit: BoxFit.cover)
                        : Container(
                            color: cs.surface.withValues(alpha: 0.55),
                            child: Icon(
                              Icons.videocam_rounded,
                              size: 40,
                              color: cs.onSurfaceVariant,
                            ),
                          ),
                  ),
                ),
                Container(
                  width: 44,
                  height: 44,
                  decoration: const BoxDecoration(
                    color: Colors.black54,
                    shape: BoxShape.circle,
                  ),
                  child: isDownloading && !hasLocal
                      ? const Padding(
                          padding: EdgeInsets.all(11),
                          child: CircularProgressIndicator(
                            strokeWidth: 2,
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
                Positioned(
                  bottom: 8,
                  child: Container(
                    padding:
                        const EdgeInsets.symmetric(horizontal: 8, vertical: 2),
                    decoration: BoxDecoration(
                      color: Colors.black54,
                      borderRadius: BorderRadius.circular(10),
                    ),
                    child: Text(
                      dur.isNotEmpty ? dur : tr.videoNoteLabel,
                      style: theme.textTheme.labelSmall?.copyWith(
                        color: Colors.white,
                        fontFeatures: const [FontFeature.tabularFigures()],
                      ),
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }

  Widget _buildVoiceCard(
    ThemeData theme,
    ColorScheme cs,
    AppStrings tr, {
    required bool hasLocal,
    required bool isDownloading,
    required bool isFailed,
  }) {
    final dur = formatDuration(message.duration);
    if (!hasLocal && isFailed && !isDownloading) {
      return _buildCompactFallbackChip(
        icon: Icons.mic_off_rounded,
        label: dur.isNotEmpty ? '${tr.voiceLabel} · $dur' : tr.voiceLabel,
        hint: tr.mediaExpiredLabel,
        theme: theme,
        cs: cs,
      );
    }
    final player = InlineAudioPlayer.instance;
    final durSecs = message.duration > 10000
        ? (message.duration / 1000).round()
        : message.duration;
    return ListenableBuilder(
      listenable: player,
      builder: (context, _) {
        final playing = hasLocal && player.isPlaying(message.mediaPath);
        final progress = hasLocal ? player.progressFor(message.mediaPath) : 0.0;
        final elapsedStr =
            playing ? formatDuration(player.elapsedSecondsFor(message.mediaPath)) : '';
        const bars = [8, 14, 10, 18, 12, 16, 8, 14, 18, 10, 14, 8];
        return Padding(
          padding: const EdgeInsets.only(bottom: 4),
          child: InkWell(
            borderRadius: BorderRadius.circular(12),
            onTap: () {
              if (hasLocal) {
                player.togglePlay(message.mediaPath, durationSeconds: durSecs);
              } else if (message.downloadId.isNotEmpty) {
                controller.requestMediaDownload(message);
              }
            },
            child: Container(
              width: 236,
              padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
              decoration: BoxDecoration(
                color: cs.surface.withValues(alpha: 0.4),
                borderRadius: BorderRadius.circular(12),
              ),
              child: Row(
                children: [
                  Container(
                    width: 34,
                    height: 34,
                    decoration: BoxDecoration(
                      color: cs.primary,
                      shape: BoxShape.circle,
                    ),
                    child: isDownloading && !hasLocal
                        ? Padding(
                            padding: const EdgeInsets.all(8),
                            child: CircularProgressIndicator(
                              strokeWidth: 2,
                              color: cs.onPrimary,
                            ),
                          )
                        : Icon(
                            playing
                                ? Icons.stop_rounded
                                : (hasLocal
                                    ? Icons.play_arrow_rounded
                                    : Icons.mic_rounded),
                            color: cs.onPrimary,
                            size: 20,
                          ),
                  ),
                  const SizedBox(width: 10),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Row(
                          children: [
                            for (var i = 0; i < bars.length; i++)
                              Container(
                                width: 3,
                                height: bars[i].toDouble(),
                                margin: const EdgeInsets.only(right: 3),
                                decoration: BoxDecoration(
                                  color: playing && (i / bars.length) <= progress
                                      ? cs.primary
                                      : cs.primary.withValues(alpha: 0.35),
                                  borderRadius: BorderRadius.circular(2),
                                ),
                              ),
                          ],
                        ),
                        const SizedBox(height: 4),
                        Text(
                          playing && elapsedStr.isNotEmpty
                              ? (dur.isNotEmpty ? '$elapsedStr / $dur' : elapsedStr)
                              : (dur.isNotEmpty
                                  ? '${tr.voiceLabel} · $dur'
                                  : tr.voiceLabel),
                          style: theme.textTheme.labelSmall?.copyWith(
                            color: cs.onSurfaceVariant,
                            fontFeatures: const [FontFeature.tabularFigures()],
                          ),
                        ),
                      ],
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

  Widget _buildCustomStickerCard(
    String url,
    ThemeData theme,
    ColorScheme cs,
    AppStrings tr,
    Map<String, dynamic>? info,
  ) {
    final rawW = (info?['ThumbnailWidth'] ?? info?['Width'] ?? info?['width']);
    final rawH =
        (info?['ThumbnailHeight'] ?? info?['Height'] ?? info?['height']);
    final srcW = rawW is num ? rawW.toDouble() : double.tryParse('$rawW') ?? 0;
    final srcH = rawH is num ? rawH.toDouble() : double.tryParse('$rawH') ?? 0;
    const maxDim = 176.0;
    double w = 160.0;
    double h = 160.0;
    if (srcW > 0 && srcH > 0) {
      final scale = maxDim / (srcW > srcH ? srcW : srcH);
      w = (srcW * scale).clamp(72.0, maxDim);
      h = (srcH * scale).clamp(72.0, maxDim);
    }

    return Padding(
      padding: const EdgeInsets.only(bottom: 4),
      child: MouseRegion(
        cursor: SystemMouseCursors.click,
        child: GestureDetector(
          onTap: () => onOpenImage(url),
          child: ClipRRect(
            borderRadius: BorderRadius.circular(12),
            child: Image.network(
              url,
              width: w,
              height: h,
              fit: BoxFit.contain,
              cacheWidth: 360,
              loadingBuilder: (context, child, loadingProgress) {
                if (loadingProgress == null) return child;
                return Container(
                  width: w,
                  height: h,
                  decoration: BoxDecoration(
                    color: cs.surface.withValues(alpha: 0.25),
                    borderRadius: BorderRadius.circular(12),
                  ),
                  child: const Center(
                    child: SizedBox(
                      width: 22,
                      height: 22,
                      child: CircularProgressIndicator(strokeWidth: 2),
                    ),
                  ),
                );
              },
              errorBuilder: (_, _, _) => _buildCompactFallbackChip(
                icon: Icons.sticky_note_2_outlined,
                label: tr.stickerLabel,
                hint: tr.openLinkLabel,
                onTap: () => controller.openExternalUrl(url),
                theme: theme,
                cs: cs,
              ),
            ),
          ),
        ),
      ),
    );
  }

  Widget _buildStickerCard(
    ThemeData theme,
    ColorScheme cs,
    AppStrings tr,
    Map<String, dynamic>? info, {
    required bool hasLocal,
    required bool hasThumb,
  }) {
    final path =
        hasLocal ? message.mediaPath : (hasThumb ? message.thumbPath : '');
    if (path.isNotEmpty) {
      return Padding(
        padding: const EdgeInsets.only(bottom: 4),
        child: Image.file(
          File(path),
          width: 148,
          height: 148,
          fit: BoxFit.contain,
          errorBuilder: (_, _, _) => const SizedBox(),
        ),
      );
    }
    final stickerUrl = (info?['stickerUrl'] ?? info?['StickerUrl'] ?? '').toString().trim();
    if (stickerUrl.startsWith('http://') || stickerUrl.startsWith('https://')) {
      return Padding(
        padding: const EdgeInsets.only(bottom: 4),
        child: Image.network(
          stickerUrl,
          width: 148,
          height: 148,
          fit: BoxFit.contain,
          errorBuilder: (_, _, _) => const SizedBox(),
        ),
      );
    }
    return Container(
      margin: const EdgeInsets.only(bottom: 4),
      padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
      decoration: BoxDecoration(
        color: cs.surface.withValues(alpha: 0.4),
        borderRadius: BorderRadius.circular(12),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Icon(Icons.sticky_note_2_rounded, size: 20, color: cs.primary),
          const SizedBox(width: 8),
          Text(
            message.downloadId.isNotEmpty
                ? '${tr.stickerLabel} #${message.downloadId}'
                : tr.stickerLabel,
            style: theme.textTheme.bodySmall,
          ),
        ],
      ),
    );
  }

  Widget _buildLocationOrEventCard(
    ThemeData theme,
    ColorScheme cs,
    AppStrings tr,
    Map<String, dynamic>? info,
  ) {
    // Check if MsgInfo carries a Poll inside media_type == 5
    final poll = _extractPoll(info);
    if (poll != null) {
      return _buildPollCard(poll.$1, poll.$2, theme, cs, tr);
    }
    final lat = _scaleCoord(message.lat);
    final lon = _scaleCoord(message.lon);
    final hasCoords = lat.abs() > 0.0001 || lon.abs() > 0.0001;
    final address = (info?['Address'] ??
            info?['address'] ??
            info?['Title'] ??
            info?['title'] ??
            info?['Text'] ??
            info?['text'] ??
            '')
        .toString()
        .trim();

    if (!hasCoords) {
      if (address.isNotEmpty) {
        return _buildCompactFallbackChip(
          icon: Icons.location_on_rounded,
          label: address,
          theme: theme,
          cs: cs,
        );
      }
      return _buildCompactFallbackChip(
        icon: Icons.location_on_rounded,
        label: tr.locationLabel,
        hint: controller.needsMetadataResync ? tr.syncToLoadDetails : null,
        onTap: controller.needsMetadataResync
            ? controller.startHistorySync
            : null,
        theme: theme,
        cs: cs,
      );
    }

    return Padding(
      padding: const EdgeInsets.only(bottom: 4),
      child: InkWell(
        borderRadius: BorderRadius.circular(12),
        onTap: () => controller.openMapLocation(lat, lon),
        child: Container(
          width: 248,
          padding: const EdgeInsets.all(12),
          decoration: BoxDecoration(
            color: cs.surface.withValues(alpha: 0.45),
            borderRadius: BorderRadius.circular(12),
            border: Border.all(
              color: cs.outlineVariant.withValues(alpha: 0.35),
            ),
          ),
          child: Row(
            children: [
              Container(
                width: 40,
                height: 40,
                decoration: BoxDecoration(
                  color: cs.primaryContainer,
                  borderRadius: BorderRadius.circular(10),
                ),
                child: Icon(
                  Icons.location_on_rounded,
                  color: cs.onPrimaryContainer,
                  size: 22,
                ),
              ),
              const SizedBox(width: 10),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      address.isNotEmpty ? address : tr.locationLabel,
                      maxLines: 2,
                      overflow: TextOverflow.ellipsis,
                      style: theme.textTheme.titleSmall,
                    ),
                    const SizedBox(height: 2),
                    Text(
                      '${lat.toStringAsFixed(4)}, ${lon.toStringAsFixed(4)} · ${tr.openMapLabel}',
                      style: theme.textTheme.labelSmall?.copyWith(
                        color: cs.primary,
                        fontFeatures: const [FontFeature.tabularFigures()],
                      ),
                    ),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }

  Widget _buildPollCard(
    String question,
    List<(String text, int votes, bool voted)> options,
    ThemeData theme,
    ColorScheme cs,
    AppStrings tr,
  ) {
    final totalVotes = options.fold<int>(0, (acc, o) => acc + o.$2);
    return Container(
      width: 288,
      margin: const EdgeInsets.only(bottom: 6),
      padding: const EdgeInsets.all(12),
      decoration: BoxDecoration(
        color: cs.surface.withValues(alpha: 0.45),
        borderRadius: BorderRadius.circular(12),
        border: Border.all(color: cs.outlineVariant.withValues(alpha: 0.35)),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Icon(Icons.poll_rounded, size: 16, color: cs.primary),
              const SizedBox(width: 6),
              Text(
                tr.pollLabel,
                style: theme.textTheme.labelSmall?.copyWith(
                  color: cs.primary,
                  fontWeight: FontWeight.w600,
                ),
              ),
              if (totalVotes > 0) ...[
                const Spacer(),
                Text(
                  tr.pollVotesCount(totalVotes),
                  style: theme.textTheme.labelSmall?.copyWith(
                    color: cs.onSurfaceVariant,
                    fontFeatures: const [FontFeature.tabularFigures()],
                  ),
                ),
              ],
            ],
          ),
          if (question.isNotEmpty) ...[
            const SizedBox(height: 6),
            Text(question, style: theme.textTheme.titleSmall),
          ],
          for (var i = 0; i < options.length && i < 6; i++)
            Padding(
              padding: const EdgeInsets.only(top: 6),
              child: InkWell(
                borderRadius: BorderRadius.circular(8),
                onTap: () => controller.votePoll(message, i),
                child: Container(
                  width: double.infinity,
                  padding: const EdgeInsets.symmetric(
                    horizontal: 10,
                    vertical: 7,
                  ),
                  decoration: BoxDecoration(
                    color: options[i].$3
                        ? cs.primaryContainer.withValues(alpha: 0.75)
                        : cs.surfaceContainerHighest.withValues(alpha: 0.6),
                    borderRadius: BorderRadius.circular(8),
                    border: options[i].$3
                        ? Border.all(color: cs.primary.withValues(alpha: 0.6))
                        : null,
                  ),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Row(
                        children: [
                          Icon(
                            options[i].$3
                                ? Icons.check_circle_rounded
                                : Icons.radio_button_unchecked_rounded,
                            size: 15,
                            color: options[i].$3
                                ? cs.primary
                                : cs.onSurfaceVariant,
                          ),
                          const SizedBox(width: 8),
                          Expanded(
                            child: Text(
                              options[i].$1,
                              style: theme.textTheme.bodySmall?.copyWith(
                                fontWeight: options[i].$3
                                    ? FontWeight.w600
                                    : FontWeight.normal,
                              ),
                            ),
                          ),
                          if (totalVotes > 0) ...[
                            const SizedBox(width: 6),
                            Text(
                              '${((options[i].$2 * 100) / totalVotes).round()}%',
                              style: theme.textTheme.labelSmall?.copyWith(
                                color: cs.onSurfaceVariant,
                                fontFeatures: const [
                                  FontFeature.tabularFigures(),
                                ],
                              ),
                            ),
                          ],
                        ],
                      ),
                      if (totalVotes > 0) ...[
                        const SizedBox(height: 4),
                        ClipRRect(
                          borderRadius: BorderRadius.circular(3),
                          child: LinearProgressIndicator(
                            minHeight: 3,
                            value: options[i].$2 / totalVotes,
                          ),
                        ),
                      ],
                    ],
                  ),
                ),
              ),
            ),
        ],
      ),
    );
  }

  Widget? _buildRichMediaCard(
    ThemeData theme,
    ColorScheme cs,
    AppStrings tr,
    Map<String, dynamic>? info,
  ) {
    if (info == null) return null;
    final paData = info['pa_message_data'] ?? info['PAInfo'] ?? info['pa_info'];
    final paMap = paData is Map ? paData : null;
    final title = (info['Title'] ??
            info['title'] ??
            info['communityName'] ??
            paMap?['Title'] ??
            '')
        .toString()
        .trim();
    final desc = (info['Description'] ??
            info['description'] ??
            info['descr'] ??
            info['Text'] ??
            info['text'] ??
            paMap?['text'] ??
            '')
        .toString()
        .trim();
    final url = (info['URL'] ??
            info['Url'] ??
            info['url'] ??
            info['ActionBody'] ??
            info['inviteLink'] ??
            info['generalInviteLink'] ??
            extractFirstUrl(message.text) ??
            '')
        .toString()
        .trim();

    final buttons = <(String, String)>[];
    final rm = info['RichMedia'] ?? info['rich_media'];
    if (rm is Map && rm['Buttons'] is List) {
      for (final b in (rm['Buttons'] as List)) {
        if (b is Map) {
          final bt = (b['Text'] ?? b['text'] ?? '').toString().trim();
          final bu = (b['ActionBody'] ?? b['action_body'] ?? '').toString().trim();
          if (bt.isNotEmpty) buttons.add((bt, bu));
        }
      }
    }

    final thumbUrl = (info['ThumbnailURL'] ??
            info['thumbnailUrl'] ??
            info['thumbnail_url'] ??
            '')
        .toString()
        .trim();
    final hasThumbUrl =
        thumbUrl.startsWith('http://') || thumbUrl.startsWith('https://');

    if (title.isEmpty && desc.isEmpty && url.isEmpty && buttons.isEmpty) {
      return null;
    }

    return Container(
      width: 280,
      margin: const EdgeInsets.only(bottom: 6),
      padding: const EdgeInsets.all(12),
      decoration: BoxDecoration(
        color: cs.surface.withValues(alpha: 0.45),
        borderRadius: BorderRadius.circular(12),
        border: Border.all(color: cs.outlineVariant.withValues(alpha: 0.35)),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          if (hasThumbUrl)
            Image.network(
              thumbUrl,
              width: double.infinity,
              height: 140,
              fit: BoxFit.cover,
              cacheWidth: 560,
              frameBuilder: (_, child, frame, wasSync) {
                if (wasSync || frame != null) {
                  return Padding(
                    padding: const EdgeInsets.only(bottom: 8),
                    child: ClipRRect(
                      borderRadius: BorderRadius.circular(8),
                      child: child,
                    ),
                  );
                }
                return const SizedBox.shrink();
              },
              errorBuilder: (_, _, _) => const SizedBox.shrink(),
            ),
          if (title.isNotEmpty)
            Text(
              title,
              maxLines: 2,
              overflow: TextOverflow.ellipsis,
              style: theme.textTheme.titleSmall,
            ),
          if (desc.isNotEmpty && desc != title && desc != url) ...[
            const SizedBox(height: 4),
            Text(
              desc,
              maxLines: 3,
              overflow: TextOverflow.ellipsis,
              style: theme.textTheme.bodySmall?.copyWith(
                color: cs.onSurfaceVariant,
              ),
            ),
          ],
          if (url.startsWith('http://') || url.startsWith('https://')) ...[
            const SizedBox(height: 8),
            _buildSimpleLinkChip(url, theme, cs, tr),
          ],
          for (final btn in buttons.take(3))
            Padding(
              padding: const EdgeInsets.only(top: 6),
              child: OutlinedButton(
                onPressed: () {
                  if (btn.$2.startsWith('http://') ||
                      btn.$2.startsWith('https://')) {
                    controller.openExternalUrl(btn.$2);
                  } else if (btn.$2.isNotEmpty) {
                    controller.sendBotAction(message.chatId, {
                      'ActionType': 'reply',
                      'ActionBody': btn.$2,
                      'Text': btn.$1,
                    });
                  }
                },
                style: OutlinedButton.styleFrom(
                  minimumSize: const Size(double.infinity, 34),
                  padding: const EdgeInsets.symmetric(horizontal: 10),
                ),
                child: Text(
                  btn.$1,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                ),
              ),
            ),
        ],
      ),
    );
  }

  Widget _buildSimpleLinkChip(
    String url,
    ThemeData theme,
    ColorScheme cs,
    AppStrings tr,
  ) {
    final host = Uri.tryParse(url)?.host ?? url;
    return InkWell(
      borderRadius: BorderRadius.circular(8),
      onTap: () => controller.openExternalUrl(url),
      child: Container(
        padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 6),
        decoration: BoxDecoration(
          color: cs.primary.withValues(alpha: 0.12),
          borderRadius: BorderRadius.circular(8),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(Icons.link_rounded, size: 16, color: cs.primary),
            const SizedBox(width: 6),
            Flexible(
              child: Text(
                host.isNotEmpty ? host : tr.openLinkLabel,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: theme.textTheme.labelMedium?.copyWith(color: cs.primary),
              ),
            ),
            const SizedBox(width: 4),
            Icon(Icons.open_in_new_rounded, size: 13, color: cs.primary),
          ],
        ),
      ),
    );
  }

  Widget _buildContactCard(
    ThemeData theme,
    ColorScheme cs,
    AppStrings tr,
    Map<String, dynamic>? info,
  ) {
    final name = (info?['Name'] ??
            info?['ContactName'] ??
            info?['name'] ??
            (isSyntheticPlaceholder(message) ? '' : message.text))
        .toString()
        .trim();
    final phone =
        (info?['PhoneNumber'] ?? info?['phone'] ?? info?['Number'] ?? '')
            .toString()
            .trim();
    final display = name.isNotEmpty
        ? name
        : (!controller.hideOthersPhones && phone.isNotEmpty
            ? phone
            : tr.contactCardLabel);

    return Container(
      width: 248,
      margin: const EdgeInsets.only(bottom: 4),
      padding: const EdgeInsets.all(12),
      decoration: BoxDecoration(
        color: cs.surface.withValues(alpha: 0.45),
        borderRadius: BorderRadius.circular(12),
        border: Border.all(color: cs.outlineVariant.withValues(alpha: 0.35)),
      ),
      child: Row(
        children: [
          CircleAvatar(
            radius: 20,
            backgroundColor: cs.primaryContainer,
            foregroundColor: cs.onPrimaryContainer,
            child: const Icon(Icons.person_rounded, size: 20),
          ),
          const SizedBox(width: 10),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  display,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: theme.textTheme.titleSmall,
                ),
                if (!controller.hideOthersPhones &&
                    phone.isNotEmpty &&
                    phone != display)
                  Text(
                    phone,
                    style: theme.textTheme.labelSmall?.copyWith(
                      color: cs.onSurfaceVariant,
                      fontFeatures: const [FontFeature.tabularFigures()],
                    ),
                  ),
              ],
            ),
          ),
          if (phone.isNotEmpty)
            IconButton(
              tooltip: tr.writeMessage,
              onPressed: () => onOpenContact(phone),
              icon: Icon(Icons.chat_rounded, size: 18, color: cs.primary),
            ),
        ],
      ),
    );
  }

  Widget _buildFileCard(
    ThemeData theme,
    ColorScheme cs,
    AppStrings tr,
    Map<String, dynamic>? info, {
    required bool hasLocal,
    required bool isDownloading,
    required bool isFailed,
  }) {
    final fiRaw = info?['fileInfo'] ?? info?['FileInfo'];
    final fi = fiRaw is Map ? fiRaw : null;
    final sizeRaw = fi?['FileSize'] ??
        fi?['fileSize'] ??
        info?['FileSize'] ??
        info?['fileSize'] ??
        info?['ContentLength'];
    int? diskBytes;
    if (hasLocal) {
      try {
        diskBytes = File(message.mediaPath).lengthSync();
      } catch (_) {}
    }
    final sizeStr = sizeRaw is num
        ? formatFileSize(sizeRaw)
        : (diskBytes != null ? formatFileSize(diskBytes) : '');
    final extracted = extractFileName(message);
    final fileName = extracted.isNotEmpty ? extracted : tr.fileLabel;
    final extFromInfo =
        (fi?['FileExt'] ?? fi?['fileExt'] ?? info?['FileExt'] ?? info?['fileExt'] ?? '')
            .toString()
            .replaceFirst('.', '')
            .toLowerCase();
    final ext = extFromInfo.isNotEmpty
        ? extFromInfo
        : (fileName.contains('.') ? fileName.split('.').last.toLowerCase() : '');
    final icon = switch (ext) {
      'pdf' => Icons.picture_as_pdf_rounded,
      'zip' || 'rar' || '7z' => Icons.folder_zip_rounded,
      'doc' || 'docx' || 'txt' => Icons.description_rounded,
      'xls' || 'xlsx' || 'csv' => Icons.table_chart_rounded,
      'mp3' || 'wav' || 'm4a' || 'ogg' => Icons.audio_file_rounded,
      _ => Icons.insert_drive_file_rounded,
    };

    final statusText = hasLocal
        ? tr.openMediaLabel
        : isDownloading
            ? tr.downloadingMediaLabel
            : isFailed
                ? tr.mediaExpiredLabel
                : tr.downloadMediaLabel;

    return Padding(
      padding: const EdgeInsets.only(bottom: 4),
      child: InkWell(
        borderRadius: BorderRadius.circular(12),
        onTap: () {
          if (hasLocal) {
            controller.openLocalFile(message.mediaPath);
          } else if (message.downloadId.isNotEmpty) {
            controller.requestMediaDownload(message);
          }
        },
        child: Container(
          width: 256,
          padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
          decoration: BoxDecoration(
            color: cs.surface.withValues(alpha: 0.45),
            borderRadius: BorderRadius.circular(12),
          ),
          child: Row(
            children: [
              Container(
                width: 38,
                height: 38,
                decoration: BoxDecoration(
                  color: cs.primaryContainer,
                  borderRadius: BorderRadius.circular(10),
                ),
                child: Icon(icon, color: cs.onPrimaryContainer, size: 20),
              ),
              const SizedBox(width: 10),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      fileName,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: theme.textTheme.bodySmall?.copyWith(
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                    Text(
                      sizeStr.isNotEmpty ? '$sizeStr · $statusText' : statusText,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: theme.textTheme.labelSmall?.copyWith(
                        color: cs.onSurfaceVariant,
                      ),
                    ),
                  ],
                ),
              ),
              const SizedBox(width: 8),
              if (isDownloading && !hasLocal)
                const SizedBox(
                  width: 16,
                  height: 16,
                  child: CircularProgressIndicator(strokeWidth: 2),
                )
              else
                Icon(
                  hasLocal
                      ? Icons.open_in_new_rounded
                      : (isFailed
                          ? Icons.refresh_rounded
                          : Icons.download_rounded),
                  size: 18,
                  color: isFailed ? cs.onSurfaceVariant : cs.primary,
                ),
            ],
          ),
        ),
      ),
    );
  }

  static String? _extractActionUrl(Object? actionRaw) {
    if (actionRaw is String) {
      final s = actionRaw.trim();
      if (s.startsWith('http://') || s.startsWith('https://')) return s;
      if (s.startsWith('{')) {
        try {
          return _extractActionUrl(jsonDecode(s));
        } catch (_) {
          return null;
        }
      }
      return null;
    }
    if (actionRaw is Map) {
      final params = actionRaw['parameters'] ?? actionRaw['Parameters'];
      if (params is Map) {
        final u = (params['url'] ?? params['URL'] ?? params['Url'] ?? '')
            .toString()
            .trim();
        if (u.startsWith('http://') || u.startsWith('https://')) return u;
      }
      final u = (actionRaw['url'] ?? actionRaw['URL'] ?? actionRaw['ActionBody'] ?? '')
          .toString()
          .trim();
      if (u.startsWith('http://') || u.startsWith('https://')) return u;
    }
    return null;
  }

  List<Widget> _buildFormattedBlocks(
    List<Map<String, dynamic>> blocks,
    ThemeData theme,
    ColorScheme cs,
    ViberColors viber,
    AppStrings tr,
  ) {
    final out = <Widget>[];
    final baseStyle = (theme.textTheme.bodyMedium ?? const TextStyle()).copyWith(
      color: message.isOutgoing ? viber.outgoingText : viber.incomingText,
      fontSize: 14,
      height: 1.35,
    );
    final linkColor = message.isOutgoing
        ? viber.outgoingText.withValues(alpha: 0.95)
        : cs.primary;
    final codeBg = cs.surface.withValues(alpha: 0.35);

    for (final block in blocks) {
      final type = (block['Type'] ?? block['type'] ?? '')
          .toString()
          .trim()
          .toLowerCase();
      switch (type) {
        case 'txt':
          final txt = (block['Text'] ?? block['text'] ?? '').toString().trim();
          if (txt.isEmpty || txt.startsWith('#')) continue;
          if (out.isNotEmpty) out.add(const SizedBox(height: 8));
          out.add(
            _ViberRichText(
              text: txt,
              baseStyle: baseStyle,
              linkColor: linkColor,
              codeBgColor: codeBg,
              onOpenUrl: controller.openExternalUrl,
            ),
          );
          break;

        case 'img':
          final imgUrl = (block['ImageUrl'] ??
                  block['imageUrl'] ??
                  block['GifUrl'] ??
                  block['gifUrl'] ??
                  '')
              .toString()
              .trim();
          if (!imgUrl.startsWith('http://') && !imgUrl.startsWith('https://')) {
            continue;
          }
          final actionUrl = _extractActionUrl(block['Action'] ?? block['action']);
          final dw = double.tryParse(
                  (block['DisplayWidth'] ?? block['width'] ?? '').toString()) ??
              0;
          final dh = double.tryParse(
                  (block['DisplayHeight'] ?? block['height'] ?? '').toString()) ??
              0;
          double w = 280;
          double h = 180;
          if (dw > 0 && dh > 0) {
            final ratio = dw / dh;
            w = 280;
            h = (w / ratio).clamp(110.0, 280.0);
          }
          if (out.isNotEmpty) out.add(const SizedBox(height: 8));
          out.add(
            MouseRegion(
              cursor: SystemMouseCursors.click,
              child: GestureDetector(
                onTap: () {
                  if (actionUrl != null) {
                    controller.openExternalUrl(actionUrl);
                  } else {
                    onOpenImage(imgUrl);
                  }
                },
                child: ClipRRect(
                  borderRadius: BorderRadius.circular(10),
                  child: Image.network(
                    imgUrl,
                    width: w,
                    height: h,
                    fit: BoxFit.cover,
                    cacheWidth: 560,
                    errorBuilder: (_, _, _) => const SizedBox.shrink(),
                  ),
                ),
              ),
            ),
          );
          break;

        case 'btn':
          final caption = (block['Caption'] ??
                  block['caption'] ??
                  block['Text'] ??
                  block['text'] ??
                  block['name'] ??
                  '')
              .toString()
              .trim();
          final actionUrl = _extractActionUrl(
            block['Action'] ?? block['action'] ?? block['url'],
          );
          if (caption.isEmpty || caption.startsWith('#')) continue;
          if (out.isNotEmpty) out.add(const SizedBox(height: 8));
          out.add(
            SizedBox(
              width: 280,
              child: OutlinedButton.icon(
                onPressed: actionUrl != null
                    ? () => controller.openExternalUrl(actionUrl)
                    : null,
                icon: const Icon(Icons.open_in_new_rounded, size: 15),
                label: Text(
                  caption,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                ),
                style: OutlinedButton.styleFrom(
                  minimumSize: const Size(double.infinity, 36),
                  padding: const EdgeInsets.symmetric(horizontal: 12),
                ),
              ),
            ),
          );
          break;

        case 'carousel':
          final rawItems = block['items'] ?? block['Items'];
          if (rawItems is! List || rawItems.isEmpty) continue;
          final cards = <Widget>[];
          for (final item in rawItems) {
            if (item is! Map) continue;
            final cardImg = (item['imageUrl'] ?? item['ImageUrl'] ?? '')
                .toString()
                .trim();
            final cardText =
                (item['text'] ?? item['Text'] ?? '').toString().trim();
            final primaryBtn = item['primaryButton'] ?? item['PrimaryButton'];
            String btnName = '';
            String? btnUrl;
            if (primaryBtn is Map) {
              btnName =
                  (primaryBtn['name'] ?? primaryBtn['Caption'] ?? '').toString().trim();
              btnUrl = _extractActionUrl(primaryBtn['url'] ?? primaryBtn['Action']);
            }
            final hasRealImg =
                cardImg.startsWith('http://') || cardImg.startsWith('https://');
            final hasRealText = cardText.isNotEmpty && !cardText.startsWith('#');
            final hasRealBtn = btnName.isNotEmpty && !btnName.startsWith('#');
            if (!hasRealImg && !hasRealText && !hasRealBtn) continue;

            cards.add(
              Container(
                width: 196,
                margin: const EdgeInsets.only(right: 8),
                decoration: BoxDecoration(
                  color: cs.surface.withValues(alpha: 0.45),
                  borderRadius: BorderRadius.circular(12),
                  border: Border.all(
                    color: cs.outlineVariant.withValues(alpha: 0.35),
                  ),
                ),
                clipBehavior: Clip.antiAlias,
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    if (hasRealImg)
                      GestureDetector(
                        onTap: () {
                          if (btnUrl != null) {
                            controller.openExternalUrl(btnUrl);
                          } else {
                            onOpenImage(cardImg);
                          }
                        },
                        child: Image.network(
                          cardImg,
                          width: 196,
                          height: 124,
                          fit: BoxFit.cover,
                          cacheWidth: 400,
                          errorBuilder: (_, _, _) => const SizedBox.shrink(),
                        ),
                      ),
                    if (hasRealText)
                      Padding(
                        padding: const EdgeInsets.fromLTRB(10, 8, 10, 6),
                        child: _ViberRichText(
                          text: cardText,
                          baseStyle: baseStyle.copyWith(fontSize: 13),
                          linkColor: linkColor,
                          codeBgColor: codeBg,
                          onOpenUrl: controller.openExternalUrl,
                        ),
                      ),
                    if (hasRealBtn)
                      Padding(
                        padding: const EdgeInsets.fromLTRB(8, 2, 8, 8),
                        child: OutlinedButton(
                          onPressed: btnUrl != null
                              ? () => controller.openExternalUrl(btnUrl!)
                              : null,
                          style: OutlinedButton.styleFrom(
                            minimumSize: const Size(double.infinity, 32),
                            padding: const EdgeInsets.symmetric(horizontal: 8),
                          ),
                          child: Text(
                            btnName,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: theme.textTheme.labelMedium,
                          ),
                        ),
                      ),
                  ],
                ),
              ),
            );
          }
          if (cards.isNotEmpty) {
            if (out.isNotEmpty) out.add(const SizedBox(height: 8));
            out.add(
              SizedBox(
                width: 340,
                child: SingleChildScrollView(
                  scrollDirection: Axis.horizontal,
                  child: Row(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: cards,
                  ),
                ),
              ),
            );
          }
          break;

        default:
          // Ignore service blocks (`cmd`, `info`, tracking metadata)
          break;
      }
    }
    return out;
  }

  Widget _buildWalletCard(
    ThemeData theme,
    ColorScheme cs,
    AppStrings tr,
    Map<String, dynamic>? info,
  ) {
    final amount = (info?['Amount'] ?? info?['amount'] ?? '').toString().trim();
    return Container(
      margin: const EdgeInsets.only(bottom: 4),
      padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
      decoration: BoxDecoration(
        color: cs.surface.withValues(alpha: 0.45),
        borderRadius: BorderRadius.circular(12),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Icon(Icons.account_balance_wallet_rounded, size: 20, color: cs.primary),
          const SizedBox(width: 8),
          Text(
            amount.isNotEmpty ? '${tr.walletLabel} · $amount' : tr.walletLabel,
            style: theme.textTheme.bodySmall?.copyWith(fontWeight: FontWeight.w600),
          ),
        ],
      ),
    );
  }
}

class _ViberRichText extends StatefulWidget {
  const _ViberRichText({
    required this.text,
    required this.baseStyle,
    required this.linkColor,
    required this.codeBgColor,
    required this.onOpenUrl,
  });

  final String text;
  final TextStyle baseStyle;
  final Color linkColor;
  final Color codeBgColor;
  final ValueChanged<String> onOpenUrl;

  @override
  State<_ViberRichText> createState() => _ViberRichTextState();
}

class _ViberRichTextState extends State<_ViberRichText> {
  final List<GestureRecognizer> _recognizers = [];

  void _disposeRecognizers() {
    for (final r in _recognizers) {
      r.dispose();
    }
    _recognizers.clear();
  }

  @override
  void dispose() {
    _disposeRecognizers();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    _disposeRecognizers();
    final spans = ViberMessageContent.buildFormattedSpans(
      widget.text,
      baseStyle: widget.baseStyle,
      linkColor: widget.linkColor,
      codeBgColor: widget.codeBgColor,
      onOpenUrl: widget.onOpenUrl,
      ownedRecognizers: _recognizers,
    );
    return Text.rich(TextSpan(children: spans));
  }
}
