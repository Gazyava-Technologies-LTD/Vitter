import 'dart:async';
import 'dart:convert';
import 'dart:ffi' show Abi;
import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:path/path.dart' as p;
import 'package:path_provider/path_provider.dart';

import 'desktop_shell.dart';
import 'release_signature.dart';

/// Current Vitter version (kept in sync with `pubspec.yaml`).
const String currentAppVersion = '0.1.0';

class UpdateInfo {
  const UpdateInfo({
    required this.currentVersion,
    required this.latestVersion,
    required this.downloadUrl,
    this.releaseNotes,
    required this.assetSize,
    this.openInBrowser = false,
    this.assetName = '',
    this.checksumUrl,
    this.signatureUrl,
  });

  final String currentVersion;
  final String latestVersion;
  final String downloadUrl;
  final String? releaseNotes;
  final int assetSize;
  final bool openInBrowser;
  final String assetName;
  final String? checksumUrl;
  final String? signatureUrl;

  String get formattedSize => assetSize > 0 ? formatBytes(assetSize) : '';

  String get displayCurrentVersion =>
      UpdateService.displayVersion(currentVersion);

  String get displayLatestVersion =>
      UpdateService.displayVersion(latestVersion);

  bool get hasNewVersion =>
      UpdateService.isNewerRelease(latestVersion, currentVersion);
}

class UpdateCheckException implements Exception {
  const UpdateCheckException(this.message);
  final String message;

  @override
  String toString() => message;
}

/// Cross-platform GitHub Releases updater ported 1:1 from Material Share:
/// - Checks `https://api.github.com/repos/Gazyava-Technologies-LTD/Vitter/releases/latest`
/// - Picks platform asset automatically (Windows Inno Setup vs Portable ZIP,
///   macOS DMG arm64/x64, Linux Debian `.deb`, Arch `.pkg.tar.zst`, `.tar.gz`)
/// - Verifies Ed25519 `SHA256SUMS.sig` and file SHA-256 before applying
/// - Downloads with live progress and applies silently on Windows (relaunching afterwards)
/// - Persists skipped versions & auto-prompt cooldown in `<appSupport>/update_state.json`
class UpdateService {
  UpdateService._();

  static const owner = 'Gazyava-Technologies-LTD';
  static const repo = 'Vitter';

  static final _releaseTagPattern = RegExp(
    r'^v?\d+\.\d+(?:\.\d+){0,2}(?:-[\w.]+)?$',
    caseSensitive: false,
  );

  static UpdateInfo? _cachedResult;
  static DateTime? _lastAutoCheckAt;
  static Future<UpdateInfo?>? _autoCheckInFlight;
  static String? promptedVersionThisSession;

  @visibleForTesting
  static Duration minAutoCheckGap = const Duration(minutes: 30);

  @visibleForTesting
  static Future<UpdateInfo?> Function()? fetchOverride;

  static UpdateInfo? get cachedUpdate => _cachedResult;

  @visibleForTesting
  static void resetForTest() {
    _cachedResult = null;
    _lastAutoCheckAt = null;
    _autoCheckInFlight = null;
    promptedVersionThisSession = null;
    fetchOverride = null;
  }

  static String displayVersion(String raw) {
    final cleaned = raw.trim();
    if (cleaned.isEmpty) return 'v0.0.0';
    return cleaned.startsWith('v') || cleaned.startsWith('V')
        ? 'v${cleaned.substring(1)}'
        : 'v$cleaned';
  }

  /// Compares two release version strings (2–4 numeric components + optional pre-release).
  static bool isNewerRelease(String latestRaw, String currentRaw) {
    final latest = _parseVersion(latestRaw);
    final current = _parseVersion(currentRaw);
    if (latest == null || current == null) return false;

    final maxLen = latest.numbers.length > current.numbers.length
        ? latest.numbers.length
        : current.numbers.length;
    for (var i = 0; i < maxLen; i++) {
      final a = i < latest.numbers.length ? latest.numbers[i] : 0;
      final b = i < current.numbers.length ? current.numbers[i] : 0;
      if (a != b) return a > b;
    }

    if (latest.pre == null && current.pre != null) return true;
    if (latest.pre != null && current.pre == null) return false;
    if (latest.pre != null && current.pre != null) {
      return latest.pre!.compareTo(current.pre!) > 0;
    }
    return false;
  }

