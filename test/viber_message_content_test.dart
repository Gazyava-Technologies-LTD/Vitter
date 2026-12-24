import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:vitter/core/viber_models.dart';
import 'package:vitter/core/vitter_controller.dart';
import 'package:vitter/ui/theme.dart';
import 'package:vitter/ui/widgets/viber_message_content.dart';

Widget _wrapMessage(ViberMessage msg, VitterController controller) {
  return MaterialApp(
    theme: buildVitterTheme(brightness: Brightness.dark),
    home: Scaffold(
      body: SingleChildScrollView(
        child: ViberMessageContent(
          message: msg,
          controller: controller,
          onOpenImage: (_) {},
          onOpenContact: (_) {},
        ),
      ),
    ),
  );
}

void main() {
  group('ViberMessageContent static helpers', () {
    test('formatDuration handles seconds, milliseconds and non-positive values', () {
      expect(ViberMessageContent.formatDuration(0), '');
      expect(ViberMessageContent.formatDuration(-5), '');
      expect(ViberMessageContent.formatDuration(65), '1:05');
      expect(ViberMessageContent.formatDuration(125000), '2:05');
    });

    test('formatFileSize formats bytes, KB and MB cleanly', () {
      expect(ViberMessageContent.formatFileSize(null), '');
      expect(ViberMessageContent.formatFileSize(0), '');
      expect(ViberMessageContent.formatFileSize(512), '512 B');
      expect(ViberMessageContent.formatFileSize(2048), '2.0 KB');
      expect(ViberMessageContent.formatFileSize(3 * 1024 * 1024), '3.0 MB');
    });

    test('extractRichUrl resolves URL from MsgInfo keys or fallback text', () {
      const fromKey = ViberMessage(
        id: '1',
        mediaType: 8,
        text: '',
        msgInfo: '{"inviteLink":"https://invite.viber.com/?g2=abc"}',
      );
      expect(
        ViberMessageContent.extractRichUrl(fromKey),
        'https://invite.viber.com/?g2=abc',
      );

      const fromText = ViberMessage(
        id: '2',
        mediaType: 0,
        text: 'Check https://example.org/test?x=1 right now',
      );
      expect(
        ViberMessageContent.extractRichUrl(fromText),
        'https://example.org/test?x=1',
      );
    });

    test('extractFileName prefers fileInfo.FileName over synthetic body', () {
      const msg = ViberMessage(
        id: '10',
        mediaType: 10,
        text: '[File]',
        msgInfo: '{"fileInfo":{"FileName":"report.pdf","FileSize":4096}}',
      );
      expect(ViberMessageContent.extractFileName(msg), 'report.pdf');
      expect(ViberMessageContent.isSyntheticPlaceholder(msg), isTrue);
    });

    test('extractCustomStickerUrl distinguishes custom stickers from web links', () {
      const directImage = ViberMessage(
        id: '20',
        mediaType: 8,
        text: 'sticker.webp',
        msgInfo:
            '{"ContentType":"image/webp","URL":"https://cdn.example.org/sticker.webp"}',
      );
      expect(
        ViberMessageContent.extractCustomStickerUrl(directImage),
        'https://cdn.example.org/sticker.webp',
      );

      const htmlLink = ViberMessage(
        id: '21',
        mediaType: 8,
        text: 'https://example.org/article',
        msgInfo:
            '{"ContentType":"text/html","URL":"https://example.org/article","ThumbnailURL":"https://example.org/og.jpg"}',
      );
      expect(ViberMessageContent.extractCustomStickerUrl(htmlLink), isNull);
    });
  });

  group('ViberMessageContent widget rendering', () {
    late VitterController controller;

    setUp(() {
      controller = VitterController();
    });

    tearDown(() {
      controller.dispose();
    });

    testWidgets('renders plain text with inline link chip and reactions', (tester) async {
      const msg = ViberMessage(
        id: '101',
        mediaType: 0,
        text: 'Open https://viber.com/test',
        reactions: {'👍': ['u1', 'u2']},
      );
      await tester.pumpWidget(_wrapMessage(msg, controller));

      expect(find.text('Open https://viber.com/test'), findsOneWidget);
      expect(find.text('viber.com'), findsOneWidget);
      expect(find.text('👍'), findsOneWidget);
      expect(find.text('2'), findsOneWidget);
    });

    testWidgets('renders poll card with options and vote percentages', (tester) async {
      const msg = ViberMessage(
        id: '102',
        mediaType: 7,
        text: '[Formatted message]',
        msgInfo:
            '{"poll":{"question":"Lunch?","options":[{"text":"Pizza","votes":3},{"text":"Sushi","votes":1}]}}',
      );
      await tester.pumpWidget(_wrapMessage(msg, controller));

      expect(find.text('Lunch?'), findsOneWidget);
      expect(find.text('Pizza'), findsOneWidget);
      expect(find.text('Sushi'), findsOneWidget);
      expect(find.text('75%'), findsOneWidget);
      expect(find.text('25%'), findsOneWidget);
      expect(find.text('[Formatted message]'), findsNothing);
    });

    testWidgets('renders file card without duplicate placeholder text', (tester) async {
      const msg = ViberMessage(
        id: '103',
        mediaType: 10,
        text: '[File]',
        msgInfo: '{"fileInfo":{"FileName":"specs.xlsx","FileSize":20480}}',
      );
      await tester.pumpWidget(_wrapMessage(msg, controller));

      expect(find.text('specs.xlsx'), findsOneWidget);
      expect(find.textContaining('20.0 KB'), findsOneWidget);
      expect(find.text('[File]'), findsNothing);
    });

    testWidgets('renders contact vCard with name and phone', (tester) async {
      const msg = ViberMessage(
        id: '104',
        mediaType: 9,
        text: '[Contact]',
        msgInfo: '{"Name":"Alex","PhoneNumber":"+375291234567"}',
      );
      await tester.pumpWidget(_wrapMessage(msg, controller));

      expect(find.text('Alex'), findsOneWidget);
      expect(find.text('+375291234567'), findsOneWidget);
      expect(find.text('[Contact]'), findsNothing);
    });

    testWidgets('renders rich URL card without duplicating URL in description', (tester) async {
      const msg = ViberMessage(
        id: '105',
        mediaType: 8,
        text: '[URL]',
        msgInfo:
            '{"Title":"Vitter Repo","Text":"https://github.com/Gazyava-Technologies-LTD/Vitter","URL":"https://github.com/Gazyava-Technologies-LTD/Vitter"}',
      );
      await tester.pumpWidget(_wrapMessage(msg, controller));

      expect(find.text('Vitter Repo'), findsOneWidget);
      expect(find.text('github.com'), findsOneWidget);
      expect(
        find.text('https://github.com/Gazyava-Technologies-LTD/Vitter'),
        findsNothing,
      );
    });

    testWidgets('formats Viber inline bold, italic, strike, monospace and links', (tester) async {
      const msg = ViberMessage(
        id: '106',
        mediaType: 0,
        text: '*GREEN* _акция_ ~старая~ ```code``` https://example.org/a_b_c',
      );
      await tester.pumpWidget(_wrapMessage(msg, controller));

      final rich = tester.widget<Text>(find.byType(Text).first);
      final spans = (rich.textSpan! as TextSpan).children!.cast<TextSpan>();
      expect(
        spans.any((s) => s.text == 'GREEN' && s.style?.fontWeight == FontWeight.w700),
        isTrue,
      );
      expect(
        spans.any((s) => s.text == 'акция' && s.style?.fontStyle == FontStyle.italic),
        isTrue,
      );
      expect(
        spans.any((s) =>
            s.text == 'старая' &&
            (s.style?.decoration?.contains(TextDecoration.lineThrough) ?? false)),
        isTrue,
      );
      expect(
        spans.any((s) => s.text == 'code' && s.style?.fontFamily == 'Consolas'),
        isTrue,
      );
      // Underscores inside URL must stay untouched as a single clickable link
      expect(
        spans.any((s) => s.text == 'https://example.org/a_b_c' && s.recognizer != null),
        isTrue,
      );
    });

    testWidgets('renders mediaType 7 formatted business blocks and hides raw template body',
        (tester) async {
      const msg = ViberMessage(
        id: '107',
        mediaType: 7,
        text: '[{"Type":"txt","Text":"#txt","Size":1}]',
        msgInfo:
            '[{"Type":"txt","Text":"*Скидки в GREEN!*\\n_Только сегодня_","Size":1},{"Type":"btn","Caption":"ПОДРОБНЕЕ","Action":{"name":"openurl","parameters":{"url":"https://green-market.by"}}},{"Type":"cmd","Commands":[]}]',
      );
      await tester.pumpWidget(_wrapMessage(msg, controller));

      expect(find.text('ПОДРОБНЕЕ'), findsOneWidget);
      expect(find.textContaining('#txt'), findsNothing);
      final texts = tester.widgetList<Text>(find.byType(Text));
      final renderedRich = texts.any((t) =>
          t.textSpan != null &&
          t.textSpan!.toPlainText().contains('Скидки в GREEN!'));
      expect(renderedRich, isTrue);
    });
  });
}
