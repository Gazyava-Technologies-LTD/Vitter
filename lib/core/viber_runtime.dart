import 'dart:async';
import 'dart:io';

import 'package:path/path.dart' as p;
import 'package:path_provider/path_provider.dart';

/// Official Viber Desktop Windows 29.9.2 MSI extracted from `ViberSetup.exe` BurnManifest.
const String kViberWindowsMsiUrl =
    'https://download.cdn.viber.com/desktop/windows/29.9.2/ViberSetup.msi';

/// Manages locating, bootstrapping, equipping with `vitter_bridge`, and running
/// the official Viber native engine headlessly across Windows, macOS, and Linux.
class ViberRuntime {
  ViberRuntime({this.bridgePort = 45719});

  final int bridgePort;
  Process? _process;
  String? _engineDir;

  String? get engineDir => _engineDir;
  bool get isRunning => _process != null;

  static String get _bridgeLibraryName {
    if (Platform.isWindows) return 'vitter_bridge.dll';
    if (Platform.isMacOS) return 'libvitter_bridge.dylib';
    return 'libvitter_bridge.so';
  }

  static String get _viberExeName {
    if (Platform.isWindows) return 'Viber.exe';
    if (Platform.isMacOS) return 'Viber';
    return 'Viber';
  }

  /// Searches standard OS install paths, local workspace `_viber_ref`, and `<appSupport>/viber_engine`.
  Future<String?> locateViberEngineDir({String? customDir}) async {
    final supportDir = await getApplicationSupportDirectory();
    final exeDir = p.dirname(Platform.resolvedExecutable);
    final candidates = <String>[
      if (customDir != null && customDir.isNotEmpty) customDir,
      p.join(supportDir.path, 'viber_engine', 'LocalApp', 'Viber'),
      p.join(supportDir.path, 'viber_engine'),
      p.join(exeDir, 'viber_engine'),
      // Development workspace fallback (both cwd and relative to build/windows/x64/runner/Release)
      p.join(Directory.current.path, '_viber_ref', 'extracted', 'LocalApp', 'Viber'),
      p.normalize(p.join(exeDir, '..', '..', '..', '..', '..', '_viber_ref', 'extracted', 'LocalApp', 'Viber')),
      if (Platform.isWindows) ...[
        if (Platform.environment['LOCALAPPDATA'] != null)
          p.join(Platform.environment['LOCALAPPDATA']!, 'Viber'),
      ],
      if (Platform.isMacOS) ...[
        '/Applications/Viber.app/Contents/MacOS',
      ],
      if (Platform.isLinux) ...[
        '/opt/viber',
        '/usr/share/viber',
      ],
    ];

    for (final dir in candidates) {
      if (File(p.join(dir, _viberExeName)).existsSync()) {
        _engineDir = dir;
        return dir;
      }
    }
    return null;
  }

  /// Locates our compiled `vitter_bridge` dynamic library next to the Vitter executable
  /// or inside `native/target/release` during development.
  String? locateBridgeLibrary() {
    final exeDir = p.dirname(Platform.resolvedExecutable);
    final libName = _bridgeLibraryName;
    final candidates = <String>[
      p.join(exeDir, libName),
      p.join(exeDir, 'plugins', 'imageformats', libName),
      p.join(Directory.current.path, 'native', 'target', 'release', libName),
      p.join(Directory.current.path, 'native', 'target', 'debug', libName),
    ];
    for (final c in candidates) {
      if (File(c).existsSync()) return c;
    }
    return null;
  }

  /// Installs `vitter_bridge` into the Viber engine's `plugins/imageformats/` directory
  /// so Qt6 loads it automatically on startup without patching `Viber.exe`.
  Future<bool> ensureBridgeInstalled(String engineDir) async {
    final src = locateBridgeLibrary();
    if (src == null) return false;
    final targetDir = Directory(p.join(engineDir, 'plugins', 'imageformats'));
    await targetDir.create(recursive: true);
    final dest = File(p.join(targetDir.path, _bridgeLibraryName));
    try {
      await File(src).copy(dest.path);
      return true;
    } catch (_) {
      // May already be loaded by a running Viber instance
      return dest.existsSync();
    }
  }

  /// Downloads and administratively unpacks `ViberSetup.msi` into `<appSupport>/viber_engine`
  /// on Windows (without installing into the OS).
  Future<String> bootstrapWindowsEngine({
    void Function(int received, int total)? onProgress,
    VoidCallback? onExtracting,
  }) async {
    if (!Platform.isWindows) {
      throw UnsupportedError(
        'Automatic MSI bootstrap is Windows-only; install Viber package on macOS/Linux.',
      );
    }

    final supportDir = await getApplicationSupportDirectory();
    final engineRoot = Directory(p.join(supportDir.path, 'viber_engine'));
    await engineRoot.create(recursive: true);
    final msiFile = File(p.join(supportDir.path, 'ViberSetup.msi'));

    final client = HttpClient()..connectionTimeout = const Duration(seconds: 20);
    try {
      final req = await client.getUrl(Uri.parse(kViberWindowsMsiUrl));
      req.followRedirects = true;
      final resp = await req.close();
      if (resp.statusCode != 200) {
        throw HttpException('Failed to download ViberSetup.msi (HTTP ${resp.statusCode})');
      }
      final total = resp.contentLength > 0 ? resp.contentLength : 151961600;
      var received = 0;
      final sink = msiFile.openWrite();
      try {
        await for (final chunk in resp) {
          sink.add(chunk);
          received += chunk.length;
          onProgress?.call(received, total);
        }
        await sink.flush();
      } finally {
        await sink.close();
      }
    } finally {
      client.close(force: true);
    }

    onExtracting?.call();
    final res = await Process.run('msiexec.exe', [
      '/a',
      msiFile.path,
      '/qn',
      'TARGETDIR=${engineRoot.path}',
    ]);
    if (res.exitCode != 0) {
      throw ProcessException(
        'msiexec.exe',
        ['/a', msiFile.path],
        'msiexec failed with exit code ${res.exitCode}',
        res.exitCode,
      );
    }
    try {
      await msiFile.delete();
    } catch (_) {}

    final found = await locateViberEngineDir();
    if (found == null) {
      throw StateError('Viber.exe was not found after extracting MSI');
    }
    return found;
  }

  /// Launches the Viber native engine with `vitter_bridge` listening on [bridgePort].
  Future<void> startEngine(String engineDir) async {
    _engineDir = engineDir;
    await ensureBridgeInstalled(engineDir);

    final exePath = p.join(engineDir, _viberExeName);
    _process = await Process.start(
      exePath,
      const [],
      workingDirectory: engineDir,
      environment: {
        'VITTER_BRIDGE_PORT': '$bridgePort',
        'VITTER_HEADLESS': '1',
      },
      mode: ProcessStartMode.normal,
    );
    unawaited(_process!.stdout.drain<void>());
    unawaited(_process!.stderr.drain<void>());
  }

  /// Cleanly stops the managed Viber engine process.
  Future<void> stopEngine() async {
    final proc = _process;
    _process = null;
    if (proc != null) {
      try {
        proc.kill();
      } catch (_) {}
    }
  }
}

typedef VoidCallback = void Function();
