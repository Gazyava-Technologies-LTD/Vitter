import 'dart:io';

import 'package:flutter/services.dart';
import 'package:url_launcher/url_launcher.dart';

/// Formats a byte count into a compact human-readable string.
String formatBytes(int bytes) {
  if (bytes <= 0) return '0 B';
  const units = ['B', 'KB', 'MB', 'GB', 'TB'];
  var value = bytes.toDouble();
  var idx = 0;
  while (value >= 1024 && idx < units.length - 1) {
    value /= 1024;
    idx++;
  }
  final formatted = value >= 100 || idx == 0
      ? value.toStringAsFixed(0)
      : value.toStringAsFixed(1);
  return '$formatted ${units[idx]}';
}

/// Cross-platform desktop shell helpers (Windows, macOS, Linux):
/// - URLs & file manager reveal
/// - Windows native Win32 system tray, minimize-to-tray, `WM_DROPFILES` and balloon notifications
/// - macOS Notification Center alerts (`osascript`)
/// - Linux FreeDesktop notifications (`notify-send`)
class DesktopShell {
  DesktopShell._();

  static const _channel = MethodChannel('vitter/desktop');

  static Future<void> openUrl(String url) async {
    final uri = Uri.tryParse(url);
    if (uri == null) return;
    await launchUrl(uri, mode: LaunchMode.externalApplication);
  }

  static Future<void> openPathInFileManager(String dirPath) async {
    if (Platform.isWindows) {
      await Process.start('explorer.exe', [dirPath]);
    } else if (Platform.isMacOS) {
      await Process.start('open', [dirPath]);
    } else if (Platform.isLinux) {
      await Process.start('xdg-open', [dirPath]);
    }
  }

  static bool get _hasNativeChannel =>
      Platform.isWindows || Platform.isMacOS || Platform.isLinux;

  static Future<void> setMinimizeToTray(bool enabled) async {
    if (!_hasNativeChannel) return;
    try {
      await _channel.invokeMethod<void>('setMinimizeToTray', enabled);
    } catch (_) {}
  }

  static Future<void> setAppIconColor(int bgArgb, int fgArgb) async {
    if (!_hasNativeChannel) return;
    try {
      await _channel.invokeMethod<void>('setAppIconColor', {
        'bg': bgArgb,
        'fg': fgArgb,
      });
    } catch (_) {}
  }

  static Future<void> showNotification({
    required String title,
    required String body,
    String avatarPath = '',
    bool playSound = true,
  }) async {
    final cleanTitle = title.trim().isEmpty ? 'Vitter' : title.trim();
    final cleanBody = body.trim();
    if (cleanBody.isEmpty) return;

    if (_hasNativeChannel) {
      try {
        await _channel.invokeMethod<void>('showNotification', {
          'title': cleanTitle,
          'body': cleanBody,
          'avatarPath': avatarPath,
          'sound': playSound,
        });
        return;
      } catch (_) {
        if (Platform.isWindows) return;
      }
    }

    try {
      if (Platform.isMacOS) {
        await Process.run(
          'osascript',
          [
            '-e',
            'display notification (system attribute "VITTER_BODY") with title (system attribute "VITTER_TITLE")'
                '${playSound ? ' sound name "Glass"' : ''}',
          ],
          environment: {
            'VITTER_TITLE': cleanTitle,
            'VITTER_BODY': cleanBody,
          },
          runInShell: false,
        );
      } else if (Platform.isLinux) {
        final args = <String>['--app-name=Vitter'];
        if (avatarPath.isNotEmpty && File(avatarPath).existsSync()) {
          args.addAll(['-i', avatarPath]);
        }
        args.addAll([cleanTitle, cleanBody]);
        await Process.run(
          'notify-send',
          args,
          runInShell: false,
        );
      }
    } catch (_) {}
  }

  static Future<void> quitApp() async {
    if (_hasNativeChannel) {
      try {
        await _channel.invokeMethod<void>('quitApp');
        return;
      } catch (_) {}
    }
    exit(0);
  }
}