  static ({List<int> numbers, String? pre})? _parseVersion(String raw) {
    var s = raw.trim();
    if (s.startsWith('v') || s.startsWith('V')) {
      s = s.substring(1);
    }
    final plusIdx = s.indexOf('+');
    if (plusIdx != -1) {
      s = s.substring(0, plusIdx);
    }
    String? pre;
    final dashIdx = s.indexOf('-');
    if (dashIdx != -1) {
      pre = s.substring(dashIdx + 1).trim();
      s = s.substring(0, dashIdx);
    }
    final parts = s.split('.');
    if (parts.length < 2) return null;
    final nums = <int>[];
    for (final part in parts) {
      final n = int.tryParse(part);
      if (n == null || n < 0) return null;
      nums.add(n);
    }
    return (numbers: nums, pre: pre?.isEmpty == true ? null : pre);
  }

  /// Detects whether this Windows copy was installed via Inno Setup (`unins000.exe` next to exe).
  static bool isWindowsInstalledCopy() {
    if (!Platform.isWindows) return false;
    final exeDir = p.dirname(Platform.resolvedExecutable);
    return File(p.join(exeDir, 'unins000.exe')).existsSync();
  }

  /// Detects Linux distro family (Arch vs Debian/Ubuntu) for selecting `.pkg.tar.zst` vs `.deb`.
  static String detectLinuxDistroFamily() {
    if (!Platform.isLinux) return 'other';
    try {
      final content = File('/etc/os-release').readAsStringSync().toLowerCase();
      if (content.contains('arch') ||
          content.contains('cachyos') ||
          content.contains('endeavouros') ||
          content.contains('manjaro')) {
        return 'arch';
      }
      if (content.contains('debian') ||
          content.contains('ubuntu') ||
          content.contains('pop') ||
          content.contains('mint')) {
        return 'debian';
      }
    } catch (_) {}
    return 'other';
  }

  /// Selects the best GitHub Release asset for the target platform & install mode.
  @visibleForTesting
  static ({String name, String url, int size, bool openInBrowser})
      selectPlatformAsset(
    List<Map<String, dynamic>> assets, {
    required String fallbackHtmlUrl,
    bool? isWindows,
    bool? isMacOS,
    bool? isLinux,
    bool? windowsInstalled,
    bool? macArm64,
    String? linuxDistro,
  }) {
    final win = isWindows ?? Platform.isWindows;
    final mac = isMacOS ?? Platform.isMacOS;
    final lin = isLinux ?? Platform.isLinux;
    final installed = windowsInstalled ?? isWindowsInstalledCopy();
    final isArmMac = macArm64 ?? (Abi.current() == Abi.macosArm64);
    final distro = linuxDistro ?? detectLinuxDistroFamily();

    Map<String, dynamic>? pick(bool Function(String lowerName) predicate) {
      for (final asset in assets) {
        final name = (asset['name'] as String? ?? '').toLowerCase();
        final url = asset['browser_download_url'] as String? ?? '';
        if (url.isNotEmpty && predicate(name)) {
          return asset;
        }
      }
      return null;
    }

    Map<String, dynamic>? chosen;
    if (win) {
      if (installed) {
        chosen = pick((n) => n.endsWith('.exe') && n.contains('setup')) ??
            pick((n) => n.endsWith('.exe')) ??
            pick((n) => n.endsWith('.zip') && n.contains('windows'));
      } else {
        chosen = pick((n) => n.endsWith('.zip') && n.contains('portable')) ??
            pick((n) => n.endsWith('.zip') && n.contains('windows')) ??
            pick((n) => n.endsWith('.exe') && n.contains('setup'));
      }
    } else if (mac) {
      if (isArmMac) {
        chosen = pick((n) => n.endsWith('.dmg') && n.contains('arm64')) ??
            pick((n) => n.endsWith('.dmg'));
      } else {
        chosen = pick(
              (n) =>
                  n.endsWith('.dmg') &&
                  (n.contains('x86_64') || n.contains('x64') || n.contains('intel')),
            ) ??
            pick((n) => n.endsWith('.dmg'));
      }
    } else if (lin) {
      if (distro == 'arch') {
        chosen = pick((n) => n.endsWith('.pkg.tar.zst')) ??
            pick((n) => n.endsWith('.tar.gz') && n.contains('linux')) ??
            pick((n) => n.endsWith('.tar.gz'));
      } else if (distro == 'debian') {
        chosen = pick((n) => n.endsWith('.deb')) ??
            pick((n) => n.endsWith('.tar.gz') && n.contains('linux')) ??
            pick((n) => n.endsWith('.tar.gz'));
      } else {
        chosen = pick((n) => n.endsWith('.tar.gz') && n.contains('linux')) ??
            pick((n) => n.endsWith('.deb')) ??
            pick((n) => n.endsWith('.pkg.tar.zst')) ??
            pick((n) => n.endsWith('.tar.gz'));
      }
    }

    if (chosen != null) {
      return (
        name: chosen['name'] as String? ?? '',
        url: chosen['browser_download_url'] as String? ?? fallbackHtmlUrl,
        size: (chosen['size'] as num?)?.toInt() ?? 0,
        openInBrowser: false,
      );
    }

    return (
      name: '',
      url: fallbackHtmlUrl,
      size: 0,
      openInBrowser: true,
    );
  }

