import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:vitter/core/app_strings.dart';
import 'package:vitter/core/viber_models.dart';
import 'package:vitter/ui/theme.dart';
import 'package:vitter/ui/widgets/viber_message_content.dart';

void main() {
  group('ViberModels', () {
    test('ViberMessage stores edit history and remote deletion flag', () {
      const msg = ViberMessage(
        id: '123456789',
        text: 'Updated text',
        isEdited: true,
        isDeletedRemotely: true,
        editHistory: [
          ViberEditHistoryEntry(body: 'Initial text', editedAtMs: 1700000000000),
          ViberEditHistoryEntry(body: 'Second text', editedAtMs: 1700000060000),
        ],
      );

      expect(msg.tokenInt, 123456789);
      expect(msg.isEdited, isTrue);
      expect(msg.isDeletedRemotely, isTrue);
      expect(msg.editHistory.length, 2);
      expect(msg.editHistory.first.body, 'Initial text');
      expect(msg.editHistory.last.body, 'Second text');
    });

    test('ViberChat distinguishes group, business, community, and my notes', () {
      const notes = ViberChat(id: 'notes', name: 'My Notes', chatType: 4);
      const biz = ViberChat(id: 'biz', name: 'Store', chatType: 3);
      const comm = ViberChat(id: 'comm', name: 'News', chatType: 2);

      expect(notes.isMyNotes, isTrue);
      expect(notes.isBusiness, isFalse);
      expect(biz.isBusiness, isTrue);
      expect(comm.isCommunity, isTrue);
    });
  });

  group('ViberPlusIconPreset & Theme', () {
    test('all 7 presets resolve by id and fallback to classic', () {
      expect(ViberPlusIconPreset.all.length, 7);
      for (final preset in ViberPlusIconPreset.all) {
        expect(ViberPlusIconPreset.byId(preset.id).id, preset.id);
      }
      expect(ViberPlusIconPreset.byId('nonexistent').id, 'classic');
    });

    test('buildVitterTheme applies custom Viber Plus accent colors', () {
      final goldDark = buildVitterTheme(
        brightness: Brightness.dark,
        plusPreset: ViberPlusIconPreset.gold,
      );
      final viberExt = goldDark.extension<ViberColors>();
      expect(viberExt, isNotNull);
      expect(viberExt!.viberPurple, ViberPlusIconPreset.gold.primary);
      expect(viberExt.outgoingBubble, ViberPlusIconPreset.gold.bubbleDark);

      final oceanLight = buildVitterTheme(
        brightness: Brightness.light,
        plusPreset: ViberPlusIconPreset.ocean,
      );
      final lightExt = oceanLight.extension<ViberColors>();
      expect(lightExt, isNotNull);
      expect(lightExt!.viberPurple, ViberPlusIconPreset.ocean.primary);
      expect(lightExt.outgoingBubble, ViberPlusIconPreset.ocean.bubbleLight);
    });
  });

  group('AppStrings', () {
    test('returns localized Morphe & Viber Plus labels for RU and EN', () {
      const ru = AppStrings(true);
      const en = AppStrings(false);

      expect(ru.isRu, isTrue);
      expect(en.isRu, isFalse);
      expect(ru.deletedBySenderBadge, 'Удалено собеседником');
      expect(en.deletedBySenderBadge, 'Deleted by sender');
      expect(ru.viberPlusPresetName('gold'), 'Золото');
      expect(en.viberPlusPresetName('gold'), 'Gold');
      expect(ru.onlineNowLabel, 'в сети');
      expect(ru.offlineLabel, 'не в сети');
      expect(en.onlineNowLabel, 'online');
      expect(en.offlineLabel, 'offline');
    });
  });

  group('Custom Stickers & Rich URLs', () {
    test('detects direct Viber custom sticker in mediaType 8', () {
      const url =
          'https://custom-sticker-pack.cdn.viber.com/custom-stickers/11ec2e62acaeff94800d597e56830fe1334dc548995a01c0v3/01.png';
      const msg = ViberMessage(
        id: '6315565786030257808',
        mediaType: 8,
        text: url,
        msgInfo:
            '{"ContentType":"image/png","custom_sticker_info":{"flags":1,"package_id":"11ec2e62acaeff94800d597e56830fe1334dc548995a01c0v3","sticker_id":1},"Text":"$url","ThumbnailHeight":490,"ThumbnailURL":"$url"}',
      );

      expect(ViberMessageContent.extractCustomStickerUrl(msg), url);
      expect(ViberMessageContent.isCustomStickerUrlText(url), isTrue);
    });

    test('detects forwarded custom sticker when body is filename only', () {
      const url =
          'https://custom-sticker-pack.cdn.viber.com/custom-stickers/abc123/13.png';
      const msg = ViberMessage(
        id: '6215394834965998887',
        mediaType: 8,
        text: '13.png',
        msgInfo:
            '{"ContentType":"image/png","custom_sticker_info":{"flags":1,"package_id":"abc123","sticker_id":13},"Text":"$url","ThumbnailURL":"$url"}',
      );

      expect(ViberMessageContent.extractCustomStickerUrl(msg), url);
    });

    test('does not misclassify ordinary webpage link with thumbnail as sticker', () {
      const msg = ViberMessage(
        id: '1001',
        mediaType: 8,
        text: 'https://www.wildberries.by/catalog/12345/detail.aspx',
        msgInfo:
            '{"ContentType":"text/html","Title":"Product","URL":"https://www.wildberries.by/catalog/12345/detail.aspx","ThumbnailContentType":"image/jpeg","ThumbnailURL":"https://images.wbstatic.net/big/new/12345.jpg"}',
      );

      expect(ViberMessageContent.extractCustomStickerUrl(msg), isNull);
    });
  });
}
