import 'dart:io';

import 'package:path/path.dart' as p;
import 'package:path_provider/path_provider.dart';

/// Reads an image currently stored in the OS clipboard and saves it as a temporary PNG file.
/// Returns the saved file path, or `null` if the clipboard does not contain an image.
Future<String?> readClipboardImageToTempPng() async {
  final tmp = await getTemporaryDirectory();
  final outPath = p.join(
    tmp.path,
    'vitter_clip_${DateTime.now().millisecondsSinceEpoch}.png',
  );

  try {
    if (Platform.isWindows) {
      const script = r'''
param([string]$out)
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
if ([System.Windows.Forms.Clipboard]::ContainsImage()) {
  $img = [System.Windows.Forms.Clipboard]::GetImage()
  if ($img -ne $null) {
    $img.Save($out, [System.Drawing.Imaging.ImageFormat]::Png)
    $img.Dispose()
    Write-Output "OK"
  }
}
''';
      final res = await Process.run(
        'powershell',
        [
          '-NoProfile',
          '-NonInteractive',
          '-STA',
          '-WindowStyle',
          'Hidden',
          '-Command',
          script,
          '-out',
          outPath,
        ],
        runInShell: false,
      );
      if (res.exitCode == 0 &&
          res.stdout.toString().contains('OK') &&
          File(outPath).existsSync() &&
          File(outPath).lengthSync() > 0) {
        return outPath;
      }
      return null;
    } else if (Platform.isMacOS) {
      final res = await Process.run(
        'osascript',
        [
          '-e',
          'try',
          '-e',
          'set pngData to the clipboard as «class PNGf»',
          '-e',
          'set f to open for access POSIX file "$outPath" with write permission',
          '-e',
          'write pngData to f',
          '-e',
          'close access f',
          '-e',
          'end try',
        ],
      );
      if (res.exitCode == 0 &&
          File(outPath).existsSync() &&
          File(outPath).lengthSync() > 0) {
        return outPath;
      }
      return null;
    } else if (Platform.isLinux) {
      // Try wl-paste (Wayland) then xclip (X11)
      for (final cmd in [
        ['wl-paste', '--type', 'image/png'],
        ['xclip', '-selection', 'clipboard', '-t', 'image/png', '-o'],
      ]) {
        try {
          final proc = await Process.start(cmd[0], cmd.sublist(1));
          final bytes = <int>[];
          await for (final chunk in proc.stdout) {
            bytes.addAll(chunk);
          }
          final code = await proc.exitCode;
          if (code == 0 && bytes.length > 16) {
            await File(outPath).writeAsBytes(bytes);
            return outPath;
          }
        } catch (_) {}
      }
    }
  } catch (_) {}
  return null;
}