  /// Checks GitHub Releases for a newer version.
  static Future<UpdateInfo?> checkForUpdate({bool force = false}) async {
    if (!force) {
      final last = _lastAutoCheckAt;
      if (last != null && DateTime.now().difference(last) < minAutoCheckGap) {
        return _cachedResult;
      }
      if (_autoCheckInFlight != null) return _autoCheckInFlight;
      _autoCheckInFlight = _runAutoCheck().whenComplete(() {
        _autoCheckInFlight = null;
      });
      return _autoCheckInFlight;
    }

    final result = await (fetchOverride ?? _fetchLatestRelease)();
    _cachedResult = result;
    _lastAutoCheckAt = DateTime.now();
    return result;
  }

  static Future<UpdateInfo?> _runAutoCheck() async {
    try {
      final result = await (fetchOverride ?? _fetchLatestRelease)();
      _cachedResult = result;
      _lastAutoCheckAt = DateTime.now();
      return result;
    } catch (_) {
      return _cachedResult;
    }
  }

  static Future<UpdateInfo?> _fetchLatestRelease() async {
    final client = HttpClient()
      ..connectionTimeout = const Duration(seconds: 12);
    try {
      final uri = Uri.https(
        'api.github.com',
        '/repos/$owner/$repo/releases/latest',
      );
      final req = await client.getUrl(uri);
      req.headers.set(HttpHeaders.userAgentHeader, '$repo-updater');
      req.headers.set(HttpHeaders.acceptHeader, 'application/vnd.github+json');

      final resp = await req.close().timeout(const Duration(seconds: 15));
      final body = await resp.transform(utf8.decoder).join();

      if (resp.statusCode == 404) {
        throw const UpdateCheckException(
          'No releases published yet or repository is private',
        );
      }
      if (resp.statusCode == 403 || resp.statusCode == 429) {
        throw const UpdateCheckException(
          'GitHub API rate limit exceeded. Try again later',
        );
      }
      if (resp.statusCode != 200) {
        throw UpdateCheckException(
          'GitHub API returned HTTP ${resp.statusCode}',
        );
      }

      final decoded = jsonDecode(body);
      if (decoded is! Map<String, dynamic>) {
        throw const UpdateCheckException('Invalid GitHub API response');
      }

      final tag = (decoded['tag_name'] as String? ?? '').trim();
      if (tag.isEmpty || !_releaseTagPattern.hasMatch(tag)) {
        return null;
      }
      if (!isNewerRelease(tag, currentAppVersion)) {
        return null;
      }

      final htmlUrl = decoded['html_url'] as String? ??
          'https://github.com/$owner/$repo/releases/latest';
      final rawNotes = decoded['body'] as String?;
      final rawAssets = (decoded['assets'] as List<dynamic>? ?? const [])
          .whereType<Map<String, dynamic>>()
          .toList();

      final selected = selectPlatformAsset(
        rawAssets,
        fallbackHtmlUrl: htmlUrl,
      );
      final sumsAsset =
          ReleaseSignature.findAsset(rawAssets, ReleaseSignature.sumsName);
      final sigAsset =
          ReleaseSignature.findAsset(rawAssets, ReleaseSignature.signatureName);

      return UpdateInfo(
        currentVersion: currentAppVersion,
        latestVersion: tag,
        downloadUrl: selected.url,
        releaseNotes: rawNotes,
        assetSize: selected.size,
        openInBrowser: selected.openInBrowser,
        assetName: selected.name,
        checksumUrl: sumsAsset?['browser_download_url'] as String?,
        signatureUrl: sigAsset?['browser_download_url'] as String?,
      );
    } on UpdateCheckException {
      rethrow;
    } catch (e) {
      throw UpdateCheckException('Failed to check for updates: $e');
    } finally {
      client.close(force: true);
    }
  }

