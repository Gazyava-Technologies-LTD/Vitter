import 'dart:async';
import 'dart:ffi';
import 'dart:io';

import 'package:ffi/ffi.dart';
import 'package:path/path.dart' as p;
import 'package:path_provider/path_provider.dart';

typedef _MciSendStringWNative = Uint32 Function(
  Pointer<Utf16> lpszCommand,
  Pointer<Utf16> lpszReturnString,
  Uint32 cchReturn,
  IntPtr hwndCallback,
);
typedef _MciSendStringWDart = int Function(
  Pointer<Utf16> lpszCommand,
  Pointer<Utf16> lpszReturnString,
  int cchReturn,
  int hwndCallback,
);

/// Cross-platform microphone recorder for voice notes.
/// Uses WinMM (`winmm.dll` MCI) natively on Windows and `ffmpeg`/`arecord` on Unix.
class VoiceRecorder {
  _MciSendStringWDart? _mciSendStringW;
  Process? _unixProc;
  String? _outputPath;
  DateTime? _startedAt;
  bool _recording = false;

  bool get isRecording => _recording;
  int get elapsedSeconds => _startedAt == null
      ? 0
      : DateTime.now().difference(_startedAt!).inSeconds;

  bool _ensureWinMm() {
    if (!Platform.isWindows) return false;
    if (_mciSendStringW != null) return true;
    try {
      final lib = DynamicLibrary.open('winmm.dll');
      _mciSendStringW = lib.lookupFunction<_MciSendStringWNative, _MciSendStringWDart>(
        'mciSendStringW',
      );
      return true;
    } catch (_) {
      return false;
    }
  }

  int _mci(String cmd) {
    final fn = _mciSendStringW;
    if (fn == null) return -1;
    final pCmd = cmd.toNativeUtf16();
    try {
      return fn(pCmd, nullptr, 0, 0);
    } finally {
      malloc.free(pCmd);
    }
  }

  Future<bool> start() async {
    if (_recording) return true;
    final tmp = await getTemporaryDirectory();
    final outPath = p.join(
      tmp.path,
      'vitter_voice_${DateTime.now().millisecondsSinceEpoch}.wav',
    );
    _outputPath = outPath;
    _startedAt = DateTime.now();

    if (Platform.isWindows) {
      if (!_ensureWinMm()) return false;
      _mci('close vitter_rec');
      final openRc = _mci('open new type waveaudio alias vitter_rec');
      if (openRc != 0) return false;
      _mci('set vitter_rec time format ms bitspersample 16 channels 1 samplespersec 16000');
      final recRc = _mci('record vitter_rec');
      if (recRc != 0) {
        _mci('close vitter_rec');
        return false;
      }
      _recording = true;
      return true;
    } else if (Platform.isLinux) {
      try {
        _unixProc = await Process.start(
          'arecord',
          ['-f', 'S16_LE', '-r', '16000', '-c', '1', outPath],
        );
        _recording = true;
        return true;
      } catch (_) {
        return false;
      }
    } else if (Platform.isMacOS) {
      try {
        _unixProc = await Process.start(
          'ffmpeg',
          ['-y', '-f', 'avfoundation', '-i', ':0', '-ar', '16000', '-ac', '1', outPath],
        );
        _recording = true;
        return true;
      } catch (_) {
        return false;
      }
    }
    return false;
  }

  /// Stops recording and returns `(filePath, durationSeconds)` or `null` if cancelled/empty.
  Future<(String, int)?> stop({bool cancel = false}) async {
    if (!_recording) return null;
    _recording = false;
    final dur = elapsedSeconds.clamp(1, 3600);
    final outPath = _outputPath;
    _outputPath = null;
    _startedAt = null;

    if (Platform.isWindows) {
      _mci('stop vitter_rec');
      if (!cancel && outPath != null) {
        _mci('save vitter_rec "$outPath"');
      }
      _mci('close vitter_rec');
    } else {
      final proc = _unixProc;
      _unixProc = null;
      if (proc != null) {
        proc.kill(ProcessSignal.sigint);
        await proc.exitCode.timeout(
          const Duration(seconds: 2),
          onTimeout: () {
            proc.kill();
            return -1;
          },
        );
      }
    }

    if (cancel || outPath == null) {
      if (outPath != null) {
        try {
          File(outPath).deleteSync();
        } catch (_) {}
      }
      return null;
    }

    final file = File(outPath);
    if (!file.existsSync() || file.lengthSync() < 128) {
      return null;
    }
    return (outPath, dur);
  }
}
