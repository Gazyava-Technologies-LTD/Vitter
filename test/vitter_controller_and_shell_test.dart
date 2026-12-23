import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:vitter/core/desktop_shell.dart';
import 'package:vitter/core/vitter_controller.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  group('DesktopShell', () {
    const channel = MethodChannel('vitter/desktop');
    final recordedCalls = <MethodCall>[];

    setUp(() {
      recordedCalls.clear();
      TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
          .setMockMethodCallHandler(channel, (call) async {
        recordedCalls.add(call);
        return null;
      });
    });

    tearDown(() {
      TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
          .setMockMethodCallHandler(channel, null);
    });

    test('formatBytes formats byte magnitudes accurately', () {
      expect(formatBytes(0), '0 B');
      expect(formatBytes(999), '999 B');
      expect(formatBytes(1024), '1.0 KB');
      expect(formatBytes(150 * 1024), '150 KB');
      expect(formatBytes(5 * 1024 * 1024), '5.0 MB');
    });

    test('invokes native MethodChannel for tray, icon, notification and quit', () async {
      await DesktopShell.setMinimizeToTray(true);
      await DesktopShell.setAppIconColor(0xFF7360F2, 0xFFFFFFFF);
      await DesktopShell.showNotification(
        title: 'Alice',
        body: 'Hello',
        avatarPath: '/tmp/a.jpg',
        playSound: false,
      );
      await DesktopShell.quitApp();

      expect(
        recordedCalls.map((c) => c.method).toList(),
        ['setMinimizeToTray', 'setAppIconColor', 'showNotification', 'quitApp'],
      );
      expect(recordedCalls[0].arguments, isTrue);
      expect(recordedCalls[1].arguments, {'bg': 0xFF7360F2, 'fg': 0xFFFFFFFF});
      expect(recordedCalls[2].arguments, {
        'title': 'Alice',
        'body': 'Hello',
        'avatarPath': '/tmp/a.jpg',
        'sound': false,
      });
    });

    test('ignores empty notification bodies without invoking channel', () async {
      await DesktopShell.showNotification(title: 'Alice', body: '   ');
      expect(recordedCalls, isEmpty);
    });
  });

  group('VitterController preferences and drafts', () {
    late VitterController ctrl;

    setUp(() {
      ctrl = VitterController();
    });

    tearDown(() {
      ctrl.dispose();
    });

    test('updates Morphe privacy flags, Viber Plus icon and drafts', () {
      var notifications = 0;
      ctrl.addListener(() => notifications++);

      ctrl.setKeepDeletedMessages(false);
      expect(ctrl.keepDeletedMessages, isFalse);

      ctrl.setKeepEditHistory(false);
      expect(ctrl.keepEditHistory, isFalse);

      ctrl.setHideTypingStatus(true);
      expect(ctrl.hideTypingStatus, isTrue);

      ctrl.setHideReadReceipts(true);
      expect(ctrl.hideReadReceipts, isTrue);

      ctrl.setViberPlusIconId('gold');
      expect(ctrl.viberPlusIconId, 'gold');

      ctrl.setShowPlusBadge(false);
      expect(ctrl.showPlusBadge, isFalse);

      ctrl.setMinimizeToTray(false);
      expect(ctrl.minimizeToTray, isFalse);

      ctrl.setThemeMode(ThemeMode.dark);
      expect(ctrl.themeMode, ThemeMode.dark);

      ctrl.setDraft('peer:+375291234567', 'Hello draft');
      expect(ctrl.draftFor('peer:+375291234567'), 'Hello draft');
      ctrl.setDraft('peer:+375291234567', '');
      expect(ctrl.draftFor('peer:+375291234567'), '');

      expect(notifications, greaterThanOrEqualTo(8));
    });
  });
}
