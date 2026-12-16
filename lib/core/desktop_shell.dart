import 'dart:io';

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
  final formatted =
      value >= 100 || idx == 0 ? value.toStringAsFixed(0) : value.toStringAsFixed(1);
  return '$formatted ${units[idx]}';
}

/// Cross-platform desktop shell helpers (Windows, macOS, Linux).
class DesktopShell {
  DesktopShell._();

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

  static Future<void> quitApp() async {
    exit(0);
  }
}
