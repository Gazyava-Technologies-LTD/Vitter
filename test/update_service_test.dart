import 'package:flutter_test/flutter_test.dart';
import 'package:vitter/core/release_signature.dart';
import 'package:vitter/core/update_service.dart';

void main() {
  group('UpdateService version comparison', () {
    test('detects newer semver and pre-release transitions', () {
      expect(UpdateService.isNewerRelease('v0.2.0', '0.1.0'), isTrue);
      expect(UpdateService.isNewerRelease('0.1.0', '0.1.0'), isFalse);
      expect(UpdateService.isNewerRelease('0.1.0', '0.1.0-beta.1'), isTrue);
      expect(UpdateService.isNewerRelease('0.1.0-beta.1', '0.1.0'), isFalse);
    });
  });

  group('UpdateService asset selection', () {
    final assets = <Map<String, dynamic>>[
      {
        'name': 'Vitter-0.2.0-windows-setup.exe',
        'browser_download_url': 'https://example.com/setup.exe',
        'size': 20000000,
      },
      {
        'name': 'Vitter-0.2.0-windows-portable.zip',
        'browser_download_url': 'https://example.com/portable.zip',
        'size': 21000000,
      },
      {
        'name': 'Vitter-0.2.0-macos-arm64.dmg',
        'browser_download_url': 'https://example.com/mac-arm64.dmg',
        'size': 25000000,
      },
      {
        'name': 'Vitter-0.2.0-linux-x86_64.pkg.tar.zst',
        'browser_download_url': 'https://example.com/arch.pkg.tar.zst',
        'size': 19000000,
      },
      {
        'name': 'Vitter-0.2.0-linux-amd64.deb',
        'browser_download_url': 'https://example.com/debian.deb',
        'size': 19500000,
      },
    ];

    test('picks Windows setup vs portable based on install mode', () {
      final installed = UpdateService.selectPlatformAsset(
        assets,
        fallbackHtmlUrl: 'https://example.com/releases',
        isWindows: true,
        isMacOS: false,
        isLinux: false,
        windowsInstalled: true,
      );
      expect(installed.name, 'Vitter-0.2.0-windows-setup.exe');

      final portable = UpdateService.selectPlatformAsset(
        assets,
        fallbackHtmlUrl: 'https://example.com/releases',
        isWindows: true,
        isMacOS: false,
        isLinux: false,
        windowsInstalled: false,
      );
      expect(portable.name, 'Vitter-0.2.0-windows-portable.zip');
    });

    test('picks Arch .pkg.tar.zst and Debian .deb on Linux', () {
      final arch = UpdateService.selectPlatformAsset(
        assets,
        fallbackHtmlUrl: 'https://example.com/releases',
        isWindows: false,
        isMacOS: false,
        isLinux: true,
        linuxDistro: 'arch',
      );
      expect(arch.name, 'Vitter-0.2.0-linux-x86_64.pkg.tar.zst');

      final debian = UpdateService.selectPlatformAsset(
        assets,
        fallbackHtmlUrl: 'https://example.com/releases',
        isWindows: false,
        isMacOS: false,
        isLinux: true,
        linuxDistro: 'debian',
      );
      expect(debian.name, 'Vitter-0.2.0-linux-amd64.deb');
    });

    test('picks macOS arm64 DMG', () {
      final mac = UpdateService.selectPlatformAsset(
        assets,
        fallbackHtmlUrl: 'https://example.com/releases',
        isWindows: false,
        isMacOS: true,
        isLinux: false,
        macArm64: true,
      );
      expect(mac.name, 'Vitter-0.2.0-macos-arm64.dmg');
    });
  });

  group('ReleaseSignature', () {
    test('parses SHA256SUMS entries', () {
      const hash =
          'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa';
      const sums = '$hash  Vitter-0.2.0-windows-setup.exe\n';
      expect(
        ReleaseSignature.parseExpectedSha256(
          sums,
          'Vitter-0.2.0-windows-setup.exe',
        ),
        hash,
      );
    });
  });
}
