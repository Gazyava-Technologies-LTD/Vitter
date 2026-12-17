import 'dart:async';
import 'dart:io';

import 'package:flutter/foundation.dart';

/// Lightweight cross-platform inline audio player for voice notes.
/// Plays `.m4a`/`.mp3`/`.wav`/`.ogg` directly without leaving the chat bubble.
class InlineAudioPlayer extends ChangeNotifier {
  InlineAudioPlayer._();
  static final InlineAudioPlayer instance = InlineAudioPlayer._();

  Process? _proc;
  Timer? _tickTimer;
  String? _playingPath;
  int _elapsedMs = 0;
  int _durationMs = 0;

  String? get playingPath => _playingPath;
  bool isPlaying(String path) => _playingPath == path && _proc != null;

  double progressFor(String path) {
    if (_playingPath != path || _durationMs <= 0) return 0.0;
    return (_elapsedMs / _durationMs).clamp(0.0, 1.0);
  }

  int elapsedSecondsFor(String path) {
    if (_playingPath != path) return 0;
    return (_elapsedMs / 1000).floor();
  }

  Future<void> togglePlay(String filePath, {int durationSeconds = 0}) async {
    if (filePath.isEmpty || !File(filePath).existsSync()) return;
    if (isPlaying(filePath)) {
      await stop();
      return;
    }
    await stop();

    _playingPath = filePath;
    _elapsedMs = 0;
    _durationMs = durationSeconds > 0 ? durationSeconds * 1000 : 15000;
    notifyListeners();

    try {
      final Process proc;
      if (Platform.isWindows) {
        // Use built-in WPF PresentationCore MediaPlayer which natively supports AAC/M4A/MP3/WAV.
        const script = r'''
param([string]$p)
Add-Type -AssemblyName PresentationCore
$mp = New-Object System.Windows.Media.MediaPlayer
$mp.Open([Uri]$p)
$mp.Play()
$sw = [Diagnostics.Stopwatch]::StartNew()
while (-not $mp.NaturalDuration.HasTimeSpan -and $sw.ElapsedMilliseconds -lt 4000) {
  Start-Sleep -Milliseconds 50
}
$durMs = if ($mp.NaturalDuration.HasTimeSpan) { [int]$mp.NaturalDuration.TimeSpan.TotalMilliseconds } else { 10000 }
Write-Output "DUR:$durMs"
$elapsed = 0
while ($elapsed -lt ($durMs + 250)) {
  Start-Sleep -Milliseconds 150
  $elapsed += 150
}
$mp.Stop()
$mp.Close()
''';
        proc = await Process.start(
          'powershell',
          [
            '-NoProfile',
            '-NonInteractive',
            '-WindowStyle',
            'Hidden',
            '-Command',
            script,
            '-p',
            filePath,
          ],
          runInShell: false,
        );
      } else if (Platform.isMacOS) {
        proc = await Process.start('afplay', [filePath]);
      } else {
        // Linux: try ffplay, then paplay
        proc = await Process.start(
          'ffplay',
          ['-nodisp', '-autoexit', '-loglevel', 'quiet', filePath],
        );
      }
      _proc = proc;

      proc.stdout
          .transform(const SystemEncoding().decoder)
          .listen((chunk) {
        for (final line in chunk.split('\n')) {
          final t = line.trim();
          if (t.startsWith('DUR:')) {
            final ms = int.tryParse(t.substring(4));
            if (ms != null && ms > 0 && _playingPath == filePath) {
              _durationMs = ms;
              notifyListeners();
            }
          }
        }
      });

      _tickTimer = Timer.periodic(const Duration(milliseconds: 150), (_) {
        if (_playingPath != filePath) return;
        _elapsedMs += 150;
        notifyListeners();
      });

      unawaited(
        proc.exitCode.then((_) {
          if (_proc == proc) {
            _proc = null;
            _tickTimer?.cancel();
            _tickTimer = null;
            _playingPath = null;
            _elapsedMs = 0;
            notifyListeners();
          }
        }),
      );
    } catch (_) {
      await stop();
    }
  }

  Future<void> stop() async {
    _tickTimer?.cancel();
    _tickTimer = null;
    final p = _proc;
    _proc = null;
    _playingPath = null;
    _elapsedMs = 0;
    if (p != null) {
      try {
        p.kill();
      } catch (_) {}
    }
    notifyListeners();
  }
}