  /// Downloads the release asset with progress and launches the platform updater.
  static Future<bool> downloadAndInstall(
    UpdateInfo info, {
    void Function(int received, int total)? onProgress,
    VoidCallback? onApplying,
    Future<void> Function()? beforeRestart,
  }) async {
    if (info.openInBrowser || info.downloadUrl.isEmpty) {
      await DesktopShell.openUrl(info.downloadUrl);
      return false;
    }

    final fileName = info.assetName.isNotEmpty
        ? p.basename(info.assetName)
        : 'vitter_update';

    final sumsUrl = info.checksumUrl;
    final sigUrl = info.signatureUrl;
    if (sumsUrl == null ||
        sumsUrl.isEmpty ||
        sigUrl == null ||
        sigUrl.isEmpty) {
      throw const UpdateCheckException(
        'Release is missing SHA256SUMS.sig signature — installation rejected.',
      );
    }

    final sumsBytes = await _downloadBytes(sumsUrl);
    final sigText = utf8.decode(await _downloadBytes(sigUrl));
    final sigValid = await ReleaseSignature.verify(sumsBytes, sigText);
    if (!sigValid) {
      throw const UpdateCheckException(
        'SHA256SUMS signature verification failed — installation rejected.',
      );
    }

    final expectedSha256 = ReleaseSignature.parseExpectedSha256(
      utf8.decode(sumsBytes),
      fileName,
    );
    if (expectedSha256 == null) {
      throw UpdateCheckException(
        'File $fileName is missing from signed SHA256SUMS.',
      );
    }

    final updateDir = Directory(
      p.join(Directory.systemTemp.path, 'vitter_update'),
    );
    await updateDir.create(recursive: true);
    final destPath = p.join(updateDir.path, fileName);
    final destFile = File(destPath);
    if (await destFile.exists()) {
      await destFile.delete();
    }

    await _downloadFile(
      info.downloadUrl,
      destFile,
      expectedSize: info.assetSize,
      onProgress: onProgress,
    );

    final hashValid =
        await ReleaseSignature.verifyFileSha256(destFile, expectedSha256);
    if (!hashValid) {
      try {
        await destFile.delete();
      } catch (_) {}
      throw const UpdateCheckException(
        'Downloaded file SHA-256 checksum mismatch — file removed.',
      );
    }

    onApplying?.call();

    if (Platform.isWindows) {
      final lower = fileName.toLowerCase();
      if (lower.endsWith('.exe')) {
        await _runWindowsSilentSetup(
          setupPath: destPath,
          beforeRestart: beforeRestart,
        );
        return true;
      }
      if (lower.endsWith('.zip')) {
        await _runWindowsPortableZipUpdate(
          zipPath: destPath,
          beforeRestart: beforeRestart,
        );
        return true;
      }
      await DesktopShell.openPathInFileManager(updateDir.path);
      return false;
    }

    if (Platform.isMacOS) {
      await Process.start('open', [destPath]);
      return false;
    }

    if (Platform.isLinux) {
      await DesktopShell.openPathInFileManager(updateDir.path);
      return false;
    }

    return false;
  }

  static Future<List<int>> _downloadBytes(String url) async {
    final client = HttpClient()
      ..connectionTimeout = const Duration(seconds: 15);
    try {
      final req = await client.getUrl(Uri.parse(url));
      req.followRedirects = true;
      req.maxRedirects = 8;
      req.headers.set(HttpHeaders.userAgentHeader, '$repo-updater');

      final resp = await req.close().timeout(const Duration(seconds: 20));
      if (resp.statusCode != 200) {
        throw UpdateCheckException(
          'Failed to download signature file (HTTP ${resp.statusCode})',
        );
      }
      final chunks = <int>[];
      await for (final c in resp) {
        chunks.addAll(c);
      }
      return chunks;
    } finally {
      client.close(force: true);
    }
  }

  static Future<void> _downloadFile(
    String url,
    File destFile, {
    required int expectedSize,
    void Function(int received, int total)? onProgress,
  }) async {
    final client = HttpClient()
      ..connectionTimeout = const Duration(seconds: 15);
    try {
      final req = await client.getUrl(Uri.parse(url));
      req.followRedirects = true;
      req.maxRedirects = 8;
      req.headers.set(HttpHeaders.userAgentHeader, '$repo-updater');

      final resp = await req.close();
      if (resp.statusCode != 200) {
        throw UpdateCheckException(
          'Failed to download update (HTTP ${resp.statusCode})',
        );
      }

      final total = resp.contentLength > 0 ? resp.contentLength : expectedSize;
      var received = 0;
      final sink = destFile.openWrite();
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
  }

  static Future<void> _runWindowsSilentSetup({
    required String setupPath,
    Future<void> Function()? beforeRestart,
  }) async {
    final scriptPath = p.join(
      p.dirname(setupPath),
      'vitter_setup_${DateTime.now().millisecondsSinceEpoch}.ps1',
    );
    await File(scriptPath).writeAsString('\u{FEFF}$_windowsSetupScript', flush: true);

    await beforeRestart?.call();
    final proc = await Process.start(
      'powershell.exe',
      [
        '-NoProfile',
        '-ExecutionPolicy',
        'Bypass',
        '-WindowStyle',
        'Hidden',
        '-File',
        scriptPath,
        '-Setup',
        setupPath,
        '-ExePath',
        Platform.resolvedExecutable,
        '-AppPid',
        '$pid',
      ],
      mode: ProcessStartMode.normal,
    );
    unawaited(proc.stdout.drain<void>());
    unawaited(proc.stderr.drain<void>());
    await DesktopShell.quitApp();
  }

  static Future<void> _runWindowsPortableZipUpdate({
    required String zipPath,
    Future<void> Function()? beforeRestart,
  }) async {
    final scriptPath = p.join(
      p.dirname(zipPath),
      'vitter_zip_${DateTime.now().millisecondsSinceEpoch}.ps1',
    );
    await File(scriptPath).writeAsString('\u{FEFF}$_windowsZipScript', flush: true);

    await beforeRestart?.call();
    final proc = await Process.start(
      'powershell.exe',
      [
        '-NoProfile',
        '-ExecutionPolicy',
        'Bypass',
        '-WindowStyle',
        'Hidden',
        '-File',
        scriptPath,
        '-ZipPath',
        zipPath,
        '-AppDir',
        p.dirname(Platform.resolvedExecutable),
        '-ExePath',
        Platform.resolvedExecutable,
        '-AppPid',
        '$pid',
      ],
      mode: ProcessStartMode.normal,
    );
    unawaited(proc.stdout.drain<void>());
    unawaited(proc.stderr.drain<void>());
    await DesktopShell.quitApp();
  }

  static const _windowsSetupScript = r'''
param(
  [Parameter(Mandatory = $true)][string]$Setup,
  [Parameter(Mandatory = $true)][string]$ExePath,
  [Parameter(Mandatory = $true)][int]$AppPid
)

$ErrorActionPreference = 'Continue'
for ($i = 0; $i -lt 120; $i++) {
  if (-not (Get-Process -Id $AppPid -ErrorAction SilentlyContinue)) { break }
  Start-Sleep -Seconds 1
}
Start-Sleep -Seconds 1

$setupLog = Join-Path $env:TEMP 'vitter_setup.log'
try {
  $p = Start-Process -FilePath $Setup -PassThru -Wait -ArgumentList @(
    '/SP-', '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=`"$setupLog`"")
} catch {}

try {
  Start-Process -FilePath $ExePath -WorkingDirectory (Split-Path -Parent $ExePath)
} catch {}

Remove-Item -LiteralPath $Setup -Force -ErrorAction SilentlyContinue
Remove-Item -LiteralPath $PSCommandPath -Force -ErrorAction SilentlyContinue
''';

  static const _windowsZipScript = r'''
param(
  [Parameter(Mandatory = $true)][string]$ZipPath,
  [Parameter(Mandatory = $true)][string]$AppDir,
  [Parameter(Mandatory = $true)][string]$ExePath,
  [Parameter(Mandatory = $true)][int]$AppPid
)

$ErrorActionPreference = 'Continue'
for ($i = 0; $i -lt 120; $i++) {
  if (-not (Get-Process -Id $AppPid -ErrorAction SilentlyContinue)) { break }
  Start-Sleep -Seconds 1
}
Start-Sleep -Seconds 1

try {
  Expand-Archive -LiteralPath $ZipPath -DestinationPath $AppDir -Force
} catch {}

try {
  Start-Process -FilePath $ExePath -WorkingDirectory $AppDir
} catch {}

Remove-Item -LiteralPath $ZipPath -Force -ErrorAction SilentlyContinue
Remove-Item -LiteralPath $PSCommandPath -Force -ErrorAction SilentlyContinue
''';

  // ---- Persistent update state (`update_state.json`) ----

  static Future<File> _stateFile() async {
    final dir = await getApplicationSupportDirectory();
    return File(p.join(dir.path, 'update_state.json'));
  }

  static Future<Map<String, dynamic>> _readState() async {
    try {
      final f = await _stateFile();
      if (!await f.exists()) return {};
      final decoded = jsonDecode(await f.readAsString());
      return decoded is Map<String, dynamic> ? decoded : {};
    } catch (_) {
      return {};
    }
  }

  static Future<void> _writeState(Map<String, dynamic> state) async {
    try {
      final f = await _stateFile();
      await f.parent.create(recursive: true);
      await f.writeAsString(jsonEncode(state), flush: true);
    } catch (_) {}
  }

  static Future<bool> isSkipped(String version) async {
    final st = await _readState();
    return st['skipped_version'] == version;
  }

  static Future<void> skipVersion(String version) async {
    final st = await _readState();
    st['skipped_version'] = version;
    await _writeState(st);
  }

  static Future<bool> autoPromptDue({int days = 1}) async {
    final st = await _readState();
    final last = (st['auto_prompted_at'] as num?)?.toInt();
    if (last == null) return true;
    final since = DateTime.now().difference(
      DateTime.fromMillisecondsSinceEpoch(last),
    );
    return since.isNegative || since >= Duration(days: days);
  }

  static Future<void> markAutoPrompted() async {
    final st = await _readState();
    st['auto_prompted_at'] = DateTime.now().millisecondsSinceEpoch;
    await _writeState(st);
  }
}

/// Cleans GitHub release notes of HTML blocks, image badges, and extra blank lines.
String sanitizeReleaseNotes(String raw) {
  var text = raw.replaceAll('\r\n', '\n');
  final codeSpans = <String>[];
  text = text.replaceAllMapped(RegExp(r'```[\s\S]*?```|`[^`\n]+`'), (m) {
    final idx = codeSpans.length;
    codeSpans.add(m.group(0)!);
    return '\u0000CODE$idx\u0000';
  });

  text = text
      .replaceAll(RegExp(r'<!--[\s\S]*?-->'), '')
      .replaceAll(
        RegExp(
          r'<div\b[^>]*\balign\s*=\s*["\x27]?center["\x27]?[^>]*>[\s\S]*?</div>',
          caseSensitive: false,
        ),
        '',
      )
      .replaceAll(
        RegExp(r'<table\b[^>]*>[\s\S]*?</table>', caseSensitive: false),
        '',
      )
      .replaceAll(
        RegExp(r'<picture\b[^>]*>[\s\S]*?</picture>', caseSensitive: false),
        '',
      )
      .replaceAll(
        RegExp(r'<a\b[^>]*>\s*(?:<img\b[^>]*>\s*)+</a>', caseSensitive: false),
        '',
      )
      .replaceAll(RegExp(r'\[!\[[^\]]*\]\([^)]*\)\]\([^)]*\)'), '')
      .replaceAll(RegExp(r'!\[[^\]]*\]\([^)]*\)'), '')
      .replaceAll(RegExp(r'<br\s*/?>', caseSensitive: false), '\n')
      .replaceAll(RegExp(r'</?p\b[^>]*>', caseSensitive: false), '\n')
      .replaceAll(
        RegExp(r'</?(?:details|summary)\b[^>]*>', caseSensitive: false),
        '\n',
      )
      .replaceAll(RegExp(r'<h[1-6]\b[^>]*>', caseSensitive: false), '\n')
      .replaceAll(RegExp(r'</h[1-6]>', caseSensitive: false), '\n')
      .replaceAll(RegExp(r'<[a-zA-Z!/][^>]*>'), '')
      .replaceAll(RegExp(r'&nbsp;|&#160;|&#xa0;', caseSensitive: false), ' ')
      .replaceAll('&lt;', '<')
      .replaceAll('&gt;', '>')
      .replaceAll('&quot;', '"')
      .replaceAll(RegExp(r'&#39;|&apos;', caseSensitive: false), "'")
      .replaceAll('&amp;', '&')
      .replaceAll(RegExp(r'^[ \t]+$', multiLine: true), '')
      .replaceAll(RegExp(r'\n{3,}'), '\n\n')
      .trim();

  for (var i = 0; i < codeSpans.length; i++) {
    text = text.replaceAll('\u0000CODE$i\u0000', codeSpans[i]);
  }
  return text;
}
